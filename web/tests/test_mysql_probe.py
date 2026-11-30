"""Unit tests for the optional bridge; runs without a live database or PyMySQL."""
import contextlib
import importlib.util
import io
import os
import sys
import types
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("mysql_probe", Path(__file__).resolve().parents[1] / "mysql_probe.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class MySQLProbeTests(unittest.TestCase):
    def setUp(self):
        self.calls = []
        calls = self.calls

        class Cursor:
            def __enter__(self): return self
            def __exit__(self, *_): pass
            def execute(self, sql, params): calls.append((sql, params))
            def fetchall(self): return [("clients", "nom", "varchar(50)", "YES")]

        class Connection:
            capabilities = 0
            def __init__(self, **kwargs):
                self.server_capabilities = self.capabilities
                self._request_authentication()
                calls.append(("connect", kwargs))
            def _request_authentication(self): calls.append(("authenticated",))
            def cursor(self): return Cursor()
            def close(self): calls.append(("close",))

        self.connection = Connection
        self.fake = types.SimpleNamespace(
            connections=types.SimpleNamespace(Connection=Connection),
            constants=types.SimpleNamespace(CLIENT=types.SimpleNamespace(SSL=2048)),
            err=types.SimpleNamespace(OperationalError=RuntimeError),
        )
        self.env = {
            "STACKPOWER_MYSQL_HOST": "127.0.0.1", "STACKPOWER_MYSQL_PORT": "3306",
            "STACKPOWER_MYSQL_USER": "reader", "STACKPOWER_MYSQL_PASSWORD": "private-pass",
            "STACKPOWER_MYSQL_DATABASE": "entreprise", "STACKPOWER_MYSQL_TABLES": "clients,commandes",
        }

    def run_probe(self, env=None):
        output = io.StringIO()
        with patch.dict(os.environ, env or self.env, clear=True), patch.dict(sys.modules, {"pymysql": self.fake}), contextlib.redirect_stdout(output):
            try:
                probe.main()
                status = 0
            except SystemExit as error:
                status = error.code
        rows = [[bytes.fromhex(x).decode() for x in line.split("\t")] for line in output.getvalue().splitlines()]
        return status, rows

    def test_select_is_parameterized_and_limited_to_allowlisted_metadata(self):
        status, rows = self.run_probe()
        self.assertEqual(status, 0)
        self.assertEqual(rows[0], ["OK", "entreprise", "complete"])
        sql, args = next(call for call in self.calls if len(call) == 2 and isinstance(call[1], tuple))
        self.assertIn("information_schema.COLUMNS", sql)
        self.assertIn("LIMIT 201", sql)
        self.assertEqual(args, ("entreprise", "clients", "commandes"))
        self.assertNotIn("clients", sql)
        self.assertNotIn("private-pass", repr(rows))

    def test_bad_config_fails_before_connecting(self):
        config = self.env | {"STACKPOWER_MYSQL_USER": "root"}
        status, rows = self.run_probe(config)
        self.assertEqual((status, rows[0]), (1, ["ERROR", "CONFIG"]))
        self.assertEqual(self.calls, [])
        config = self.env | {"STACKPOWER_MYSQL_TABLES": "clients;DROP TABLE clients"}
        status, rows = self.run_probe(config)
        self.assertEqual((status, rows[0]), (1, ["ERROR", "CONFIG"]))

    def test_remote_requires_tls_and_refuses_downgrade_before_auth(self):
        config = self.env | {"STACKPOWER_MYSQL_HOST": "db.example"}
        status, rows = self.run_probe(config)
        self.assertEqual((status, rows[0]), (1, ["ERROR", "TLS_REQUIRED"]))
        fake_context = types.SimpleNamespace(check_hostname=False, verify_mode=None)
        with patch.object(probe.ssl, "create_default_context", return_value=fake_context):
            status, rows = self.run_probe(config | {"STACKPOWER_MYSQL_CA": "ca.pem"})
        self.assertEqual((status, rows[0]), (1, ["ERROR", "CONNECT"]))
        self.assertNotIn(("authenticated",), self.calls)
        self.assertTrue(fake_context.check_hostname)


if __name__ == "__main__": unittest.main()

"""Optional integration test against an in-process MySQL-protocol fixture, not a real DBMS."""
import asyncio
import importlib.util
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
import ssl
import sys
import unittest

available = importlib.util.find_spec("mysql_mimic") and importlib.util.find_spec("pymysql")
if available:
    from mysql_mimic import IdentityProvider, MysqlServer, NativePasswordAuthPlugin, Session, User
    from mysql_mimic.stream import ConnectionClosed


@unittest.skipUnless(available, "optional mysql-mimic and PyMySQL packages are not installed")
class WireTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.sql = []
        self.authenticated_users = []
        sql = self.sql
        users = self.authenticated_users

        class Auth(IdentityProvider):
            async def get_user(self, username):
                users.append(username)
                if username == "reader":
                    return User(name=username, auth_string=NativePasswordAuthPlugin.create_auth_string("fixture-password"), auth_plugin="mysql_native_password")
                return None

        class Demo(Session):
            async def handle_query(self, statement, attrs):
                if "information_schema.COLUMNS" in statement:
                    sql.append(statement)
                    return [("clients", "nom", "varchar(80)", "NO")], ["TABLE_NAME", "COLUMN_NAME", "COLUMN_TYPE", "IS_NULLABLE"]
                if statement.upper().startswith(("SET ", "SHOW ", "SELECT @@")):
                    return [], []
                raise RuntimeError("Unexpected query")

        class QuietServer(MysqlServer):
            async def _client_connected_cb(self, reader, writer):
                try:
                    await super()._client_connected_cb(reader, writer)
                except (ConnectionClosed, ConnectionResetError, ssl.SSLError):
                    pass  # Expected when a client refuses a TLS downgrade before auth.

        self.server_class = QuietServer
        self.session_factory = Demo
        self.auth_class = Auth
        self.server = QuietServer(session_factory=Demo, identity_provider=Auth())
        await self.server.start_server(host="127.0.0.1", port=0)
        self.port = self.server._server.sockets[0].getsockname()[1]

    async def asyncTearDown(self):
        self.server.close()
        await self.server.wait_closed()

    async def probe(self, **overrides):
        env = {
            "STACKPOWER_MYSQL_HOST": "127.0.0.1", "STACKPOWER_MYSQL_PORT": str(self.port),
            "STACKPOWER_MYSQL_USER": "reader", "STACKPOWER_MYSQL_PASSWORD": "fixture-password",
            "STACKPOWER_MYSQL_DATABASE": "test_demo", "STACKPOWER_MYSQL_TABLES": "clients",
        }
        env.update(overrides)
        child = await asyncio.create_subprocess_exec(
            sys.executable, "-I", str(Path(__file__).resolve().parents[1] / "mysql_probe.py"),
            env=env, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(child.communicate(), timeout=10)
        self.assertEqual(stderr, b"")
        rows = [[bytes.fromhex(x).decode() for x in line.split("\t")] for line in stdout.decode().splitlines()]
        return child.returncode, rows

    async def test_metadata_over_mysql_wire(self):
        status, rows = await self.probe()
        self.assertEqual(status, 0)
        self.assertEqual(rows[0], ["OK", "test_demo", "complete"])
        self.assertEqual(rows[1], ["COLUMN", "clients", "nom", "varchar(80)", "NO"])
        self.assertEqual(len(self.sql), 1)
        self.assertIn("information_schema.COLUMNS", self.sql[0])
        self.assertNotIn("fixture-password", repr(rows))

    async def test_rejects_wrong_password(self):
        status, rows = await self.probe(STACKPOWER_MYSQL_PASSWORD="wrong")
        self.assertEqual((status, rows[0]), (1, ["ERROR", "CONNECT"]))
        self.assertEqual(self.sql, [])

    async def test_required_tls_cannot_downgrade(self):
        ca = ssl.get_default_verify_paths().cafile
        if not ca or not os.path.isfile(ca):
            self.skipTest("No system CA file available")
        status, rows = await self.probe(STACKPOWER_MYSQL_HOST="localhost", STACKPOWER_MYSQL_CA=ca)
        self.assertEqual((status, rows[0]), (1, ["ERROR", "CONNECT"]))
        self.assertEqual(self.authenticated_users, [])
        self.assertEqual(self.sql, [])

    async def test_verified_tls_and_hostname_mismatch(self):
        if not shutil.which("openssl"):
            self.skipTest("OpenSSL CLI unavailable")
        with tempfile.TemporaryDirectory() as directory:
            cert = str(Path(directory) / "cert.pem")
            key = str(Path(directory) / "key.pem")
            subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "1", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(cert, key)
            server = self.server_class(session_factory=self.session_factory, identity_provider=self.auth_class(), ssl=context)
            await server.start_server(host="127.0.0.1", port=0)
            port = str(server._server.sockets[0].getsockname()[1])
            try:
                status, rows = await self.probe(STACKPOWER_MYSQL_HOST="localhost", STACKPOWER_MYSQL_PORT=port, STACKPOWER_MYSQL_CA=cert)
                self.assertEqual(status, 0)
                self.assertEqual(rows[0], ["OK", "test_demo", "complete"])
                status, rows = await self.probe(STACKPOWER_MYSQL_HOST="127.0.0.1", STACKPOWER_MYSQL_PORT=port, STACKPOWER_MYSQL_CA=cert)
                self.assertEqual((status, rows[0]), (1, ["ERROR", "CONNECT"]))
            finally:
                server.close()
                await server.wait_closed()

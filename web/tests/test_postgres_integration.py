"""Opt-in PostgreSQL integration: only use an isolated, disposable local server."""
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
import uuid
import venv

try:
    import psycopg
    from psycopg import sql
except ImportError:
    psycopg = None

PORT = os.getenv('STACKPOWER_TEST_POSTGRES_PORT')
BINARY = os.getenv('STACKPOWER_WEB_BINARY')
PROBE = Path(__file__).resolve().parents[1] / 'postgres_probe.py'
TOKEN = 'postgres-test-token-not-a-secret-12345'

@unittest.skipUnless(PORT and BINARY and psycopg, 'requires disposable PostgreSQL, psycopg and STACKPOWER_WEB_BINARY')
class PostgresIntegration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        suffix = uuid.uuid4().hex[:12]
        cls.schema = 'sp_test_' + suffix
        cls.user = 'sp_reader_' + suffix
        cls.table = cls.schema + '.products'
        cls.admin = psycopg.connect(host='127.0.0.1', port=int(PORT), user='postgres', dbname='postgres', autocommit=True)
        with cls.admin.cursor() as c:
            c.execute(sql.SQL('CREATE ROLE {} LOGIN PASSWORD {}').format(sql.Identifier(cls.user), sql.Literal('test-password')))
            c.execute(sql.SQL('CREATE SCHEMA {}').format(sql.Identifier(cls.schema)))
            c.execute(sql.SQL('CREATE TABLE {}.products (id int, name text, secret text)').format(sql.Identifier(cls.schema)))
            c.execute(sql.SQL('INSERT INTO {}.products SELECT i, %s, %s FROM generate_series(1,25) i').format(sql.Identifier(cls.schema)), ('<script>escaped</script>', 'not-approved'))
            c.execute(sql.SQL('CREATE VIEW {}.product_view AS SELECT id FROM {}.products').format(sql.Identifier(cls.schema), sql.Identifier(cls.schema)))
            c.execute(sql.SQL('GRANT USAGE ON SCHEMA {} TO {}').format(sql.Identifier(cls.schema), sql.Identifier(cls.user)))
            c.execute(sql.SQL('GRANT SELECT (id, name) ON {}.products TO {}').format(sql.Identifier(cls.schema), sql.Identifier(cls.user)))
            c.execute(sql.SQL('GRANT SELECT ON {}.product_view TO {}').format(sql.Identifier(cls.schema), sql.Identifier(cls.user)))
        cls.temp = tempfile.TemporaryDirectory()
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            webport = sock.getsockname()[1]
        cls.env = dict(os.environ, WEB_BIND='127.0.0.1', WEB_PORT=str(webport), STACKPOWER_DATA=cls.temp.name+'/state',
            STACKPOWER_DEMO_DB=cls.temp.name+'/demo.db', STACKPOWER_MODEL_PROVIDER='offline', STACKPOWER_MYSQL_ENABLED='0',
            STACKPOWER_COMMUNICATIONS_ENABLED='0', STACKPOWER_POSTGRES_ENABLED='1', STACKPOWER_POSTGRES_ACCESS_TOKEN=TOKEN,
            STACKPOWER_POSTGRES_PYTHON=sys.executable, STACKPOWER_POSTGRES_HOST='127.0.0.1', STACKPOWER_POSTGRES_PORT=PORT,
            STACKPOWER_POSTGRES_DATABASE='postgres', STACKPOWER_POSTGRES_USER=cls.user, STACKPOWER_POSTGRES_PASSWORD='test-password',
            STACKPOWER_POSTGRES_TABLES=cls.table+','+cls.schema+'.product_view')
        cls.base = 'http://127.0.0.1:'+str(webport)
        cls.app = subprocess.Popen([BINARY], env=cls.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                urllib.request.urlopen(cls.base+'/postgres', timeout=1).close()
                break
            except urllib.error.URLError:
                if cls.app.poll() is not None: raise RuntimeError('app exited')
                time.sleep(.05)
        else: raise RuntimeError('app failed to start')

    @classmethod
    def tearDownClass(cls):
        cls.app.terminate(); cls.app.wait(timeout=5)
        with cls.admin.cursor() as c:
            c.execute(sql.SQL('DROP SCHEMA {} CASCADE').format(sql.Identifier(cls.schema)))
            c.execute(sql.SQL('DROP ROLE {}').format(sql.Identifier(cls.user)))
        cls.admin.close(); cls.temp.cleanup()

    def post(self, route, data, headers=None):
        req = urllib.request.Request(self.base+route, data=urllib.parse.urlencode(data).encode(), headers=headers or {})
        with urllib.request.urlopen(req, timeout=20) as response: return response.read().decode()

    def test_http_agent_allowlist_and_escaping(self):
        with self.assertRaises(urllib.error.HTTPError) as error:
            self.post('/agent', {'q':'postgres read '+self.table, 'access_token':'bad'})
        self.assertEqual(error.exception.code, 403)
        with self.assertRaises(urllib.error.HTTPError) as error:
            self.post('/postgres/read', {'table':self.table+';drop', 'access_token':TOKEN})
        self.assertEqual(error.exception.code, 400)
        with self.assertRaises(urllib.error.HTTPError):
            self.post('/postgres/read', {'table':self.schema+'.product_view', 'access_token':TOKEN})
        with self.assertRaises(urllib.error.HTTPError) as error:
            self.post('/postgres/test', {'access_token':TOKEN}, {'Origin':'https://evil.example'})
        self.assertEqual(error.exception.code, 403)
        page = self.post('/agent', {'q':'postgres read '+self.table, 'access_token':TOKEN})
        self.assertIn('&lt;script&gt;escaped&lt;/script&gt;', page)
        self.assertNotIn('not-approved', page)
        self.assertNotIn('test-password', page)
        self.assertNotIn(TOKEN, page)
        self.assertIn('More than 20 rows', page)
        self.assertIn('not sent to the AI model', page)
        self.assertIn('Connection succeeded', self.post('/postgres/test', {'access_token':TOKEN}, {'Origin':self.base}))
        with urllib.request.urlopen(self.base+'/postgres') as response:
            self.assertEqual(response.headers['Referrer-Policy'], 'same-origin')
        self.assertIn(self.table, self.post('/agent', {'q':'postgres tables', 'access_token':TOKEN}))
        self.assertIn('Use from Agent Chat', self.post('/agent', {'q':'postgres read '+self.table+'; DROP', 'access_token':TOKEN}))

    def test_fail_closed_tls_and_read_only_role(self):
        def run(changes, command='test'):
            env = self.env | changes
            p = subprocess.run([sys.executable, '-I', str(PROBE)], input=command+'\n', text=True, capture_output=True, env=env, timeout=20)
            return p.returncode, [[bytes.fromhex(x).decode() for x in line.split('\t')] for line in p.stdout.splitlines()]
        code, rows = run({'STACKPOWER_POSTGRES_HOST':'localhost'})
        self.assertEqual((code, rows[0]), (1, ['ERROR', 'CONNECT']))  # fixture has no TLS
        code, rows = run({'STACKPOWER_POSTGRES_CA':'/does/not/exist'})
        self.assertEqual((code, rows[0]), (1, ['ERROR', 'TLS_CONFIG']))
        code, rows = run({'STACKPOWER_POSTGRES_USER':'postgres'})
        self.assertEqual((code, rows[0]), (1, ['ERROR', 'CONFIG']))
        with self.admin.cursor() as c:
            c.execute(sql.SQL('ALTER ROLE {} BYPASSRLS').format(sql.Identifier(self.user)))
        try:
            code, rows = run({})
            self.assertEqual((code, rows[0]), (1, ['ERROR', 'ROLE']))
        finally:
            with self.admin.cursor() as c:
                c.execute(sql.SQL('ALTER ROLE {} NOBYPASSRLS').format(sql.Identifier(self.user)))
        code, rows = run({}, 'read '+self.table+';DROP')
        self.assertEqual((code, rows[0]), (1, ['ERROR', 'NOT_ALLOWED']))
        with psycopg.connect(host='127.0.0.1', port=int(PORT), dbname='postgres', user=self.user, password='test-password') as conn:
            conn.read_only = True
            with self.assertRaises(psycopg.errors.ReadOnlySqlTransaction):
                conn.execute(sql.SQL('CREATE TABLE {}.forbidden (x int)').format(sql.Identifier(self.schema)))

    def test_missing_driver_is_safe(self):
        with tempfile.TemporaryDirectory() as directory:
            venv.create(directory)
            python = Path(directory) / ('Scripts/python.exe' if os.name == 'nt' else 'bin/python')
            result = subprocess.run([str(python), '-I', str(PROBE)], input='test\n', text=True, capture_output=True, env=self.env, timeout=20)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout.strip(), '4552524f52\t4452495645525f4d495353494e47')
            self.assertNotIn('test-password', result.stdout + result.stderr)

    def test_startup_guards(self):
        for changes in ({'WEB_BIND':'0.0.0.0'}, {'STACKPOWER_POSTGRES_ACCESS_TOKEN':'short'}):
            p = subprocess.run([BINARY], env=self.env | changes, capture_output=True, timeout=5)
            self.assertNotEqual(p.returncode, 0)
            self.assertNotIn(b'test-password', p.stderr)

if __name__ == '__main__': unittest.main()

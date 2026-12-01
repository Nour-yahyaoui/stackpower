"""Optional end-to-end model routing tests. Set STACKPOWER_WEB_BINARY to the built executable."""
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BINARY = os.environ.get('STACKPOWER_WEB_BINARY')


class ModelHandler(BaseHTTPRequestHandler):
    calls = []
    fail = False
    error_status = 401

    def do_POST(self):
        payload = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.calls.append((self.path, payload))
        body = (b'private provider error' if self.fail else json.dumps({'message': {'content': 'Mock reply <script>alert(1)</script>'}}).encode())
        self.send_response(self.error_status if self.fail else 200)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


@unittest.skipUnless(BINARY, 'set STACKPOWER_WEB_BINARY to run model routing integration tests')
class RoutingTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.mock = ThreadingHTTPServer(('127.0.0.1', 0), ModelHandler)
        cls.thread = threading.Thread(target=cls.mock.serve_forever, daemon=True)
        cls.thread.start()
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        cls.base = f'http://127.0.0.1:{port}'
        env = dict(os.environ, WEB_BIND='127.0.0.1', WEB_PORT=str(port),
                   STACKPOWER_MODEL_PROVIDER='ollama', STACKPOWER_MODEL_NAME='fixture',
                   OLLAMA_BASE_URL=f'http://127.0.0.1:{cls.mock.server_port}',
                   STACKPOWER_DEMO_DB=str(Path(cls.tmp.name) / 'demo.db'),
                   STACKPOWER_DATA=str(Path(cls.tmp.name) / 'state'),
                   STACKPOWER_MYSQL_ENABLED='0')
        cls.app = subprocess.Popen([BINARY], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            if cls.app.poll() is not None:
                raise RuntimeError('web server failed to start')
            try:
                urllib.request.urlopen(cls.base, timeout=1).close()
                break
            except urllib.error.URLError:
                time.sleep(.05)
        else:
            raise RuntimeError('web server failed to listen')

    @classmethod
    def tearDownClass(cls):
        cls.app.terminate()
        cls.app.wait(timeout=5)
        cls.mock.shutdown()
        cls.mock.server_close()
        cls.tmp.cleanup()

    def request(self, path, question=None):
        data = None if question is None else urllib.parse.urlencode({'q': question}).encode()
        return urllib.request.urlopen(self.base + path, data=data, timeout=10).read().decode()

    def test_submitted_model_and_local_routes(self):
        ModelHandler.calls.clear()
        page = self.request('/agent?q=salary')
        self.assertIn('simulated tool calls', page)
        self.assertEqual(ModelHandler.calls, [])
        page = self.request('/agent', 'database unpaid orders')
        self.assertIn('SQLite: customers', page)
        self.assertEqual(ModelHandler.calls, [])
        page = self.request('/agent', 'which sql code to run to get all products in the db')
        self.assertIn('SELECT * FROM products;', page)
        self.assertIn('not an executed query', page)
        self.assertEqual(ModelHandler.calls, [])
        page = self.request('/agent', 'What is two plus two?')
        self.assertIn('Mock reply &lt;script&gt;alert(1)&lt;/script&gt;', page)
        self.assertNotIn('<script>alert(1)</script>', page)
        self.assertIn('Ollama response', page)
        path, request = ModelHandler.calls[-1]
        self.assertEqual(path, '/api/chat')
        self.assertEqual(request['messages'][-1]['content'], 'What is two plus two?')
        self.assertEqual(request['model'], 'fixture')
        self.assertEqual(len(ModelHandler.calls), 1)
        # A second request is not forwarded immediately and is never retried by the server.
        with self.assertRaises(urllib.error.HTTPError) as limited:
            self.request('/agent', 'too soon')
        self.assertEqual(limited.exception.code, 429)
        self.assertEqual(len(ModelHandler.calls), 1)
        time.sleep(2.1)
        ModelHandler.fail = True
        try:
            page = self.request('/agent', 'a second question')
            self.assertIn('Ollama request failed', page)
            self.assertIn('rejected the request', page)
            self.assertNotIn('private provider error', page)
            self.assertNotIn('simulated tool calls', page)
        finally:
            ModelHandler.fail = False
        time.sleep(2.1)
        ModelHandler.fail, ModelHandler.error_status = True, 403
        try:
            page = self.request('/agent', 'Why was my request refused?')
            self.assertIn('HTTP 403', page)
            self.assertIn('exact cause is unknown', page)
            self.assertIn('/settings#provider-help', page)
            self.assertNotIn('private provider error', page)
        finally:
            ModelHandler.fail, ModelHandler.error_status = False, 401


if __name__ == '__main__':
    unittest.main()

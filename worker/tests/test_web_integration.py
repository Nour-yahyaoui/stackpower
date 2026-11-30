"""End-to-end test using a mock Ollama and the real web + standalone service."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[2]
BINARY = os.getenv('STACKPOWER_WEB_BINARY')
TOKEN = 'integration-test-token-1234567890'


def free_port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


class Classifier(BaseHTTPRequestHandler):
    entered = threading.Event()
    release = threading.Event()
    calls = []

    def log_message(self, *args):
        pass

    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.calls.append(data)
        if len(self.calls) == 1:
            self.entered.set()
            self.release.wait(10)
        text = json.dumps({'category': 'invoice', 'summary': 'A test invoice.'})
        body = json.dumps({'message': {'content': text}}).encode()
        self.send_response(200)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


@unittest.skipUnless(BINARY, 'set STACKPOWER_WEB_BINARY for end-to-end web tests')
class WebIntegration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.model = ThreadingHTTPServer(('127.0.0.1', 0), Classifier)
        cls.thread = threading.Thread(target=cls.model.serve_forever, daemon=True)
        cls.thread.start()
        cls.worker_port, cls.web_port = free_port(), free_port()
        cls.worker_base = f'http://127.0.0.1:{cls.worker_port}'
        cls.web_base = f'http://127.0.0.1:{cls.web_port}'
        env = dict(os.environ, STACKPOWER_WORKER_TOKEN=TOKEN, STACKPOWER_WORKER_PORT=str(cls.worker_port),
                   STACKPOWER_WORKER_DATA=str(Path(cls.tmp.name) / 'worker'),
                   WORKER_CLASSIFIER='ollama', WORKER_OLLAMA_URL=f'http://127.0.0.1:{cls.model.server_port}',
                   WORKER_OLLAMA_MODEL='test-model', WEB_PORT=str(cls.web_port), WEB_BIND='127.0.0.1',
                   STACKPOWER_DATA=str(Path(cls.tmp.name) / 'state'),
                   STACKPOWER_DEMO_DB=str(Path(cls.tmp.name) / 'demo.db'),
                   STACKPOWER_MODEL_PROVIDER='offline', STACKPOWER_MYSQL_ENABLED='0')
        cls.worker = subprocess.Popen([sys.executable, str(ROOT / 'worker/service.py'), '--port', str(cls.worker_port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        cls.web = subprocess.Popen([BINARY], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        cls.wait_for(lambda: cls.get('/processing').find('Worker connected') >= 0)

    @classmethod
    def tearDownClass(cls):
        Classifier.release.set()
        for proc in (cls.web, cls.worker):
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=5)
        cls.model.shutdown()
        cls.model.server_close()
        cls.tmp.cleanup()

    @staticmethod
    def wait_for(check):
        until = time.monotonic() + 8
        while time.monotonic() < until:
            try:
                if check(): return
            except (urllib.error.URLError, OSError):
                pass
            time.sleep(.05)
        raise AssertionError('Timed out waiting for expected state')

    @classmethod
    def get(cls, path):
        return urllib.request.urlopen(cls.web_base + path, timeout=3).read().decode()

    @classmethod
    def post(cls, path, data, content_type):
        req = urllib.request.Request(cls.web_base + path, data=data, headers={'Content-Type': content_type})
        return urllib.request.urlopen(req, timeout=3).read().decode()

    @classmethod
    def worker_jobs(cls):
        req = urllib.request.Request(cls.worker_base + '/api/jobs', headers={'X-Worker-Token': TOKEN})
        return json.load(urllib.request.urlopen(req, timeout=3))

    def test_background_progress_pause_resume_and_results(self):
        with self.assertRaises(urllib.error.HTTPError) as rejected:
            urllib.request.urlopen(self.worker_base + '/api/jobs', timeout=3)
        self.assertEqual(rejected.exception.code, 403)
        with self.assertRaises(urllib.error.HTTPError) as rejected:
            req = urllib.request.Request(self.worker_base + '/api/jobs', headers={'X-Worker-Token': TOKEN, 'Origin': 'http://evil.example'})
            urllib.request.urlopen(req, timeout=3)
        self.assertEqual(rejected.exception.code, 403)
        boundary = 'WorkerTestBoundary'
        data = (b'--WorkerTestBoundary\r\nContent-Disposition: form-data; name="file"; filename="invoice.txt"\r\nContent-Type: text/plain\r\n\r\nInvoice <script> 123\r\n--WorkerTestBoundary--\r\n')
        self.post('/processing/upload', data, 'multipart/form-data; boundary=' + boundary)
        self.assertTrue(Classifier.entered.wait(5))
        # The main agent stays responsive while the model call is blocked.
        self.assertIn('SQLite: customers', self.get('/agent?q=database+unpaid+orders'))
        jobs = self.worker_jobs()
        self.assertEqual((jobs[0]['status'], jobs[0]['done'], jobs[0]['total']), ('running', 1, 2))
        job_id = jobs[0]['id']
        page = self.get('/processing')
        self.assertIn('50%', page)
        self.assertIn('&lt;script&gt;', page)
        self.assertNotIn('Invoice <script>', page)
        self.post('/processing/control', urllib.parse.urlencode({'id': job_id, 'action': 'pause'}).encode(), 'application/x-www-form-urlencoded')
        self.assertEqual(self.worker_jobs()[0]['status'], 'pausing')
        Classifier.release.set()
        self.wait_for(lambda: self.worker_jobs()[0]['status'] == 'paused')
        self.post('/processing/control', urllib.parse.urlencode({'id': job_id, 'action': 'resume'}).encode(), 'application/x-www-form-urlencoded')
        self.wait_for(lambda: self.worker_jobs()[0]['status'] == 'completed')
        page = self.get('/processing')
        self.assertIn('A test invoice.', page)
        self.assertIn('100%', page)
        self.assertIn('invoice', page)
        self.assertIn('Classification completed', self.get(f'/processing/logs?id={job_id}'))
        unit_page = self.get(f'/processing/result?id={job_id}&unit=0')
        self.assertIn('Invoice &lt;script&gt; 123', unit_page)
        self.assertNotIn('Next unit', unit_page)
        self.assertEqual(len(Classifier.calls), 2)
        # The worker remains operational independently of the web process.
        self.web.terminate()
        self.web.wait(timeout=5)
        self.assertEqual(self.worker_jobs()[0]['status'], 'completed')
        req = urllib.request.Request(self.worker_base + f'/api/jobs/{job_id}/delete', data=b'', headers={'X-Worker-Token': TOKEN})
        urllib.request.urlopen(req, timeout=3).close()
        self.assertEqual(self.worker_jobs(), [])


if __name__ == '__main__':
    unittest.main()

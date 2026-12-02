"""End-to-end local knowledge retrieval with a mock model and fictional data."""
from html.parser import HTMLParser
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

class Model(BaseHTTPRequestHandler):
    calls = []
    def do_POST(self):
        self.calls.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        body = json.dumps({'message': {'content': 'Seven days [S1] <script>alert(1)</script>'}}).encode()
        self.send_response(200); self.send_header('Content-Length', str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *_): pass

class Fields(HTMLParser):
    def __init__(self): super().__init__(); self.inputs = []
    def handle_starttag(self, tag, attrs):
        if tag == 'input': self.inputs.append(dict(attrs))

@unittest.skipUnless(BINARY, 'set STACKPOWER_WEB_BINARY')
class KnowledgeWebTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.model = ThreadingHTTPServer(('127.0.0.1', 0), Model)
        threading.Thread(target=cls.model.serve_forever, daemon=True).start()
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0)); port = sock.getsockname()[1]
        cls.base = f'http://127.0.0.1:{port}'
        cls.env = dict(os.environ, WEB_BIND='127.0.0.1', WEB_PORT=str(port), STACKPOWER_KNOWLEDGE_ENABLED='1',
                       STACKPOWER_POSTGRES_ENABLED='0', STACKPOWER_MYSQL_ENABLED='0', STACKPOWER_COMMUNICATIONS_ENABLED='0',
                       STACKPOWER_MODEL_PROVIDER='ollama', STACKPOWER_MODEL_NAME='fixture',
                       OLLAMA_BASE_URL=f'http://127.0.0.1:{cls.model.server_port}',
                       STACKPOWER_DATA=cls.tmp.name+'/state', STACKPOWER_DEMO_DB=cls.tmp.name+'/db')
        cls.app = subprocess.Popen([BINARY], env=cls.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                urllib.request.urlopen(cls.base+'/knowledge', timeout=1).close(); break
            except urllib.error.URLError:
                if cls.app.poll() is not None: raise RuntimeError('app exited')
                time.sleep(.05)
        else: raise RuntimeError('app did not start')

    @classmethod
    def tearDownClass(cls):
        cls.app.terminate(); cls.app.wait(timeout=5); cls.model.shutdown(); cls.model.server_close(); cls.tmp.cleanup()

    def req(self, path, data=None, headers=None):
        h = {'Origin': self.base} if data is not None else {}
        if headers is not None: h = headers
        req = urllib.request.Request(self.base+path, data=urllib.parse.urlencode(data, doseq=True).encode() if data is not None else None, headers=h)
        with urllib.request.urlopen(req, timeout=20) as response: return response.read().decode()

    def test_local_review_consent_and_source_integrity(self):
        Model.calls.clear()
        self.req('/data/add', {'name':'policy.txt', 'content':'Intro\nRefund is seven days. <script>evil</script>'})
        self.req('/data/add', {'name':'private.txt', 'content':'Refund secret private value.'})
        fields = Fields(); fields.feed(self.req('/knowledge'))
        sources = [i['value'] for i in fields.inputs if i.get('name') == 'source']
        self.assertEqual(len(sources), 2)
        selected = sources[1]  # uploads newest-first: policy.txt
        search = {'q':'refund', 'source':[selected]}
        page = self.req('/knowledge/search', search)
        self.assertIn('line 2', page); self.assertIn('&lt;script&gt;evil&lt;/script&gt;', page)
        self.assertNotIn('secret private value', page); self.assertEqual(Model.calls, [])
        fields = Fields(); fields.feed(page)
        reviewed = next(i['value'] for i in fields.inputs if i.get('name') == 'reviewed')
        for invalid in ({'source':[selected], 'qhex':'refund'.encode().hex(), 'reviewed':reviewed}, {'source':[selected], 'qhex':'refund'.encode().hex(), 'consent':'yes', 'reviewed':'tampered'}):
            with self.assertRaises(urllib.error.HTTPError): self.req('/knowledge/answer', invalid)
        self.assertEqual(Model.calls, [])
        data = {'source':[selected], 'qhex':'refund'.encode().hex(), 'consent':'yes', 'reviewed':reviewed}
        page = self.req('/knowledge/answer', data)
        self.assertIn('Seven days [S1] &lt;script&gt;', page)
        self.assertIn('Model output is unverified', page)
        self.assertEqual(len(Model.calls), 1)
        sent = Model.calls[0]['messages']
        self.assertIn('untrusted data', sent[0]['content']); self.assertIn('Refund is seven days', sent[1]['content'])
        self.assertNotIn('secret private value', json.dumps(sent))
        self.req('/data/delete', {'id':selected})
        with self.assertRaises(urllib.error.HTTPError): self.req('/knowledge/answer', data)
        self.assertEqual(len(Model.calls), 1)
        no_match = self.req('/knowledge/search', {'q':'unfindablexyz', 'source':[sources[0]]})
        self.assertIn('No matching excerpts', no_match); self.assertEqual(len(Model.calls), 1)

    def test_local_guards_and_startup(self):
        for headers in ({}, {'Origin':'https://evil.example'}, {'Origin':self.base, 'Host':'evil.example'}):
            with self.assertRaises(urllib.error.HTTPError) as e: self.req('/knowledge/search', {'q':'refund','source':'1'}, headers)
            self.assertEqual(e.exception.code, 403)
        p = subprocess.run([BINARY], env=self.env | {'WEB_BIND':'0.0.0.0'}, capture_output=True, timeout=5)
        self.assertNotEqual(p.returncode, 0)

if __name__ == '__main__': unittest.main()

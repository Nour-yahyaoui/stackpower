"""Integration routing tests with a fake transport, no live provider or email."""
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request

BINARY = os.getenv('STACKPOWER_WEB_BINARY')
TOKEN = 'test-local-communications-token-1234'


@unittest.skipUnless(BINARY, 'set STACKPOWER_WEB_BINARY to exercise web integration')
class CommunicationsWebTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        root = Path(cls.tmp.name)
        cls.log = root / 'calls.jsonl'
        python = root / 'fake-python'
        python.write_text('''#!%s
import json, secrets, sys
args={}
for line in sys.stdin.read().splitlines():
    key,value=line.split('\\t',1)
    args[key]=bytes.fromhex(value).decode()
action=sys.argv[-1]
with open(%r,'a') as f: f.write(json.dumps({'action':action,'args':args})+'\\n')
def out(*v): print('\\t'.join(x.encode().hex() for x in v))
if action=='nonce': out('OK',secrets.token_urlsafe(32))
elif action=='inbox':
    out('OK')
    out('MAIL','<sender>','<script>','today','message <img onerror=x>')
elif action=='start': out('OK','https://accounts.google.com/o/oauth2/v2/auth?test=1')
else: out('OK','accepted')
''' % (sys.executable, str(cls.log)))
        python.chmod(0o700)
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        cls.base = f'http://127.0.0.1:{port}'
        env = dict(os.environ, STACKPOWER_COMMUNICATIONS_ENABLED='1', STACKPOWER_COMMUNICATIONS_TOKEN=TOKEN,
                   STACKPOWER_ALLOW_EMAIL_SEND='1', STACKPOWER_ALLOW_WHATSAPP_SEND='1', STACKPOWER_COMMUNICATIONS_PYTHON=str(python),
                   WEB_BIND='127.0.0.1', WEB_PORT=str(port), STACKPOWER_DATA=str(root/'state'),
                   STACKPOWER_DEMO_DB=str(root/'demo.db'), STACKPOWER_MODEL_PROVIDER='offline', STACKPOWER_MYSQL_ENABLED='0')
        cls.app = subprocess.Popen([BINARY], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                urllib.request.urlopen(cls.base + '/integrations', timeout=1).close()
                break
            except urllib.error.URLError:
                if cls.app.poll() is not None: raise RuntimeError('server exited')
                time.sleep(.05)
        else:
            raise RuntimeError('server did not start')

    @classmethod
    def tearDownClass(cls):
        cls.app.terminate()
        cls.app.wait(timeout=5)
        cls.tmp.cleanup()

    def post(self, route, data, headers=None):
        req = urllib.request.Request(self.base + route, data=urllib.parse.urlencode(data).encode(), headers=headers or {})
        return urllib.request.urlopen(req, timeout=5).read().decode()

    def calls(self, action):
        return [json.loads(line) for line in self.log.read_text().splitlines() if json.loads(line)['action'] == action]

    def test_gmail_agent_and_approval_are_local_escaped_and_single_use(self):
        with self.assertRaises(urllib.error.HTTPError) as err:
            self.post('/gmail/inbox', {'access_token': 'wrong'})
        self.assertEqual(err.exception.code, 403)
        page = self.post('/agent', {'q': 'please read my inbox', 'access_token': TOKEN})
        self.assertNotIn(TOKEN, page)
        self.assertIn('&lt;script&gt;', page)
        self.assertIn('message &lt;img onerror=x&gt;', page)
        self.assertNotIn('<script>', page)
        page = self.post('/agent', {'q': 'send email to test@example.com subject: Hi message: Hello'})
        self.assertIn("value='test@example.com'", page)
        self.assertIn("value='Hi'", page)
        self.assertIn('>Hello</textarea>', page)
        page = self.post('/gmail/preview', {'access_token':TOKEN,'to':'test@example.com','subject':'Subject','body':'original body'})
        nonce = re.search(r"name='nonce' value='([^']+)'", page).group(1)
        with self.assertRaises(urllib.error.HTTPError):
            self.post('/communications/approve', {'access_token':TOKEN,'nonce':nonce})
        page = self.post('/communications/approve', {'access_token':TOKEN,'nonce':nonce,'approved':'yes','to':'attacker@example.com','body':'modified'})
        self.assertIn('Gmail accepted', page)
        sent = self.calls('email')[-1]['args']
        self.assertEqual(sent, {'to':'test@example.com','subject':'Subject','body':'original body'})
        with self.assertRaises(urllib.error.HTTPError):
            self.post('/communications/approve', {'access_token':TOKEN,'nonce':nonce,'approved':'yes'})
        self.assertEqual(len(self.calls('email')), 1)

    def test_whatsapp_personal_and_business_and_origin_checks(self):
        page = self.post('/whatsapp/personal', {'to':'21612345678','body':'Salut & bonjour'})
        self.assertIn('https://wa.me/21612345678?text=Salut%20%26%20bonjour', page)
        self.assertIn('Nothing has been sent', page)
        page = self.post('/whatsapp/preview', {'access_token':TOKEN,'to':'21612345678','body':'Hello'})
        nonce = re.search(r"name='nonce' value='([^']+)'", page).group(1)
        self.post('/communications/approve', {'access_token':TOKEN,'nonce':nonce,'approved':'yes'})
        self.assertEqual(self.calls('whatsapp')[-1]['args'], {'to':'21612345678','body':'Hello'})
        with self.assertRaises(urllib.error.HTTPError) as err:
            self.post('/gmail/inbox', {'access_token':TOKEN}, {'Origin':'https://evil.example'})
        self.assertEqual(err.exception.code, 403)
        with self.assertRaises(urllib.error.HTTPError) as err:
            req = urllib.request.Request(self.base + '/integrations', headers={'Host': 'evil.example'})
            urllib.request.urlopen(req, timeout=3)
        self.assertEqual(err.exception.code, 403)

    def test_communications_mode_rejects_public_binding(self):
        env = dict(os.environ, STACKPOWER_COMMUNICATIONS_ENABLED='1', STACKPOWER_COMMUNICATIONS_TOKEN=TOKEN,
                   WEB_BIND='0.0.0.0', WEB_PORT='0', STACKPOWER_DATA=str(Path(self.tmp.name)/'other-state'),
                   STACKPOWER_DEMO_DB=str(Path(self.tmp.name)/'other.db'), STACKPOWER_MODEL_PROVIDER='offline', STACKPOWER_MYSQL_ENABLED='0')
        proc = subprocess.run([BINARY], env=env, capture_output=True, timeout=5)
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn(b'WEB_BIND=127.0.0.1', proc.stderr)


if __name__ == '__main__':
    unittest.main()

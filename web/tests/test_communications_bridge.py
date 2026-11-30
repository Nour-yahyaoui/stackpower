import base64
from concurrent.futures import ThreadPoolExecutor
from email import policy
from email.parser import BytesParser
import importlib.util
import os
from pathlib import Path
import tempfile
import threading
import time
import unittest
import urllib.parse
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('communications_bridge', Path(__file__).resolve().parents[1] / 'communications_bridge.py')
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)


class CommunicationsBridgeTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.env = patch.dict(os.environ, {'STACKPOWER_GMAIL_DIR': self.tmp.name, 'GMAIL_CLIENT_ID': 'demo-client',
                                          'GMAIL_CLIENT_SECRET': 'demo-secret', 'SP_GMAIL_REDIRECT': 'http://127.0.0.1:5173/gmail/callback'}, clear=True)
        self.env.start()

    def tearDown(self):
        self.env.stop()
        self.tmp.cleanup()

    def test_oauth_pkce_state_scope_and_one_time_callback(self):
        url = bridge.oauth_start()
        parts = urllib.parse.urlsplit(url)
        self.assertEqual(parts.netloc, 'accounts.google.com')
        query = urllib.parse.parse_qs(parts.query)
        self.assertEqual(query['code_challenge_method'], ['S256'])
        state = query['state'][0]
        with self.assertRaises(bridge.BridgeError):
            bridge.oauth_finish('wrong-state', 'auth-code')
        self.assertTrue((Path(self.tmp.name) / 'pending.json').exists())
        def fake(url, data, headers):
            self.assertEqual(url, bridge.GOOGLE_TOKEN)
            params = urllib.parse.parse_qs(data.decode())
            self.assertEqual(params['code'], ['auth-code'])
            self.assertTrue(params['code_verifier'][0])
            return {'refresh_token': 'private-refresh', 'scope': ' '.join(bridge.SCOPES)}
        with patch.object(bridge, 'request_json', side_effect=fake):
            bridge.oauth_finish(state, 'auth-code')
            with self.assertRaises(bridge.BridgeError):
                bridge.oauth_finish(state, 'auth-code')
        creds = Path(self.tmp.name) / 'gmail.json'
        self.assertTrue(creds.exists())
        if os.name != 'nt':
            self.assertEqual(creds.stat().st_mode & 0o777, 0o600)
        self.assertNotIn('private-refresh', url)

    def test_concurrent_oauth_start_does_not_consume_new_state(self):
        state = urllib.parse.parse_qs(urllib.parse.urlsplit(bridge.oauth_start()).query)['state'][0]
        read_done, release, start_attempt = threading.Event(), threading.Event(), threading.Event()
        original_read = Path.read_text
        def paused_read(path, *args, **kwargs):
            contents = original_read(path, *args, **kwargs)
            if path.name == 'pending.json' and threading.current_thread().name.startswith('callback'):
                read_done.set()
                if not release.wait(3):
                    raise RuntimeError('test timed out')
            return contents
        with patch.object(Path, 'read_text', paused_read), patch.object(bridge, 'request_json', return_value={'refresh_token': 'x', 'scope': ' '.join(bridge.SCOPES)}):
            with ThreadPoolExecutor(max_workers=1, thread_name_prefix='callback') as callbacks, ThreadPoolExecutor(max_workers=1) as starts:
                first = callbacks.submit(bridge.oauth_finish, state, 'code')
                try:
                    self.assertTrue(read_done.wait(3))
                    def start_next():
                        start_attempt.set()
                        return bridge.oauth_start()
                    second = starts.submit(start_next)
                    self.assertTrue(start_attempt.wait(3))
                    with self.assertRaises(TimeoutError):
                        second.result(timeout=0.1)
                finally:
                    release.set()
                first.result(timeout=3)
                new_state = urllib.parse.parse_qs(urllib.parse.urlsplit(second.result(timeout=3)).query)['state'][0]
                self.assertNotEqual(state, new_state)
                bridge.oauth_finish(new_state, 'another-code')

    def test_disconnect_waits_for_inflight_callback(self):
        state = urllib.parse.parse_qs(urllib.parse.urlsplit(bridge.oauth_start()).query)['state'][0]
        exchanging, release, disconnect_attempt = threading.Event(), threading.Event(), threading.Event()
        def exchange(*args):
            exchanging.set()
            if not release.wait(3):
                raise RuntimeError('test timed out')
            return {'refresh_token': 'x', 'scope': ' '.join(bridge.SCOPES)}
        with patch.object(bridge, 'request_json', side_effect=exchange), ThreadPoolExecutor(max_workers=2) as pool:
            callback = pool.submit(bridge.oauth_finish, state, 'code')
            try:
                self.assertTrue(exchanging.wait(3))
                def disconnect_next():
                    disconnect_attempt.set()
                    bridge.disconnect()
                disconnect = pool.submit(disconnect_next)
                self.assertTrue(disconnect_attempt.wait(3))
                with self.assertRaises(TimeoutError):
                    disconnect.result(timeout=0.1)
            finally:
                release.set()
            callback.result(timeout=3)
            disconnect.result(timeout=3)
        self.assertFalse((Path(self.tmp.name) / 'gmail.json').exists())
        self.assertFalse((Path(self.tmp.name) / 'pending.json').exists())

    def test_expired_and_missing_scope_rejected(self):
        url = bridge.oauth_start()
        state = urllib.parse.parse_qs(urllib.parse.urlsplit(url).query)['state'][0]
        pending_path = Path(self.tmp.name) / 'pending.json'
        pending = __import__('json').loads(pending_path.read_text())
        pending['created'] = time.time() - 601
        pending_path.write_text(__import__('json').dumps(pending))
        with self.assertRaises(bridge.BridgeError): bridge.oauth_finish(state, 'code')
        url = bridge.oauth_start()
        state = urllib.parse.parse_qs(urllib.parse.urlsplit(url).query)['state'][0]
        with patch.object(bridge, 'request_json', return_value={'refresh_token': 'x', 'scope': bridge.SCOPES[0]}):
            with self.assertRaises(bridge.BridgeError): bridge.oauth_finish(state, 'code')
        self.assertFalse((Path(self.tmp.name) / 'gmail.json').exists())

    def test_inbox_reads_plain_text_without_html_or_separate_attachments(self):
        text = base64.urlsafe_b64encode('Bonjour été'.encode()).decode().rstrip('=')
        def get(token, path):
            if path.startswith('/messages?'):
                return {'messages': [{'id': '123'}]}
            return {'payload': {'headers': [{'name': 'From', 'value': '<sender>'}, {'name': 'Subject', 'value': 'Bonjour'}],
                                'parts': [{'mimeType': 'text/plain', 'body': {'data': text}},
                                          {'mimeType': 'text/html', 'body': {'data': text}},
                                          {'mimeType': 'text/plain', 'filename': 'secret.txt', 'body': {'data': text}}]}}
        with patch.object(bridge, 'access_token', return_value='token'), patch.object(bridge, 'gmail_get', side_effect=get):
            rows = bridge.inbox()
        self.assertEqual(rows[0][0], '<sender>')
        self.assertEqual(rows[0][3], 'Bonjour été')

    def test_gmail_mime_and_header_injection(self):
        captured = {}
        def request(url, data, headers):
            captured.update(url=url, data=__import__('json').loads(data), headers=headers)
            return {'id': 'sent-id'}
        with patch.object(bridge, 'access_token', return_value='private-token'), patch.object(bridge, 'request_json', side_effect=request):
            self.assertEqual(bridge.send_email('test@example.com', 'Été', 'Bonjour'), 'sent-id')
            with self.assertRaises(bridge.BridgeError): bridge.send_email('x@example.com\r\nBcc:bad@example.com', 'x', 'x')
        self.assertEqual(captured['url'], bridge.GMAIL + '/messages/send')
        msg = BytesParser(policy=policy.default).parsebytes(base64.urlsafe_b64decode(captured['data']['raw']))
        self.assertEqual(msg['To'], 'test@example.com')
        self.assertEqual(msg['Subject'], 'Été')
        self.assertIn('Bonjour', msg.get_content())
        self.assertNotIn('private-token', captured['data']['raw'])

    def test_whatsapp_official_api_payload(self):
        captured = {}
        def request(url, data, headers):
            captured.update(url=url, data=__import__('json').loads(data), headers=headers)
            return {'messages': [{'id': 'wamid.test'}]}
        with patch.dict(os.environ, {'WHATSAPP_ACCESS_TOKEN': 'secret-token', 'WHATSAPP_PHONE_NUMBER_ID': '1234'}), patch.object(bridge, 'request_json', side_effect=request):
            self.assertEqual(bridge.send_whatsapp('21612345678', 'Hello'), 'wamid.test')
            with self.assertRaises(bridge.BridgeError): bridge.send_whatsapp('../bad', 'Hello')
        self.assertEqual(captured['url'], 'https://graph.facebook.com/v23.0/1234/messages')
        self.assertEqual(captured['data']['text']['body'], 'Hello')
        self.assertEqual(captured['headers']['Authorization'], 'Bearer secret-token')


if __name__ == '__main__':
    unittest.main()

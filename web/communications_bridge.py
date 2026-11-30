"""Local, server-side Gmail OAuth / WhatsApp Cloud transport.

Invoked by the Rust app with a small hex-encoded stdin protocol. Provider
credentials and message contents never appear in argv or logs. No dependencies
outside the Python standard library. This is not a production secrets manager.
"""
import base64
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from email.message import EmailMessage
from functools import wraps

GOOGLE_AUTH = 'https://accounts.google.com/o/oauth2/v2/auth'
GOOGLE_TOKEN = 'https://oauth2.googleapis.com/token'
GMAIL = 'https://gmail.googleapis.com/gmail/v1/users/me'
SCOPES = ('https://www.googleapis.com/auth/gmail.readonly', 'https://www.googleapis.com/auth/gmail.send')


class BridgeError(Exception):
    pass


def directory():
    path = Path(os.getenv('STACKPOWER_GMAIL_DIR', '../data/communications'))
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    return path


def save_private(path, value):
    temp = path.with_name(path.name + '.' + secrets.token_hex(12))
    try:
        with os.fdopen(os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), 'w', encoding='utf-8') as f:
            json.dump(value, f)
        os.replace(temp, path)
    finally:
        temp.unlink(missing_ok=True)


def config():
    client_id = os.getenv('GMAIL_CLIENT_ID', '').strip()
    client_secret = os.getenv('GMAIL_CLIENT_SECRET', '').strip()
    redirect = os.getenv('SP_GMAIL_REDIRECT', '')
    if not client_id or not client_secret or not re.fullmatch(r'http://127\.0\.0\.1:[0-9]{1,5}/gmail/callback', redirect):
        raise BridgeError('CONFIG')
    return client_id, client_secret, redirect


def serialized_oauth(function):
    """Serialize pending-state and credential updates across bridge processes.

    The lock file is never removed: unlinking it could give concurrent processes
    different locks. Hold it through the code exchange so a completed disconnect
    cannot be undone by an in-flight callback.
    """
    @wraps(function)
    def locked(*args, **kwargs):
        path = directory() / 'oauth.lock'
        with os.fdopen(os.open(path, os.O_RDWR | os.O_CREAT, 0o600), 'r+b') as lock:
            if os.name == 'nt':
                import msvcrt
                if os.fstat(lock.fileno()).st_size == 0:
                    lock.write(b'0')
                    lock.flush()
                lock.seek(0)
                msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
            else:
                import fcntl
                fcntl.flock(lock.fileno(), fcntl.LOCK_EX)
            try:
                return function(*args, **kwargs)
            finally:
                if os.name == 'nt':
                    lock.seek(0)
                    msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)
                else:
                    fcntl.flock(lock.fileno(), fcntl.LOCK_UN)
    return locked


@serialized_oauth
def oauth_start():
    client_id, _, redirect = config()
    state = secrets.token_urlsafe(32)
    verifier = secrets.token_urlsafe(64)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip('=')
    save_private(directory() / 'pending.json', {'state': state, 'verifier': verifier, 'redirect': redirect, 'created': time.time()})
    params = {'client_id': client_id, 'redirect_uri': redirect, 'response_type': 'code', 'scope': ' '.join(SCOPES),
              'access_type': 'offline', 'prompt': 'consent', 'state': state, 'code_challenge': challenge, 'code_challenge_method': 'S256'}
    return GOOGLE_AUTH + '?' + urllib.parse.urlencode(params)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def request_json(url, data=None, headers=None):
    request = urllib.request.Request(url, data=data, headers=headers or {})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    with opener.open(request, timeout=20) as response:
        raw = response.read(2_000_001)
    if len(raw) > 2_000_000:
        raise BridgeError('RESPONSE')
    return json.loads(raw)


@serialized_oauth
def oauth_finish(state, code):
    client_id, client_secret, redirect = config()
    path = directory() / 'pending.json'
    try:
        pending = json.loads(path.read_text(encoding='utf-8'))
        if not state or not hmac.compare_digest(state, pending['state']) or time.time() - pending['created'] > 600 or pending['redirect'] != redirect:
            raise BridgeError('STATE')
        # Consume the validated state while holding the cross-process OAuth lock.
        claimed = path.with_name('claimed-' + secrets.token_hex(12) + '.json')
        os.replace(path, claimed)
        claimed.unlink(missing_ok=True)
    except (OSError, KeyError, ValueError, TypeError) as exc:
        raise BridgeError('STATE') from exc
    if not code or len(code) > 4096:
        raise BridgeError('STATE')
    form = urllib.parse.urlencode({'code': code, 'client_id': client_id, 'client_secret': client_secret,
                                   'redirect_uri': redirect, 'grant_type': 'authorization_code', 'code_verifier': pending['verifier']}).encode()
    result = request_json(GOOGLE_TOKEN, form, {'Content-Type': 'application/x-www-form-urlencoded'})
    refresh = result.get('refresh_token')
    scopes = set(result.get('scope', '').split())
    if not isinstance(refresh, str) or not refresh or not set(SCOPES).issubset(scopes):
        raise BridgeError('SCOPE')
    save_private(directory() / 'gmail.json', {'refresh_token': refresh, 'client_id': client_id})


def access_token():
    client_id, client_secret, _ = config()
    try:
        creds = json.loads((directory() / 'gmail.json').read_text(encoding='utf-8'))
        if creds['client_id'] != client_id or not creds['refresh_token']:
            raise ValueError('different client')
    except (OSError, ValueError, KeyError, TypeError) as exc:
        raise BridgeError('NOT_CONNECTED') from exc
    form = urllib.parse.urlencode({'client_id': client_id, 'client_secret': client_secret,
                                   'refresh_token': creds['refresh_token'], 'grant_type': 'refresh_token'}).encode()
    result = request_json(GOOGLE_TOKEN, form, {'Content-Type': 'application/x-www-form-urlencoded'})
    token = result.get('access_token')
    if not isinstance(token, str) or not token:
        raise BridgeError('AUTH')
    return token


def gmail_get(token, path):
    return request_json(GMAIL + path, headers={'Authorization': 'Bearer ' + token})


def text_parts(payload, depth=0):
    """Return inline text/plain bodies only; never download attachments or HTML."""
    if depth > 15 or not isinstance(payload, dict):
        return []
    parts = []
    body = payload.get('body', {})
    if payload.get('mimeType') == 'text/plain' and not payload.get('filename') and isinstance(body, dict) and isinstance(body.get('data'), str):
        encoded = body['data']
        try:
            raw = base64.urlsafe_b64decode(encoded + '=' * (-len(encoded) % 4))
            parts.append(raw.decode('utf-8', errors='replace'))
        except (ValueError, UnicodeError):
            pass
    for child in payload.get('parts', [])[:100]:
        parts.extend(text_parts(child, depth + 1))
    return parts


def inbox():
    token = access_token()
    listing = gmail_get(token, '/messages?labelIds=INBOX&maxResults=5')
    result = []
    for item in listing.get('messages', [])[:5]:
        message_id = item.get('id', '')
        if not re.fullmatch(r'[A-Za-z0-9_-]{1,128}', message_id):
            raise BridgeError('RESPONSE')
        msg = gmail_get(token, '/messages/' + message_id + '?format=full')
        payload = msg.get('payload', {})
        headers = {h.get('name', '').lower(): h.get('value', '') for h in payload.get('headers', []) if isinstance(h, dict)}
        text = '\n'.join(text_parts(payload)) or msg.get('snippet', '')
        result.append((str(headers.get('from', ''))[:500], str(headers.get('subject', ''))[:500],
                       str(headers.get('date', ''))[:200], str(text)[:4000]))
    return result


def email_address(value):
    return bool(len(value) <= 254 and re.fullmatch(r"[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?", value))


def send_email(to, subject, body):
    if not email_address(to) or not subject.strip() or len(subject) > 200 or '\n' in subject or '\r' in subject or not body.strip() or len(body) > 10000:
        raise BridgeError('INPUT')
    token = access_token()
    message = EmailMessage()
    message['To'] = to
    message['Subject'] = subject
    message.set_content(body)
    raw = base64.urlsafe_b64encode(message.as_bytes()).decode('ascii')
    response = request_json(GMAIL + '/messages/send', json.dumps({'raw': raw}).encode(),
                            {'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
    if not isinstance(response.get('id'), str) or not response['id']:
        raise BridgeError('SEND_UNKNOWN')
    return response['id'][:128]


def send_whatsapp(to, body):
    token = os.getenv('WHATSAPP_ACCESS_TOKEN', '')
    phone_id = os.getenv('WHATSAPP_PHONE_NUMBER_ID', '')
    version = os.getenv('WHATSAPP_GRAPH_VERSION', 'v23.0')
    if not token or not re.fullmatch(r'[0-9]{1,30}', phone_id) or not re.fullmatch(r'v[0-9]{1,2}\.[0-9]', version):
        raise BridgeError('WA_CONFIG')
    if not re.fullmatch(r'[1-9][0-9]{7,14}', to) or not body.strip() or len(body) > 4096:
        raise BridgeError('INPUT')
    data = {'messaging_product': 'whatsapp', 'recipient_type': 'individual', 'to': to, 'type': 'text', 'text': {'body': body}}
    result = request_json(f'https://graph.facebook.com/{version}/{phone_id}/messages', json.dumps(data).encode(),
                          {'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
    ids = result.get('messages', [])
    if not ids or not isinstance(ids[0].get('id'), str):
        raise BridgeError('SEND_UNKNOWN')
    return ids[0]['id'][:256]


@serialized_oauth
def disconnect():
    # Local removal only; user can revoke Google access via account settings.
    (directory() / 'gmail.json').unlink(missing_ok=True)
    (directory() / 'pending.json').unlink(missing_ok=True)


def run(action, args):
    if action == 'nonce':
        return [('OK', secrets.token_urlsafe(32))]
    if action == 'start':
        return [('OK', oauth_start())]
    if action == 'callback':
        oauth_finish(args.get('state', ''), args.get('code', ''))
        return [('OK',)]
    if action == 'disconnect':
        disconnect()
        return [('OK',)]
    if action == 'inbox':
        return [('OK',)] + [('MAIL', *row) for row in inbox()]
    if action == 'email':
        return [('OK', send_email(args.get('to', ''), args.get('subject', ''), args.get('body', '')))]
    if action == 'whatsapp':
        return [('OK', send_whatsapp(args.get('to', ''), args.get('body', '')))]
    raise BridgeError('INPUT')


def emit(rows):
    for row in rows:
        print('\t'.join(str(item).encode('utf-8').hex() for item in row))


def main():
    action = sys.argv[1] if len(sys.argv) == 2 else ''
    try:
        args = {}
        for line in sys.stdin.read(100_000).splitlines():
            key, encoded = line.split('\t', 1)
            args[key] = bytes.fromhex(encoded).decode('utf-8')
        emit(run(action, args))
    except BridgeError as exc:
        emit([('ERROR', str(exc))])
    except (urllib.error.URLError, TimeoutError, OSError, ValueError, KeyError, TypeError):
        emit([('ERROR', 'NETWORK' if action not in ('email', 'whatsapp') else 'SEND_UNKNOWN')])
    except Exception:
        emit([('ERROR', 'UNKNOWN')])


if __name__ == '__main__':
    main()

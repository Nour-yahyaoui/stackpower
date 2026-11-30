"""Standalone local job service: HTTP control plane + one document worker."""
import argparse
import hmac
import json
import os
import re
import tempfile
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import processor
import store
from brain import BrainError, DocumentBrain


def run_job(job, brain):
    job_id = job['id']
    path = store.ROOT / job['path']
    try:
        if not store.checkpoint_status(job_id):
            return
        parts = processor.units(path, job['name'])
        if not parts:
            raise BrainError('No document content was found.')
        with store.db() as con:
            con.execute('UPDATE jobs SET total=? WHERE id=?', (len(parts) + 1, job_id))
            store.log(con, job_id, f'Discovered {len(parts)} unit(s); classification is the final step.')
        for idx, unit in enumerate(parts):
            if not store.checkpoint_status(job_id):
                return
            with store.db() as con:
                exists = con.execute('SELECT 1 FROM units WHERE job_id=? AND idx=?', (job_id, idx)).fetchone()
            if exists:
                continue
            with store.db() as con:
                store.log(con, job_id, 'Reading ' + unit[0] + '.')
            with tempfile.TemporaryDirectory(prefix='stackpower-page-') as scratch:
                text = processor.read_unit(path, unit, brain, scratch)
            if not isinstance(text, str) or not text.strip() or len(text) > processor.MAX_TEXT_PER_UNIT:
                raise BrainError('A unit was empty or exceeded the extracted text limit.')
            with store.db() as con:
                con.execute('INSERT INTO units(job_id,idx,label,text) VALUES(?,?,?,?)', (job_id, idx, unit[0], text))
                con.execute('UPDATE jobs SET done=(SELECT COUNT(*) FROM units WHERE job_id=?) WHERE id=?', (job_id, job_id))
                store.log(con, job_id, 'Finished ' + unit[0] + '.')
        if not store.checkpoint_status(job_id):
            return
        with store.db() as con:
            store.log(con, job_id, 'Classifying extracted text with the configured worker model.')
            content = '\n\n'.join(r['text'] for r in con.execute('SELECT text FROM units WHERE job_id=? ORDER BY idx', (job_id,)))
        category, summary = brain.classify(content)
        # Serialize the last checkpoint with a concurrent pause/stop request.
        with store.db() as con:
            con.execute('BEGIN IMMEDIATE')
            status = con.execute('SELECT status FROM jobs WHERE id=?', (job_id,)).fetchone()['status']
            if status in ('pausing', 'stopping'):
                new = 'paused' if status == 'pausing' else 'stopped'
                con.execute('UPDATE jobs SET status=? WHERE id=?', (new, job_id))
                store.log(con, job_id, 'Job ' + new + ' at the classification checkpoint.')
            else:
                con.execute("UPDATE jobs SET status='completed', done=total, category=?, summary=? WHERE id=? AND status='running'", (category, summary, job_id))
                store.log(con, job_id, 'Classification completed. Review the suggested category and summary.')
    except Exception as exc:
        # Do not expose model error payloads or document contents in logs.
        message = str(exc) if isinstance(exc, BrainError) else 'Processing failed. Check the worker setup and file format.'
        with store.db() as con:
            con.execute('BEGIN IMMEDIATE')
            status = con.execute('SELECT status FROM jobs WHERE id=?', (job_id,)).fetchone()['status']
            new = {'pausing': 'paused', 'stopping': 'stopped'}.get(status, 'failed')
            con.execute('UPDATE jobs SET status=? WHERE id=?', (new, job_id))
            store.log(con, job_id, message if new == 'failed' else 'Job ' + new + ' after an interrupted operation.')


def loop():
    brain = DocumentBrain()
    while True:
        try:
            job = store.claim()
            if job:
                run_job(job, brain)
            else:
                time.sleep(.5)
        except Exception:
            # Temporary ledger errors must not kill the processing thread.
            print('Worker loop error; retrying. Check the data directory.', flush=True)
            time.sleep(2)


def hexstr(value):
    return str(value).encode('utf-8').hex()


class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    token = ''

    def log_message(self, *args):
        pass

    def send(self, code, data, kind='text/plain; charset=utf-8'):
        self.send_response(code)
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(data)))
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Connection', 'close')
        self.end_headers()
        self.wfile.write(data)
        self.close_connection = True

    def authorized(self):
        host = self.headers.get('Host', '')
        token = self.headers.get('X-Worker-Token', '')
        return host == '127.0.0.1:' + str(self.server.server_port) and not self.headers.get('Origin') and token.isascii() and hmac.compare_digest(token, self.token)

    def do_GET(self):
        if not self.authorized():
            return self.send(403, b'Forbidden')
        route = urllib.parse.urlsplit(self.path).path
        if route == '/api/jobs':
            return self.send(200, json.dumps(store.snapshot(), ensure_ascii=False).encode(), 'application/json; charset=utf-8')
        match = re.fullmatch(r'/api/jobs/(\d+)/units/(\d+)', route)
        if match:
            with store.db() as con:
                row = con.execute('SELECT label,text FROM units WHERE job_id=? AND idx=?', tuple(map(int, match.groups()))).fetchone()
            return self.send(200, json.dumps(dict(row), ensure_ascii=False).encode(), 'application/json; charset=utf-8') if row else self.send(404, b'Not found')
        match = re.fullmatch(r'/logs/(\d+)', route)
        if match:
            with store.db() as con:
                job = con.execute('SELECT name FROM jobs WHERE id=?', (int(match[1]),)).fetchone()
                rows = con.execute('SELECT created,message FROM logs WHERE job_id=? ORDER BY id DESC LIMIT 500', (int(match[1]),)).fetchall()
            if not job:
                return self.send(404, b'Not found')
            lines = ['LOGS\t' + hexstr(job['name'])]
            lines += ['\t'.join(['LOG', hexstr(time.strftime('%Y-%m-%d %H:%M:%S UTC', time.gmtime(row['created']))), hexstr(row['message'])]) for row in rows]
            return self.send(200, ('\n'.join(lines) + '\n').encode())
        match = re.fullmatch(r'/unit/(\d+)/(\d+)', route)
        if match:
            with store.db() as con:
                job_id, idx = map(int, match.groups())
                row = con.execute('SELECT label,text FROM units WHERE job_id=? AND idx=?', (job_id, idx)).fetchone()
                next_exists = con.execute('SELECT 1 FROM units WHERE job_id=? AND idx=?', (job_id, idx + 1)).fetchone() is not None
            if not row:
                return self.send(404, b'Not found')
            return self.send(200, ('UNIT\t' + hexstr(row['label']) + '\t' + hexstr(row['text']) + '\t' + ('1' if next_exists else '0') + '\n').encode())
        if route == '/snapshot':
            lines = ['WORKER\t1']
            for job in store.snapshot():
                lines.append('\t'.join(['JOB', str(job['id']), hexstr(job['name']), job['status'], str(job['done']), str(job['total']), hexstr(job['category']), hexstr(job['summary']), hexstr(job['preview'])]))
                for item in job['logs']:
                    lines.append('\t'.join(['LOG', str(job['id']), hexstr(time.strftime('%H:%M:%S UTC', time.gmtime(item['created']))), hexstr(item['message'])]))
            return self.send(200, ('\n'.join(lines) + '\n').encode())
        self.send(404, b'Not found')

    def do_POST(self):
        if not self.authorized():
            return self.send(403, b'Forbidden')
        url = urllib.parse.urlsplit(self.path)
        try:
            length = int(self.headers.get('Content-Length', '-1'))
            if length < 0 or length > store.MAX_FILE:
                return self.send(413, b'File too large')
            if url.path == '/api/jobs':
                params = urllib.parse.parse_qs(url.query, keep_blank_values=True)
                names = params.get('name', [])
                if len(names) != 1:
                    raise ValueError('Invalid filename.')
                data = self.rfile.read(length)
                if len(data) != length:
                    raise ValueError('Incomplete upload.')
                job_id = store.enqueue(names[0], data)
                return self.send(201, str(job_id).encode())
            match = re.fullmatch(r'/api/jobs/(\d+)/(pause|stop|resume|delete)', url.path)
            if match and length == 0:
                if match[2] == 'delete':
                    store.delete(int(match[1]))
                else:
                    store.control(int(match[1]), match[2])
                return self.send(200, b'OK')
            self.send(404, b'Not found')
        except ValueError as exc:
            self.send(400, str(exc).encode())
        except Exception:
            self.send(500, b'Worker request failed.')


def lock_worker():
    """Only one service owns a queue; OS releases the lock on crash."""
    store.ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    lock = open(store.ROOT / 'worker.lock', 'a+b')
    try:
        if os.name == 'nt':
            import msvcrt
            lock.seek(0)
            if not lock.read(1):
                lock.write(b'0'); lock.flush()
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError as exc:
        lock.close()
        raise RuntimeError('A worker is already using this data directory.') from exc
    return lock


def main():
    parser = argparse.ArgumentParser(description='StackPower standalone document worker')
    parser.add_argument('--port', type=int, default=8788)
    args = parser.parse_args()
    token = os.getenv('STACKPOWER_WORKER_TOKEN', '')
    if len(token) < 24 or not token.isascii() or any(ord(c) < 33 or ord(c) > 126 for c in token):
        raise SystemExit('Set STACKPOWER_WORKER_TOKEN to a private ASCII token of at least 24 characters.')
    lock = lock_worker()
    store.setup()
    server = ThreadingHTTPServer(('127.0.0.1', args.port), Handler)
    Handler.token = token
    store.recover()
    threading.Thread(target=loop, daemon=True).start()
    print(f'Document worker listening on 127.0.0.1:{server.server_port}', flush=True)
    try:
        server.serve_forever()
    finally:
        server.server_close()
        lock.close()


if __name__ == '__main__':
    main()

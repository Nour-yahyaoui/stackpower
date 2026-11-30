"""SQLite job ledger and checkpoint protocol, independent of web UI."""
import os
import sqlite3
import time
import uuid
from pathlib import Path

ROOT = Path(os.getenv('STACKPOWER_WORKER_DATA', Path(__file__).resolve().parent.parent / 'data' / 'worker')).resolve()
MAX_FILE = 10 * 1024 * 1024
ALLOWED = {'.pdf', '.png', '.jpg', '.jpeg', '.xlsx', '.csv', '.txt', '.md'}


def db():
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    con = sqlite3.connect(ROOT / 'jobs.sqlite3', timeout=5)
    con.row_factory = sqlite3.Row
    con.execute('PRAGMA foreign_keys=ON')
    return con


def setup():
    with db() as con:
        con.executescript('''
        PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL,
          status TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0, total INTEGER NOT NULL DEFAULT 0,
          category TEXT NOT NULL DEFAULT '', summary TEXT NOT NULL DEFAULT '', created INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS units(job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
          idx INTEGER NOT NULL, label TEXT NOT NULL, text TEXT NOT NULL, PRIMARY KEY(job_id, idx));
        CREATE TABLE IF NOT EXISTS logs(id INTEGER PRIMARY KEY, job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
          created INTEGER NOT NULL, message TEXT NOT NULL);
        ''')


def log(con, job_id, message):
    con.execute('INSERT INTO logs(job_id,created,message) VALUES(?,?,?)', (job_id, int(time.time()), message[:500]))


def enqueue(name, content):
    if not name or len(name.encode()) > 200 or any(c in name for c in '/\\\x00\r\n') or Path(name).suffix.lower() not in ALLOWED:
        raise ValueError('Invalid filename or unsupported file type.')
    if not content or len(content) > MAX_FILE:
        raise ValueError('Choose a non-empty file up to 10 MiB.')
    ext = Path(name).suffix.lower()
    if (ext == '.pdf' and not content.startswith(b'%PDF-') or ext == '.png' and not content.startswith(b'\x89PNG\r\n\x1a\n') or ext in ('.jpg', '.jpeg') and not content.startswith(b'\xff\xd8\xff') or ext == '.xlsx' and not content.startswith(b'PK\x03\x04')):
        raise ValueError('File content does not match its extension.')
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    path = ROOT / (uuid.uuid4().hex + ext)
    try:
        with path.open('xb') as f:
            f.write(content)
        try:
            path.chmod(0o600)
        except OSError:
            pass
        with db() as con:
            cur = con.execute('INSERT INTO jobs(name,path,status,created) VALUES(?,?,?,?)', (name, path.name, 'queued', int(time.time())))
            log(con, cur.lastrowid, 'Job queued. Waiting for the worker.')
            return cur.lastrowid
    except Exception:
        path.unlink(missing_ok=True)
        raise


def recover():
    with db() as con:
        for row in con.execute("SELECT id,status FROM jobs WHERE status IN ('running','pausing','stopping')"):
            status = {'running': 'queued', 'pausing': 'paused', 'stopping': 'stopped'}[row['status']]
            con.execute('UPDATE jobs SET status=? WHERE id=?', (status, row['id']))
            log(con, row['id'], 'Worker restarted; recovered as ' + status + '.')


def claim():
    with db() as con:
        con.execute('BEGIN IMMEDIATE')
        row = con.execute("SELECT * FROM jobs WHERE status='queued' ORDER BY id LIMIT 1").fetchone()
        if row:
            con.execute("UPDATE jobs SET status='running' WHERE id=?", (row['id'],))
            log(con, row['id'], 'Worker started or resumed the document mission.')
        return dict(row) if row else None


def control(job_id, action):
    with db() as con:
        con.execute('BEGIN IMMEDIATE')
        row = con.execute('SELECT status FROM jobs WHERE id=?', (job_id,)).fetchone()
        if row is None:
            raise ValueError('Job not found.')
        current = row['status']
        transitions = {
            ('queued', 'pause'): 'paused', ('running', 'pause'): 'pausing',
            ('queued', 'stop'): 'stopped', ('paused', 'stop'): 'stopped', ('running', 'stop'): 'stopping', ('pausing', 'stop'): 'stopping',
            ('paused', 'resume'): 'queued', ('stopped', 'resume'): 'queued', ('failed', 'resume'): 'queued',
        }
        new = transitions.get((current, action))
        if not new:
            raise ValueError('This action is not available for the current job status.')
        con.execute('UPDATE jobs SET status=? WHERE id=?', (new, job_id))
        log(con, job_id, {'pausing': 'Pause requested; finishing the current unit.', 'stopping': 'Stop requested; finishing the current unit.', 'queued': 'Job resumed and queued.'}.get(new, 'Job ' + new + '.'))


def checkpoint_status(job_id):
    with db() as con:
        con.execute('BEGIN IMMEDIATE')
        status = con.execute('SELECT status FROM jobs WHERE id=?', (job_id,)).fetchone()['status']
        if status in ('pausing', 'stopping'):
            new = 'paused' if status == 'pausing' else 'stopped'
            con.execute('UPDATE jobs SET status=? WHERE id=?', (new, job_id))
            log(con, job_id, 'Job ' + new + ' at a checkpoint.')
            return False
        return status == 'running'


def delete(job_id):
    with db() as con:
        con.execute('BEGIN IMMEDIATE')
        row = con.execute('SELECT status,path FROM jobs WHERE id=?', (job_id,)).fetchone()
        if row is None:
            raise ValueError('Job not found.')
        if row['status'] not in ('completed', 'failed', 'paused', 'stopped'):
            raise ValueError('Stop the job before deleting it.')
        # Path is a generated basename, not the user-supplied name.
        (ROOT / row['path']).unlink(missing_ok=True)
        con.execute('DELETE FROM jobs WHERE id=?', (job_id,))


def snapshot():
    with db() as con:
        jobs = [dict(row) for row in con.execute('SELECT id,name,status,done,total,category,summary,created FROM jobs ORDER BY id DESC LIMIT 50')]
        for job in jobs:
            job['logs'] = [dict(r) for r in con.execute('SELECT created,message FROM logs WHERE job_id=? ORDER BY id DESC LIMIT 8', (job['id'],))]
            # Display is deliberately bounded; full output remains in the worker ledger.
            rows = con.execute('SELECT label,substr(text,1,12000) AS text FROM units WHERE job_id=? ORDER BY idx LIMIT 4', (job['id'],)).fetchall()
            job['preview'] = '\n\n'.join(r['label'] + '\n' + r['text'] for r in rows)[:12000]
        return jobs

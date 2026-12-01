"""Local-only PostgreSQL adapter. Credentials come from the server environment.

The only operations are a connection check and a bounded read of a configured
base table. No user or model-generated SQL is accepted.
"""
import os
import re
import ssl
import sys
import threading

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]{0,62}\Z")


def emit(*fields):
    print("\t".join(str(field).encode("utf-8").hex() for field in fields), flush=True)


def fail(code):
    emit("ERROR", code)
    raise SystemExit(1)


def main():
    # Covers DNS, network stalls and driver shutdown in addition to server timeouts.
    watchdog = threading.Timer(15, lambda: os._exit(1))
    watchdog.daemon = True
    watchdog.start()
    try:
        import psycopg
        from psycopg import sql
    except ImportError:
        fail("DRIVER_MISSING")
    host = os.environ.get("STACKPOWER_POSTGRES_HOST", "127.0.0.1")
    user = os.environ.get("STACKPOWER_POSTGRES_USER", "")
    password = os.environ.get("STACKPOWER_POSTGRES_PASSWORD", "")
    database = os.environ.get("STACKPOWER_POSTGRES_DATABASE", "")
    tables = [t.strip() for t in os.environ.get("STACKPOWER_POSTGRES_TABLES", "").split(",") if t.strip()]
    ca = os.environ.get("STACKPOWER_POSTGRES_CA", "")
    try:
        port = int(os.environ.get("STACKPOWER_POSTGRES_PORT", "5432"))
    except ValueError:
        fail("CONFIG")
    if (not host or len(host) > 253 or any(c in host for c in ",/\\ \t\r\n\0")
        or not 1 <= port <= 65535 or not database or len(database) > 128
        or not user or len(user) > 128 or user.lower() in {"postgres", "root", "admin"} or not password
        or not tables or len(tables) > 20 or len(set(tables)) != len(tables)
        or any(len(t.split('.')) != 2 or not all(IDENT.fullmatch(x) for x in t.split('.')) for t in tables)):
        fail("CONFIG")
    command = sys.stdin.readline(256).rstrip("\n")
    if command == "test":
        target = None
    elif command.startswith("read "):
        target = command[5:]
        if target not in tables:
            fail("NOT_ALLOWED")
    else:
        fail("CONFIG")
    local = host in {"127.0.0.1", "::1"}
    sslmode = "verify-full" if ca or not local else "disable"
    if sslmode == "verify-full":
        ca = ca or ssl.get_default_verify_paths().cafile or ""
        if not ca or not os.path.isfile(ca):
            fail("TLS_CONFIG")
    try:
        kwargs = dict(host=host, port=port, user=user, password=password, dbname=database,
                      connect_timeout=5, sslmode=sslmode, gssencmode="disable", client_encoding="utf8",
                      options="-c statement_timeout=5000 -c lock_timeout=2000 -c idle_in_transaction_session_timeout=5000")
        if ca:
            kwargs["sslrootcert"] = ca
        conn = psycopg.connect(**kwargs)
    except Exception:
        fail("CONNECT")
    try:
        conn.read_only = True
        with conn.cursor() as cur:
            cur.execute("SELECT current_setting('transaction_read_only'), rolsuper, rolbypassrls FROM pg_catalog.pg_roles WHERE rolname = current_user")
            role = cur.fetchone()
            if not role or role[0] != "on" or role[1] or role[2]:
                fail("ROLE")
            if target is None:
                emit("OK", "connection", "verified-read-only")
                return
            schema, table = target.split('.')
            cur.execute("SELECT 1 FROM information_schema.tables WHERE table_schema = %s AND table_name = %s AND table_type = 'BASE TABLE'", (schema, table))
            if not cur.fetchone():
                fail("TABLE")
            cur.execute("SELECT column_name FROM information_schema.columns WHERE table_schema = %s AND table_name = %s ORDER BY ordinal_position LIMIT 21", (schema, table))
            columns = [r[0] for r in cur.fetchall()]
            if not columns or len(columns) > 20:
                fail("COLUMNS")
            # Identifiers come from the allowlisted table's catalog and are quoted by psycopg.
            fields = sql.SQL(', ').join(sql.SQL('left({}::text, 256)').format(sql.Identifier(c)) for c in columns)
            query = sql.SQL('SELECT {} FROM {}.{} LIMIT 21').format(fields, sql.Identifier(schema), sql.Identifier(table))
            cur.execute(query)
            rows = cur.fetchall()
        emit("OK", target, "truncated" if len(rows) > 20 else "complete")
        emit("COLUMNS", *columns)
        for row in rows[:20]:
            emit("ROW", *("(NULL)" if value is None else value for value in row))
    except SystemExit:
        raise
    except Exception:
        fail("QUERY")
    finally:
        conn.close()


if __name__ == "__main__":
    main()

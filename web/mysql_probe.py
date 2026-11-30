"""Optional MySQL/MariaDB metadata probe; invoked by the Rust server, never by the browser."""
import os
import re
import ssl
import sys


def emit(*fields):
    print("\t".join(str(field).encode("utf-8").hex() for field in fields), flush=True)


def error(code):
    # Do not echo exceptions: some drivers embed connection details or credentials.
    emit("ERROR", code)
    sys.exit(1)


def main():
    try:
        import pymysql
    except ImportError:
        error("DRIVER_MISSING")

    host = os.environ.get("STACKPOWER_MYSQL_HOST", "127.0.0.1")
    user = os.environ.get("STACKPOWER_MYSQL_USER", "")
    password = os.environ.get("STACKPOWER_MYSQL_PASSWORD", "")
    database = os.environ.get("STACKPOWER_MYSQL_DATABASE", "")
    raw_tables = os.environ.get("STACKPOWER_MYSQL_TABLES", "")
    tables = [table.strip() for table in raw_tables.split(",") if table.strip()]
    charset = os.environ.get("STACKPOWER_MYSQL_CHARSET", "utf8mb4")
    try:
        port = int(os.environ.get("STACKPOWER_MYSQL_PORT", "3306"))
    except ValueError:
        error("CONFIG")
    if (not host or not 1 <= port <= 65535 or not database or len(database) > 64
        or not user or user.lower() == "root" or not password
        or not tables or len(tables) > 20 or len(set(tables)) != len(tables)
        or any(not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]{0,63}", name) for name in tables)
        or charset not in {"utf8mb4", "utf8", "latin1", "cp1256"}):
        error("CONFIG")

    # Only a literal loopback address may omit TLS. Names such as localhost are
    # deliberately excluded to avoid treating unexpected DNS resolutions as local.
    local = host in {"127.0.0.1", "::1"}
    ca_path = os.environ.get("STACKPOWER_MYSQL_CA", "")
    tls = None
    if not local and not ca_path:
        error("TLS_REQUIRED")
    if ca_path:
        try:
            tls = ssl.create_default_context(cafile=ca_path)
            tls.check_hostname = True
            tls.verify_mode = ssl.CERT_REQUIRED
        except (OSError, ValueError, ssl.SSLError):
            error("TLS_CONFIG")
    class StrictTLSConnection(pymysql.connections.Connection):
        def _request_authentication(self):
            # PyMySQL otherwise permits a silent plaintext fallback when the
            # server does not advertise TLS. Refuse before sending credentials.
            if tls is not None and not (self.server_capabilities & pymysql.constants.CLIENT.SSL):
                raise pymysql.err.OperationalError("Server does not support required TLS")
            return super()._request_authentication()

    try:
        connection = StrictTLSConnection(
            host=host, port=port, user=user, password=password, database=database,
            charset=charset, connect_timeout=3, read_timeout=5, write_timeout=5,
            ssl=tls, autocommit=True,
        )
    except Exception:
        error("CONNECT")
    try:
        with connection.cursor() as cursor:
            placeholders = ",".join(["%s"] * len(tables))
            # Schema/table names are parameters, never interpolated as identifiers.
            sql = ("SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE "
                   "FROM information_schema.COLUMNS WHERE BINARY TABLE_SCHEMA = BINARY %s "
                   "AND BINARY TABLE_NAME IN (" + placeholders + ") "
                   "ORDER BY TABLE_NAME, ORDINAL_POSITION LIMIT 201")
            cursor.execute(sql, (database, *tables))
            rows = cursor.fetchall()
    except Exception:
        error("QUERY")
    finally:
        connection.close()
    emit("OK", database, "truncated" if len(rows) > 200 else "complete")
    for row in rows[:200]:
        emit("COLUMN", *(str(value)[:256] for value in row))


if __name__ == "__main__":
    main()

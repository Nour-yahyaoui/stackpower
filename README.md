# StackPower

**Your company memory, data center, and workflow forge.** StackPower is an early demo of a workspace for exploring company knowledge, asking questions with sources, and sketching safe workflows for the fictional Tunisian company ESP4328.

> **Demo only, not production-ready.** Do not use real personal, confidential, or business information. The original full product specification is preserved in [SPECIFICATION.md](SPECIFICATION.md); this implementation covers only part of that scope.

## Run the Rust-rendered demo

Install a current stable [Rust toolchain](https://www.rust-lang.org/tools/install) and the SQLite 3 shared library (on Linux, `libsqlite3.so.0`; on macOS, `libsqlite3`), then:

```sh
cd web
cargo run
```

Open `http://localhost:5173`. Set `WEB_PORT` to change the port. The server binds to `0.0.0.0` so remote preview environments can access it; run it only in a trusted environment. No Node.js, npm, React, JavaScript build process, or external Rust packages are required for this demo. The executable dynamically links the system SQLite library; Windows requires a compatible SQLite library and linker setup. The optional model connector needs Python 3 (standard library only); the optional MySQL feature needs Python 3 and PyMySQL (see below).

```sh
cargo test
cargo build --release
```

The pages and HTML forms are rendered in `web/src/views.rs`; `web/src/model.rs` holds demo state and deterministic answers; `web/src/model_api.rs` is the single external model request/response adapter; `web/src/database.rs` initializes and queries SQLite; `web/src/server.rs` is the small standard-library HTTP server; `web/src/demo.rs` contains compiled-in example records; and `web/static/style.css` contains styling. The server embeds its CSS in the executable.

```text
Browser ── HTTP / HTML forms ──> Rust web demo
                                 ├─ Rust-rendered HTML + CSS
                                 ├─ optional model adapter → Groq or Ollama
                                 ├─ SQLite demo: customers, products, orders
                                 ├─ optional Python/PyMySQL metadata probe → MySQL / MariaDB
                                 ├─ compiled-in fictional example file data
                                 └─ local demo state file

Separate unfinished prototype: Actix Web ──> SQLite
```

## Demo capabilities

- Dashboard, Memory Center, Data Center, Agent Chat, Workflow Forge, workflows, integrations, activity log, and settings.
- Create, edit, delete and search memory entries. Browse example source columns and sample rows. Add UTF-8 `.txt`, `.md` and `.csv` files (maximum 100 KB) or paste their content. Uploaded text can be browsed and removed. XLSX and PDF uploads, spreadsheet parsing, and PDF text extraction are **not** implemented in this Rust frontend.
- The agent returns deterministic, source-labelled answers for payroll, inventory, COD, customer order payments, supplier invoices, contracts, refund policy and company profile from built-in sample records. For questions explicitly mentioning `database`, `sqlite`, `bdd`, or `base de données`, it can also perform real, predefined read-only SQLite queries (examples below). With an optional model enabled, submitted non-database questions go to Groq or Ollama instead; the model receives only the question, not workspace data. Example links still use the offline demo. It does not search arbitrary uploads or changed memory. File-example tool calls remain simulated; database query details are labelled separately.
- Workflow drafts are rule-based. Review the suggested steps, remove steps, choose a trigger, save, duplicate, archive, and record simulated dry runs. No workflow tools actually execute. Scheduling and webhooks are not implemented; email drafts require a retained human approval step.
- MySQL / XAMPP is an optional, local-only schema-discovery step, separate from the agent. It inspects only allowlisted table metadata and never reads company rows; see below.
- Gmail connection is simulated. Email composition displays a preview only: no Google account is accessed, no Gmail draft is created, and no email is sent.
- Ten fictional XLSX files and three Markdown documents are included in [`data/demo/esp4328/`](data/demo/esp4328/README.md). The demo uses the corresponding example records compiled into Rust; it does not parse the XLSX files at startup.

Demo state is stored **unencrypted on the server** in `data/stackpower-web.state` by default, not in the browser. Set `STACKPOWER_DATA` to change the state-file path; relative paths are resolved from the process working directory. Settings can reset this state but does not reset the SQLite database. The state is shared by visitors to the running server; it is not multi-tenant. Existing data from the previous React browser-local demo is not automatically migrated.

## Model provider: Groq now, Ollama later

All model request construction, HTTP sending, response parsing and provider-specific configuration are in **`web/src/model_api.rs`**. The rest of the web app uses the same `ModelClient::answer` interface; to add an incompatible provider, implement it in that file. Groq uses its HTTPS chat-completions API and Ollama uses `/api/chat` (non-streaming). This adapter invokes Python 3's standard library for HTTPS and JSON; no Python packages or extra Rust crates are needed. Set `STACKPOWER_MODEL_PYTHON` to the Python executable path if `python3` is not available (e.g. a full `python.exe` path on Windows).

The default is **offline**, with no model calls. To enable Groq, set environment variables in the terminal that starts the server (the app does not load `.env` files):

```sh
cd web
export STACKPOWER_MODEL_PROVIDER=groq
export STACKPOWER_MODEL_NAME=llama-3.3-70b-versatile
read -rs GROQ_API_KEY; export GROQ_API_KEY  # paste privately; do not include it in shell history
cargo run
```

In PowerShell, use `$env:STACKPOWER_MODEL_PROVIDER = 'groq'`, `$env:STACKPOWER_MODEL_NAME = 'llama-3.3-70b-versatile'`, then `$key = Read-Host 'Groq API key' -AsSecureString` and `$env:GROQ_API_KEY = [System.Net.NetworkCredential]::new('', $key).Password`, then `cargo run`. Do not put keys in code, Git, URLs, browser forms or chat. The server reads them from its environment; keep that environment private. Groq may charge for requests; model availability can change.

To switch to Ollama, install it on a machine reachable **from the server**, pull the model there and set:

```sh
export STACKPOWER_MODEL_PROVIDER=ollama
export STACKPOWER_MODEL_NAME=llama3.2          # an installed Ollama model
export OLLAMA_BASE_URL=http://127.0.0.1:11434 # replace with reachable server URL
cargo run
```

`OLLAMA_BASE_URL` is the base URL, not `/api/chat`; the default is `http://127.0.0.1:11434`. Configure Ollama itself to listen on an appropriate network interface if it is on another machine. The hosted preview's loopback is **not your computer**; use a network route reachable from the StackPower server, or run both locally. Plain HTTP on a LAN is unencrypted, and Ollama typically has no authentication by default: use a trusted network and a secured HTTPS gateway where appropriate; do not expose Ollama publicly. To return to offline mode, set `STACKPOWER_MODEL_PROVIDER=offline` or unset it and restart. An unknown provider, missing Groq key or missing Ollama model stops startup rather than silently changing providers.

Only submitting the Agent Chat form sends a non-database question to the configured service. The question and a short system instruction are transmitted, but **no memory, files, SQLite or MySQL data are attached**. Models cannot search company data and can hallucinate; their responses are explicitly labelled and have no claimed sources. Questions with SQLite keywords continue to use fixed local queries; example suggestion links are offline. Requests time out on network operations, are non-streaming and limited in size; an error is shown rather than falling back to a misleading demo answer. Responses are HTML-escaped. No API key is displayed in the app; provider error bodies are not shown. No live Groq or Ollama account/server was available for testing; protocol behavior is tested with local mocks. Run `cargo test` for adapter tests and, after `cargo build --release`, run `STACKPOWER_WEB_BINARY="$PWD/target/release/stackpower-web" python3 -m unittest discover -s tests` from `web` for the end-to-end routing test (plus the existing MySQL tests).

**Privacy and security:** Groq receives your prompt on its servers, subject to its policies; Ollama receives it on the configured server. Do not enter confidential information. This unauthenticated demo is not safe to expose to untrusted users: visitors can trigger paid model calls. Run it locally with `WEB_BIND=127.0.0.1` in a trusted environment; there is no production authentication, CSRF protection, rate limiting or secrets manager.

## SQLite demo database

On first startup, the web server creates `data/esp4328-demo.db` with three related tables and fictional records:

| Table | Initial rows | Fields |
|---|---:|---|
| `customers` | 4 | `id`, `name`, `city` |
| `products` | 4 | `id`, `name`, `unit_price_millimes`, `stock`, `reorder_level` |
| `orders` | 6 | `id`, customer/product foreign keys, `quantity`, `total_millimes`, `payment_status`, `order_date` |

Amounts are stored as integer millimes (1,000 millimes = 1 TND); each order's total is a snapshot. The **Demo Database** page reads the tables live, displaying up to 100 rows per table; the orders view joins customer and product names. The initial order total is **353.000 TND**, including paid and unpaid orders. The database is independent of the example XLSX files and the unfinished Actix prototype.

Try these in Agent Chat:

- `Database: list customers`
- `Database: show unpaid orders`
- `Database: what is total sales?`
- `Database: which products are low in stock?`
- `Database: list orders`

These route to fixed SQL queries opened read-only; user input is never interpreted as SQL. This is keyword matching, not an LLM or general natural-language querying. Lists display up to 100 results. In offline mode, sample-file questions without a database keyword continue to use the old deterministic examples. With an external model enabled, submitted non-database questions go to that model without access to the sample files. Answers give table links and show a description of the real database query.

Set `STACKPOWER_DEMO_DB` to use a different file path (relative paths are resolved from the process working directory). Initialization seeds only an empty unversioned database, and refuses an unrecognized nonempty one. Restarting preserves existing rows; **Settings → Reset workspace data does not reset SQLite**. To restore the seed, stop the server, remove the demo database file, and restart it. The database is unencrypted, ignored by Git, and not suitable for real sensitive data.

`cargo test` checks table counts, foreign keys, idempotent initialization, live query results after changing a record, missing databases, and refusal to seed an unrelated database. SQLite is accessed through a small internal wrapper around its system C API; the app never accepts raw user SQL.

## Optional MySQL / MariaDB connection (XAMPP)

This is a **first integration step**, not production connectivity. It tests a MySQL/MariaDB login and displays column names, types and nullability for explicitly allowlisted tables. It does **not** read business rows, modify data, expose raw SQL, or connect the agent to MySQL yet. Metadata can itself be sensitive: use only a fictional test database. MySQL runs wherever your Rust app runs; the hosted preview's `127.0.0.1` is the preview server, **not** your computer. To use XAMPP on your own machine, run StackPower locally on that same machine. Do not expose your XAMPP database to the Internet to make a preview work.

The Rust application remains the main application. This optional connector uses a small Python subprocess and the maintained PyMySQL driver; MySQL credentials are read from server environment variables, never from browser forms, command-line arguments, or Git. To avoid exposing schema metadata from the unauthenticated demo server, enabling the connector requires **`WEB_BIND=127.0.0.1`** and a separate random local access token. MySQL mode checks the Host and POST Origin; it cannot be used through the hosted preview. The local token is entered in the local page, not the MySQL password. There is no production authentication, rate limiting, tenant isolation or secrets manager.

### Local XAMPP test

1. Start MySQL in the XAMPP Control Panel. In phpMyAdmin, optionally run [`web/examples/xampp-demo.sql`](web/examples/xampp-demo.sql) to create a **new fictional test database**. It deliberately fails if `stackpower_xampp_demo` already exists; do not run the remaining statements against an existing database. Never point this demo at an important company database.
2. Using an administrator locally, create a dedicated **non-root** test account with a strong password and SELECT permissions **only on the approved tables**. For the sample database, the SQL pattern below is an example; replace the password locally and never share it in chat or commit it. Account host matching (`localhost` versus `127.0.0.1`) depends on your XAMPP/MySQL configuration.

   ```sql
   CREATE USER 'stackpower_reader'@'localhost' IDENTIFIED BY 'choose-a-strong-local-test-password';
   GRANT SELECT ON stackpower_xampp_demo.clients TO 'stackpower_reader'@'localhost';
   GRANT SELECT ON stackpower_xampp_demo.produits TO 'stackpower_reader'@'localhost';
   GRANT SELECT ON stackpower_xampp_demo.commandes TO 'stackpower_reader'@'localhost';
   ```

3. Install Python 3 and the optional driver. From the `web` directory, on Windows PowerShell:

   ```powershell
   py -3 -m venv .venv
   .\.venv\Scripts\python.exe -m pip install -r mysql-requirements.txt
   $env:STACKPOWER_MYSQL_PYTHON = (Resolve-Path .\.venv\Scripts\python.exe).Path
   ```

   On Linux/macOS use `python3 -m venv .venv`, `.venv/bin/python -m pip install -r mysql-requirements.txt` and `export STACKPOWER_MYSQL_PYTHON="$PWD/.venv/bin/python"`. No MySQL server or PyMySQL is needed for the SQLite-only demo.
4. Set the variables **in the terminal that launches StackPower**. For example, on PowerShell:

   ```powershell
   $env:WEB_BIND = '127.0.0.1'
   $env:STACKPOWER_MYSQL_ENABLED = '1'
   $env:STACKPOWER_MYSQL_HOST = '127.0.0.1'
   $env:STACKPOWER_MYSQL_PORT = '3306'
   $env:STACKPOWER_MYSQL_USER = 'stackpower_reader'
   $securePassword = Read-Host 'MySQL password' -AsSecureString
   $env:STACKPOWER_MYSQL_PASSWORD = [System.Net.NetworkCredential]::new('', $securePassword).Password
   $env:STACKPOWER_MYSQL_DATABASE = 'stackpower_xampp_demo'
   $env:STACKPOWER_MYSQL_TABLES = 'clients,produits,commandes'
   $env:STACKPOWER_MYSQL_CHARSET = 'utf8mb4'
   $env:STACKPOWER_MYSQL_ACCESS_TOKEN = & $env:STACKPOWER_MYSQL_PYTHON -c 'import secrets; print(secrets.token_urlsafe(32))'
   Write-Host "Local page token (do not share): $env:STACKPOWER_MYSQL_ACCESS_TOKEN"
   cargo run
   ```

   On Linux/macOS, set equivalent `export` variables; use `read -rs STACKPOWER_MYSQL_PASSWORD; export STACKPOWER_MYSQL_PASSWORD` to avoid displaying the password. The example variable list is in `web/.env.mysql.example`; **the app does not automatically load `.env` files**. `STACKPOWER_MYSQL_TABLES` is a comma-separated allowlist of up to 20 ASCII identifiers (`letters`, `digits`, `_`, starting with a letter or `_`). Schema names are sent as query parameters. Supported legacy connection character sets: `utf8mb4`, `utf8`, `latin1`, `cp1256`.
5. Open `http://127.0.0.1:5173/mysql` on the same computer. Enter the local access token printed in your terminal and select **Test connection**. Only up to 200 metadata columns are displayed. Keep the token private and never send it in chat.

For a non-loopback MySQL hostname or IP, `STACKPOWER_MYSQL_CA` must be the path to a trusted CA certificate and the certificate must match that host. TLS is verified and plaintext downgrade is rejected before authentication. The only hosts permitted without TLS are literal `127.0.0.1` and `::1`; `localhost` is treated as a hostname and requires TLS. For an old server without TLS, prefer a professionally configured authenticated SSH tunnel terminating at local loopback rather than exposing MySQL. Even with TLS, this demo is **not safe for production data**.

On Windows, the Rust app also needs an SQLite import library and DLL to compile and run. For example, install `sqlite3:x64-windows` using vcpkg, add its `installed\x64-windows\bin` to `PATH`, and add its `installed\x64-windows\lib` via `RUSTFLAGS=-L native=...`. Windows/XAMPP setup has not been tested in this environment; the local connector was exercised against a MySQL-protocol test fixture, not an actual XAMPP installation.

Run `cargo test` in `web` for Rust tests and `python -m unittest discover -s tests` for bridge tests. Optional wire-protocol fixture tests require `mysql-mimic` and PyMySQL; they are skipped if unavailable. The connector intentionally does not infer arbitrary legacy schemas or run user/LLM-generated SQL. Later integration requires explicit schema mapping, authorization, data classification, auditing, safe query plans, network controls, and testing against each legacy system.

## Experimental Actix backend

The separate `backend/` folder remains an unfinished Actix Web / SQLite prototype. It is **not connected to the Rust web demo** and has not been compiled or tested here because access to crates.io is unavailable in the build environment. With a Rust toolchain and crates.io access, its provisional setup is:

```sh
cd backend
cp .env.example .env
cargo run
```

The prototype defaults to port 8080 and a SQLite file at `../data/stackpower.db`. It implements basic memory and workflow JSON-record CRUD, health/meta, a memory keyword chat response, and a disabled Gmail send endpoint. Its workflow validator checks allowed tool names and basic argument shape, but does not execute steps or comprehensively validate arguments. The SQLite schema consists of `records(collection, id, document)` and an unused `activity` table.

| Method | Prototype endpoint | Behavior |
|---|---|---|
| GET | `/api/health`, `/api/meta` | Basic health and counts |
| GET, POST | `/api/memory`, `/api/workflows` | List/search using `?q=`, create |
| GET, PATCH, DELETE | `/api/memory/{id}`, `/api/workflows/{id}` | Read, update, delete |
| POST | `/api/agent/chat` | Simple memory keyword match |
| GET | `/api/gmail/status` | Reports unimplemented integration |
| POST | `/api/gmail/send` | Always forbidden |

Example prototype workflow JSON:

```json
{"name":"Salary report","steps":[{"tool":"data.read_excel","args":{}},{"tool":"human.approve","args":{},"approval_required":true},{"tool":"email.draft","args":{}}]}
```

`backend/.env.example` documents optional Groq key/model variables. A server-side Groq client skeleton exists but is not connected to an endpoint and has not been tested. Gmail OAuth and real sending are not implemented even with credentials present. Never commit API keys or put them in HTML.

## Limitations and security

The web server has no authentication, CSRF protection, tenant isolation, encryption, or production-grade HTTP hardening. The demonstration state is shared and persisted as plain text. It must not be exposed to untrusted users. No arbitrary code, user-generated SQL, LLM-generated SQL, or real email is executed by the demo. Further work is needed to integrate the Actix backend, support durable SQLite-backed workflows and file indexing, add PDF/OCR, test live model integrations and connect Gmail OAuth, implement execution and approvals, and provide production security, scheduling and audit logging. Potential future integrations include PostgreSQL/pgvector, Odoo, WooCommerce, WhatsApp Business, and additional local or hosted models.

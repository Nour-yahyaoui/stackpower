# StackPower agent

**Your company memory, data center, and workflow forge.** StackPower is an early demo of a workspace for exploring company knowledge, asking questions with sources, and sketching safe workflows for the fictional Tunisian company ESP4328.

> **Demo only, not production-ready.** Do not use real personal, confidential, or business information. The original full product specification is preserved in [SPECIFICATION.md](SPECIFICATION.md); this implementation covers only part of that scope.

## Run the Rust-rendered demo

Install a current stable [Rust toolchain](https://www.rust-lang.org/tools/install) and the SQLite 3 shared library (on Linux, `libsqlite3.so.0`; on macOS, `libsqlite3`), then:

```sh
cd web
cargo run
```

Open `http://localhost:5173`. This Rust web process is also the backend for chat; the separate unfinished `backend/` prototype is not needed. Set `WEB_PORT` to change the port. The server binds to `127.0.0.1` by default for local single-user use without a login. To expose a temporary hosted preview, set `WEB_BIND=0.0.0.0`, but only in a trusted environment; the server has no authentication. No Node.js, npm, React, or JavaScript build process is required to run the app; the compiled Tailwind stylesheet is included. The Rust build uses the `actix-icons` crate pinned to its 1.0.0 Git revision; Cargo downloads it on the first build. The executable dynamically links the system SQLite library; Windows requires a compatible SQLite library and linker setup. The optional model and communications connectors need Python 3 (standard library only); optional MySQL and PostgreSQL features need Python 3 and their respective drivers (see below).

```sh
cargo test
cargo build --release
```

The pages and HTML forms are rendered in `web/src/views.rs`; `web/src/model.rs` holds demo state and deterministic answers; `web/src/model_api.rs` is the single external model request/response adapter; `web/src/database.rs` initializes and queries SQLite; `web/src/server.rs` is the small standard-library HTTP server; `web/src/demo.rs` contains compiled-in example records; and `web/static/style.css` contains styling. The server embeds its compiled Tailwind CSS in the executable. To rebuild the stylesheet after editing Rust markup, install Node.js and run `cd web && npm ci && npm run build:css`. Tailwind is a development-only build tool. Icons are rendered server-side from `actix-icons`, so no CDN or client icon library is required at runtime. Use the header buttons to switch light/dark themes and collapse or expand navigation; drag the sidebar edge or use the arrow keys on its resize handle. These preferences are stored in the browser.

```text
Browser ── HTTP / HTML forms ──> Rust web demo
                                 ├─ Rust-rendered HTML + CSS
                                 ├─ optional local communications adapter → Gmail / WhatsApp Business
                                 ├─ optional model adapter → Groq or Ollama
                                 ├─ local job client → standalone worker → PaddleOCR-VL + Groq/Ollama
                                 ├─ SQLite demo: customers, products, orders
                                 ├─ optional Python/PyMySQL metadata probe → MySQL / MariaDB
                                 ├─ optional Python/psycopg read-only adapter → PostgreSQL
                                 ├─ compiled-in fictional example file data
                                 └─ local demo state file

Separate unfinished prototype: Actix Web ──> SQLite
```

## Demo capabilities

- Mission-control dashboard, Memory Center, Data Center, Agent Chat, Workflow Forge, workflows, integrations, activity log, and settings. The interface distinguishes supported controls from future capabilities; live mission telemetry, token/cost tracking, autonomous workflow execution, and a global approvals queue are not implemented.
- Create, edit, delete and search memory entries. Browse example source columns and sample rows. Add UTF-8 `.txt`, `.md` and `.csv` files (maximum 100 KB) or paste their content. Uploaded text can be browsed and removed. XLSX and PDF processing is available separately via the optional worker, not this original Data Center uploader.
- The optional standalone document worker queues PDF, image, spreadsheet and text jobs with progress, checkpoints and a suggested classification. It is independent of Agent Chat; see below.
- The agent returns deterministic, source-labelled answers for payroll, inventory, COD, customer order payments, supplier invoices, contracts, refund policy and company profile from built-in sample records. For questions explicitly mentioning `database`, `db`, `sqlite`, `bdd`, or `base de données`, it can also perform real, predefined read-only SQLite queries (examples below). With an optional model enabled, submitted non-database questions go to Groq or Ollama instead; the model receives only the question, not workspace data. Example links still use the offline demo. Ordinary Agent Chat does not search arbitrary uploads or changed memory; the separate opt-in Knowledge agent can search explicitly selected text uploads. File-example tool calls remain simulated; database query details are labelled separately.
- Workflow drafts are rule-based. Review the suggested steps, remove steps, choose a trigger, save, duplicate, archive, and record simulated dry runs. No workflow tools actually execute. Scheduling and webhooks are not implemented; email drafts require a retained human approval step.
- PostgreSQL is an optional local-only, bounded read-only integration for explicitly approved tables, including compatible hosted PostgreSQL. Agent commands display rows locally without sending them to the model; see below.
- MySQL / XAMPP is an optional, local-only schema-discovery step, separate from the agent. It inspects only allowlisted table metadata and never reads company rows; see below.
- Personal WhatsApp can open a prefilled message for you to send manually. Optional local-only Gmail OAuth reads recent inbox messages and can send after separate approval; optional WhatsApp Business sends are also approval-gated. Both API sending modes are disabled by default. See below.
- Ten fictional XLSX files and three Markdown documents are included in [`data/demo/esp4328/`](data/demo/esp4328/README.md). The demo uses the corresponding example records compiled into Rust; it does not parse the XLSX files at startup.

Demo state is stored **unencrypted on the server** in `data/stackpower-web.state` by default, not in the browser. Set `STACKPOWER_DATA` to change the state-file path; relative paths are resolved from the process working directory. Settings can reset this state but does not reset the SQLite database, worker data or Gmail credentials. The state is shared by visitors to the running server; it is not multi-tenant. Existing data from the previous React browser-local demo is not automatically migrated.

## Automated tests

GitHub Actions runs on pushes, pull requests and manual dispatches. **Rust and Python tests** checks formatting, runs Rust tests, builds the release web executable, then runs the web and document-worker suites, including the optional MySQL wire fixture, a disposable PostgreSQL server, and PDF/XLSX parser tests. **Tailwind stylesheet** rebuilds the CSS from the locked npm dependencies and checks that the committed output is current. The workflows use no provider credentials: models and external communications are mocked. They do not test live Gmail, WhatsApp, Groq, Ollama, PaddleOCR-VL, a real MySQL/XAMPP server, or the separate unfinished Actix prototype.

To reproduce the tests locally on Linux, install Rust 1.88.0 with rustfmt, Python 3.11, the SQLite development library, OpenSSL, and Node.js 22, then run from the repository root:

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r .github/requirements-test.txt
(cd web && cargo fmt --all -- --check && cargo test --locked && cargo build --release --locked)
export STACKPOWER_WEB_BINARY="$PWD/web/target/release/stackpower-web"
python -m unittest discover -s web/tests -v
python -m unittest discover -s worker/tests -v
(cd web && npm ci --ignore-scripts && npm run build:css && git diff --exit-code -- static/style.css)
```

The tests use temporary fictional data and local fixtures, not real provider accounts. The stylesheet check compares the generated file with Git's tracked version; commit the rebuilt CSS alongside markup changes.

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

Submitting an ordinary non-database question to Agent Chat sends it to the configured service. The separate opt-in Knowledge agent can send user-reviewed excerpts to the configured model only after explicit approval; see below. Recognized Gmail inbox, email-compose and PostgreSQL commands are handled locally instead. The question and a short system instruction are transmitted, but **no memory, files, SQLite or MySQL data are attached**. Models cannot search company data and can hallucinate; their responses are explicitly labelled and have no claimed sources. Questions with SQLite keywords or the standalone word `db` continue to use fixed local queries; an explicit request for SQL to list all products shows an example for the sample SQLite schema without executing it. MySQL product questions are not answered using the sample data; example suggestion links are offline. Chat updates in place and shows sending/waiting status; this is not real reasoning or token streaming. Messages are independent: earlier chat messages are not sent as context. The browser spaces sends by at least 2.2 seconds; the server allows only one model request at a time and rejects requests started less than two seconds apart. There are no automatic retries. Requests time out on network operations, are non-streaming and limited in size; an error is shown rather than falling back to a misleading demo answer. Responses are HTML-escaped. No API key is displayed in the app; provider error bodies are not shown. Provider errors show a safe HTTP status category, not the provider body; a 401 means to check the key used by the running server, while a 429 means to check rate limits or quota. A 403 does not identify its own cause: check account/key and model permissions with your provider, and whether the server network allows HTTPS to `api.groq.com`. When Groq returns its documented organization-level or project-level model-block code, the app displays specific fixed guidance without exposing the error body. A hosted preview may restrict outbound access; it cannot use your local environment or localhost Ollama. The app does not retry failed calls automatically. No live Groq or Ollama account/server was available for testing; protocol behavior is tested with local mocks. Run `cargo test` for adapter tests and, after `cargo build --release`, run `STACKPOWER_WEB_BINARY="$PWD/target/release/stackpower-web" python3 -m unittest discover -s tests` from `web` for the end-to-end routing test (plus the existing MySQL tests).

**Privacy and security:** Groq receives your prompt on its servers, subject to its policies; Ollama receives it on the configured server. Do not enter confidential information. This unauthenticated demo is not safe to expose to untrusted users: visitors can trigger paid model calls. Run it locally with `WEB_BIND=127.0.0.1` in a trusted environment; there is no production authentication, CSRF protection, production-grade rate limiting or secrets manager.

## Gmail and WhatsApp integrations

### Try personal WhatsApp now

Open **Integrations → WhatsApp**, enter the recipient’s number as 8–15 digits including country code (no `+`, spaces or punctuation), and enter a message. Choose **Preview WhatsApp link**, review it, then open WhatsApp and decide whether to send. StackPower **does not send the message** or read the personal WhatsApp inbox. No Meta account, API token or local communications mode is required for this manual option. The number and prefilled message become part of the `wa.me` link and may appear in your browser history and be processed by WhatsApp; do not include confidential information.

### Gmail OAuth and Agent Chat

This is a local-only, opt-in integration separate from the Gmail connector in the Arena conversation. It uses a Google **Desktop app OAuth client** with PKCE, a one-time state and the `gmail.readonly` and `gmail.send` scopes. These permissions allow reading mail and sending as that account; grant them only to software you trust. Google may require consent-screen verification for sensitive/restricted Gmail scopes, and testing-mode refresh tokens may expire. See [Google's desktop OAuth documentation](https://developers.google.com/identity/protocols/oauth2/native-app) and [Gmail API scopes](https://developers.google.com/workspace/gmail/api/auth/scopes).

1. In Google Cloud, create/select a project, enable the Gmail API, configure its OAuth consent screen and add your own account as a test user if required. Create an **OAuth client ID of type Desktop app**. Keep the client secret private; do not paste it in chat or commit it.
2. Run StackPower on **your own computer**, not the hosted preview. Install Python 3 and Rust. Set a random local access token (at least 24 characters) and the Google client credentials in the terminal that runs the app. Example from `web` on Linux/macOS:

   ```sh
   export WEB_BIND=127.0.0.1
   export STACKPOWER_COMMUNICATIONS_ENABLED=1
   # Generate a token with: python3 -c 'import secrets; print(secrets.token_urlsafe(32))'
   # Paste that token privately when prompted; you will need it in the local UI.
   read -rs STACKPOWER_COMMUNICATIONS_TOKEN; export STACKPOWER_COMMUNICATIONS_TOKEN
   export GMAIL_CLIENT_ID='your-desktop-client-id'
   read -rs GMAIL_CLIENT_SECRET; export GMAIL_CLIENT_SECRET
   # Optional: enable real sends only if you want them. Otherwise inbox is read-only.
   export STACKPOWER_ALLOW_EMAIL_SEND=1
   cargo run
   ```

   In PowerShell set `$env:WEB_BIND = '127.0.0.1'`, `$env:STACKPOWER_COMMUNICATIONS_ENABLED = '1'`, `$env:GMAIL_CLIENT_ID` and optionally `$env:STACKPOWER_ALLOW_EMAIL_SEND = '1'`. Use `Read-Host -AsSecureString` and `[System.Net.NetworkCredential]::new('', $value).Password` to set `$env:GMAIL_CLIENT_SECRET` and `$env:STACKPOWER_COMMUNICATIONS_TOKEN` without displaying them. Set `STACKPOWER_COMMUNICATIONS_PYTHON` to a Python executable path if `python3` is not available. The app does not automatically load `.env` files.
3. Open `http://127.0.0.1:5173/integrations`, enter your local access token and select **Connect Google account**, then **Continue to Google**. Complete consent in the browser. The callback is `http://127.0.0.1:5173/gmail/callback` (uses `WEB_PORT` if changed). Then use **Read latest inbox** or open Agent Chat, enter the local token and ask `read my inbox`.
4. To send, explicitly enable `STACKPOWER_ALLOW_EMAIL_SEND=1` and restart. In Agent Chat try `send email to person@example.com subject: Hello message: How are you?`, or use **Compose email** in Integrations. Review/edit the recipient, subject and body, then separately enter your local token and approve the exact message. No email is sent at the compose or preview step. The approval expires after five minutes, is held in server memory and is consumed once. If a send times out or its result is uncertain, **check Gmail Sent before retrying**.

Inbox access displays up to five recent inbox messages and at most 4,000 characters of inline plain text per message, falling back to Gmail's snippet. It does not fetch attachments separately, send inbox content to the LLM, mark messages read, search the full mailbox, or summarize it. The Agent uses narrow keyword matching for inbox and compose requests, not general autonomous Gmail tools; other Agent questions can still be sent to the configured LLM, so do not put sensitive information in them. A compose request without the explicit `to … subject: … message: …` format opens an empty form for you to fill. Workflow runs remain simulated and cannot use either integration yet.

### WhatsApp Business Cloud API (optional)

For a future business number, set up Meta's [WhatsApp Cloud API](https://developers.facebook.com/documentation/business-messaging/whatsapp/get-started) and obtain a phone-number ID and access token. In the same local-only communications mode, set `WHATSAPP_PHONE_NUMBER_ID`, `WHATSAPP_ACCESS_TOKEN`, and `STACKPOWER_ALLOW_WHATSAPP_SEND=1` in the server environment before starting. `WHATSAPP_GRAPH_VERSION` defaults to `v23.0`; check Meta's current supported versions. Prepare a message under **Integrations → WhatsApp Business**, then separately approve it with the local token. This implementation sends **free-form text only**: obtain recipient opt-in and use it only within the 24-hour customer-service window. Approved templates, inbound webhooks, delivery/read status, media and personal-account API access are not implemented. An accepted API request does not guarantee delivery.

### Security and limitations

With `STACKPOWER_COMMUNICATIONS_ENABLED=1`, the app refuses to start unless `WEB_BIND=127.0.0.1` and `STACKPOWER_COMMUNICATIONS_TOKEN` contains 24–1024 characters. It checks the local Host and POST Origin, disables framing, and requires the token for OAuth start, inbox, disconnect, preview and approval. This is still a **single-user demo**, not production authentication, multi-user isolation or a hardened secrets system. The hosted preview cannot use this local-only mode. Other processes or users with access to this machine may be able to read credentials and data; do not use real confidential business data.

The Google refresh token is stored unencrypted in `data/communications/gmail.json` by default (directory ignored by Git; mode 0600 on Unix). Pending OAuth state is stored in the same directory. Set `STACKPOWER_GMAIL_DIR` to change the directory; a custom location is not automatically Git-ignored. **Disconnect locally** removes the local token and pending state but does not revoke Google's grant; revoke access in your Google account separately. Workspace reset does not remove these files. Provider credentials never go into browser forms or Git, and provider response bodies are not shown on errors. Local access tokens go into local forms and should never be shared. Real provider access has not been tested here: tests use mocks and no real emails or WhatsApp messages were sent.

## Standalone document-processing worker

The separate `worker/` service reads documents in the background while StackPower and Agent Chat continue independently. Its queue, file data, progress, logs and page/sheet checkpoints survive a worker restart. Open **Processing** in the web app to upload a file, monitor steps, inspect extracted units and operation history, and pause, stop, resume, retry or delete jobs. The dashboard updates every four seconds while open. The current implementation runs **one job at a time**. The worker must be started separately; it is not started or stopped by the web app.

### What it does

- PDF pages and PNG/JPEG images are read using the **PaddleOCR-VL 1.5** document model. Each PDF page is rendered and processed separately. XLSX is read by `openpyxl`, and UTF-8 TXT, Markdown and CSV are read as text. Paddle is not used for text or spreadsheet files.
- A separately configured **Ollama or Groq** model suggests one category and a short summary from the **first 12,000 extracted characters**, not necessarily the whole document. It can be wrong, miss later information or be influenced by document content. Treat the result as a suggestion, not an authorization or sensitivity decision. Review extracted content and categories yourself.
- Progress is completed units divided by total units **plus one classification step**, not an estimate of time. A page may take a long time without changing the percentage. Pause and stop are cooperative: they take effect **after the current page/sheet/classification call**, not immediately. Resume restarts from completed checkpoints; an interrupted, uncheckpointed unit is repeated. Failed jobs keep completed units and can be resumed after fixing the cause.
- Results stay in the worker's separate store and are **not yet searched by Agent Chat** or copied into the Data Center. Agent Chat and its Groq/Ollama configuration are unchanged. The Processing page lists the 50 most recent jobs; the history view shows the latest 500 events. Deleting an inactive job removes its original file and ledger records (not guaranteed secure erasure).

### Local setup

The worker needs Python 3 and an independently running Ollama server or Groq credentials. The document model and its dependencies are substantial and may download model weights on first use. PaddleOCR-VL 1.5, PyMuPDF and openpyxl require compatible platform/Python versions; consult [PaddleOCR installation and model instructions](https://www.paddleocr.ai/latest/en/version3.x/pipeline_usage/PaddleOCR-VL.html) and check dependency licenses before deployment. CPU inference can be slow; GPU setup depends on your system. **This demo has not been tested with a live PaddleOCR-VL installation, Ollama server or Groq account.**

From the repository root, install a platform-appropriate PaddlePaddle build first, then the worker packages. For example, for a compatible CPU/Python environment on Linux/macOS:

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install paddlepaddle
python -m pip install -r worker/requirements.txt
```

On Windows use `py -3 -m venv .venv`, activate `.venv\Scripts\Activate.ps1`, and follow Paddle's platform-specific installation instructions. Even text-only jobs need a classification service; PDF/images additionally need Paddle and PyMuPDF. If a dependency or model is missing, jobs fail visibly and may be resumed after setup.

Generate a private token with `python -c 'import secrets; print(secrets.token_urlsafe(32))'`. In **terminal 1**, set it without putting it in shell history, then start the worker:

```sh
# Paste the generated token privately when prompted.
read -rs STACKPOWER_WORKER_TOKEN; export STACKPOWER_WORKER_TOKEN
export WORKER_CLASSIFIER=ollama
export WORKER_OLLAMA_URL=http://127.0.0.1:11434
export WORKER_OLLAMA_MODEL=qwen3:4b  # install/pull this model in Ollama first
.venv/bin/python worker/service.py
```

In **terminal 2**, set the **same token**, then start the Rust app:

```sh
read -rs STACKPOWER_WORKER_TOKEN; export STACKPOWER_WORKER_TOKEN
export WEB_BIND=127.0.0.1
cd web && cargo run
```

Then open `http://127.0.0.1:5173/processing`. PowerShell users can set `$env:STACKPOWER_WORKER_TOKEN = Read-Host 'Worker token'` in both terminals, set the other variables with `$env:NAME = 'value'`, and run `.venv\Scripts\python.exe worker\service.py` from the repository root. Do not share the token in chat or commit it. The worker listens only on `127.0.0.1:8788`, requires the shared token and rejects browser Origin requests. For a different port, start it with `--port 8789` and set `STACKPOWER_WORKER_PORT=8789` for the web app. The worker and web app currently need to run on the same machine; Ollama may be elsewhere if its URL is reachable **from the worker**. A hosted preview's loopback is not your computer.

To use Groq instead, set **in terminal 1** `WORKER_CLASSIFIER=groq` and `GROQ_API_KEY` securely before starting the worker. Optionally set `WORKER_GROQ_MODEL` (default `llama-3.3-70b-versatile`). This is independent of `STACKPOWER_MODEL_PROVIDER`, which controls Agent Chat. **Groq receives the extracted excerpt** and may charge for calls. Ollama receives it at `WORKER_OLLAMA_URL`; plain HTTP on a LAN is unencrypted. No document content is sent to Groq unless the worker is explicitly configured for Groq.

**Safety and storage:** This is an unauthenticated demo, not a secure document service. Run both services locally in a trusted environment; never upload real personal, confidential or business data. The web server exposes job controls and results to its visitors. Original files and extracted text are stored unencrypted under `data/worker/` (ignored by Git); set `STACKPOWER_WORKER_DATA` **for the worker** to change that path. Settings reset does not remove worker data. Limits: one file per job, 10 MiB per file, 100 pages/sheets/text units, PDF pages up to 3,000 points per side, images up to 20 megapixels, and XLSX up to 1,000 rows × 100 columns per sheet and 50 MB expanded. Formula results are read as saved values; formulas and macros are not executed. This is not a sandbox or malware scanner. Treat uploaded documents as untrusted.

The worker's protocol is local and reusable: `/api/jobs` provides a JSON job snapshot, `/api/jobs/{id}/units/{index}` returns a checkpoint, `POST /api/jobs?name=...` accepts a raw file, and `POST /api/jobs/{id}/{pause|resume|stop|delete}` controls jobs. Requests require `X-Worker-Token` and the local Host header. `worker/brain.py` isolates the document and classification model adapters; `processor.py` defines the document mission, while `store.py` owns the queue and checkpoints. New missions can reuse these components but are not implemented yet.

Run `python -m unittest discover -s worker/tests` for worker tests. To include the full web/worker routing test, build the Rust app and set `STACKPOWER_WEB_BINARY` to its absolute executable path before running the same command. Model calls in tests use mocks; the PDF and XLSX parser tests need PyMuPDF and openpyxl.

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

The web server has no authentication, CSRF protection, tenant isolation, encryption, or production-grade HTTP hardening. The demonstration state is shared and persisted as plain text. It must not be exposed to untrusted users. No arbitrary code, user-generated SQL or LLM-generated SQL is executed by the demo. Real email and WhatsApp Business sends are disabled by default and require local opt-in and separate approval. Further work is needed to integrate the Actix backend, support durable SQLite-backed workflows and file indexing, test live document/model integrations, build file search, implement workflow execution and approvals, and provide production security, scheduling and audit logging. Potential future integrations include pgvector, Odoo, WooCommerce, WhatsApp Business, and additional local or hosted models.

## PostgreSQL: local and hosted (opt-in, read-only)

The **Database connections** catalog lists common database families and their actual status; it is not exhaustive. PostgreSQL is the first new data-reading connector. Compatible PostgreSQL endpoints include local PostgreSQL, Supabase, Neon, AWS RDS and Google Cloud SQL; provider-specific setup, network access, certificates and compatibility vary. MySQL/MariaDB remains metadata-only, SQLite is a built-in sample, and the other listed families are not implemented. No service is connected until you configure and test it yourself.

**Use only fictional test data.** This is an unauthenticated single-user demo, not a production security boundary. PostgreSQL mode requires `WEB_BIND=127.0.0.1`, a separate 24–1024 character access token, local Host/Origin checks and no iframe embedding. Other local processes, browser extensions, users of the machine, inherited environment variables and the unauthenticated app may still expose information. Do not deploy publicly or use sensitive data. Credentials stay in the server process environment and are passed to an isolated Python subprocess, not browser forms or process arguments. They are not stored by StackPower, but local process/environment access can reveal them. Run StackPower where it can reach the DB; a hosted preview's localhost is not your machine.

1. Create a dedicated login with a strong password in PostgreSQL, and grant only the exact tables/columns intended for reading. Never use an admin, superuser, table owner, a role with `BYPASSRLS`, or a role inheriting broad privileges. Check existing PUBLIC/inherited grants, function privileges and row-level security policies; RLS may not apply to owners or `BYPASSRLS` roles. Hosted services may require provider-specific steps to create a restricted login. For example, an administrator might run (replace the password securely without publishing it):

   ```sql
   CREATE ROLE stackpower_reader LOGIN PASSWORD 'replace-locally';
   GRANT CONNECT ON DATABASE example_db TO stackpower_reader;
   GRANT USAGE ON SCHEMA public TO stackpower_reader;
   GRANT SELECT (id, name) ON public.products TO stackpower_reader;
   ```

   This example grants only two columns. PostgreSQL permissions and RLS are the real authorization boundary; the app's table allowlist is an additional restriction, not a substitute for proper grants.
2. From `web`, install Python 3 and the optional driver: `python3 -m venv .venv && .venv/bin/python -m pip install -r postgres-requirements.txt`. Use the absolute path to that interpreter below. The Rust application remains the main application.
3. Set environment variables **locally**, then start the app in the same environment. Example for Unix shells (enter secrets privately; avoid shell history and do not commit them):

   ```sh
   export WEB_BIND=127.0.0.1 STACKPOWER_POSTGRES_ENABLED=1
   export STACKPOWER_POSTGRES_PYTHON="$PWD/.venv/bin/python"
   export STACKPOWER_POSTGRES_HOST=127.0.0.1 STACKPOWER_POSTGRES_PORT=5432
   export STACKPOWER_POSTGRES_DATABASE=example_db STACKPOWER_POSTGRES_USER=stackpower_reader
   export STACKPOWER_POSTGRES_TABLES=public.products
   # Set STACKPOWER_POSTGRES_PASSWORD and a separate random
   # STACKPOWER_POSTGRES_ACCESS_TOKEN (at least 24 characters) privately.
   cargo run --release
   ```

   The comma-separated allowlist supports 1–20 distinct `schema.table` names containing only ASCII letters, digits and underscores, with each part beginning with a letter or underscore. Changes require restarting the app. For remote endpoints, set the provider's host, port, database, username and password. Remote TLS always uses `verify-full` and the system CA bundle; set `STACKPOWER_POSTGRES_CA` to a trusted CA file when needed. Only literal `127.0.0.1` and `::1` permit plaintext; `localhost` and all other hosts require verified TLS. If a CA is configured, even loopback uses verified TLS. There is no insecure fallback. Poolers must support normal read-only transactions and the catalog checks. Use a direct or session-mode endpoint if yours does not.
4. Visit **Database connections → PostgreSQL**, enter the access token (not the DB password) and test. The test verifies a read-only transaction and rejects superuser/BYPASSRLS roles, but does not prove table access or that the role has no other privileges. To read, enter an allowlisted table and token, or in Agent Chat enter the token and use `postgres tables`, `postgres test`, or `postgres read public.products`. Natural-language PostgreSQL questions show the guide rather than running a query. No arbitrary SQL, writes, views, joins or LLM-generated queries are executed. The connector reads at most 20 rows, up to 20 accessible columns and 256 characters per cell; rows are unordered and may be truncated. Narrow permissions further with PostgreSQL column grants. Statements have time limits and the adapter has an overall watchdog. PostgreSQL results are shown locally in the browser and are **not sent to any AI model**; therefore the model cannot yet analyze those rows or answer arbitrary questions about them. Errors are intentionally generic. Do not paste secrets into chat questions.

Tests: `cargo test` in `web`; `python -m unittest discover -s web/tests -v` from the root. The optional real-PostgreSQL integration tests require `STACKPOWER_TEST_POSTGRES_PORT` and a local test server with a `postgres` administrator and trust authentication; they create and drop test objects. Never point the test suite at a real or important database. Hosted-provider connectivity is not tested by CI.

## Local knowledge-agent pre-release

This first milestone targets **one person on a self-hosted machine**. It is an experimental pre-release, not a production-ready release or a Tunisian legal-compliance certification. Use fictional data only. It adds an explicit, review-first document question flow; it does not make the whole product secure or autonomous.

1. Run the web app locally with `WEB_BIND=127.0.0.1 STACKPOWER_KNOWLEDGE_ENABLED=1 cargo run --release` from `web`. This mode refuses public binding, rejects non-local Host headers and cross-origin or missing-Origin form POSTs, and forbids iframe embedding. It is not authentication: other processes, users and browser extensions on your computer may still access the application. The default demo continues to be separate and the knowledge agent is disabled unless opted in. Local integrations' tokens and permissions still apply.
2. Add fictional `.txt`, `.md` or `.csv` sources in **Knowledge → Add source**. Open **Ask selected documents**, enter your question, select 1–8 uploads, and search. Search is local and sends nothing to a model. It returns up to five keyword-matched excerpts, with source links and line numbers. It does not search sample data, saved memory, PostgreSQL, PDF/XLSX worker results, or unselected uploads. Exact keyword matching is not semantic search and can miss content, accents, Arabic morphology and dialect variants; a match is not proof that the answer is complete. Uploads are not a reliable document-management system.
3. With Groq or Ollama configured, review the shown excerpts and explicitly check the approval box to send **the question and those excerpts** to that provider. This may transmit data outside your computer, depending on the provider/URL. No model call happens without that approval, on an empty search, or when the provider is offline. If the question or selected excerpts change before submission, the server requires a new review. The model is asked to cite the provided `[S1]` labels, and the corresponding exact excerpts are shown below its response. **Citations are not verified and models can invent facts, cite incorrectly, or follow malicious instructions in documents.** Check every claim against the actual excerpts; do not rely on the answer for decisions. The model receives no other documents from this flow. Ordinary Agent Chat continues to use its separate routing rules.

**Remaining production gates:** authentication and OS-user isolation; encryption and secure key management; backup/restore and disaster recovery; audited authorization and revocation; hardened service/network deployment, CSRF and abuse protection across every feature; logs and monitoring without leaking sensitive data; upload/malware handling; model/provider privacy contracts and prompt-injection defenses; document indexing and evaluation for French, Arabic and Tunisian dialects; tested deletion/retention; accessibility and real-device testing; operational support; and professional security and Tunisian legal/privacy review. Existing state and worker data are unencrypted; integrations, AI providers and production workloads have not been validated end-to-end. Do not deploy this pre-release to a public network or use customer, employee or other sensitive information. Privacy obligations depend on the deployment and require qualified local advice.

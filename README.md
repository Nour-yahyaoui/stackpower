# StackPower

**Your company memory, data center, and workflow forge.** StackPower is an early demo of a workspace for exploring company knowledge, asking questions with sources, and sketching safe workflows for the fictional Tunisian company ESP4328.

> **Demo only, not production-ready.** Do not use real personal, confidential, or business information. The original full product specification is preserved in [SPECIFICATION.md](SPECIFICATION.md); this implementation covers only part of that scope.

## Run the Rust-rendered demo

Install a current stable [Rust toolchain](https://www.rust-lang.org/tools/install), then:

```sh
cd web
cargo run
```

Open `http://localhost:5173`. Set `WEB_PORT` to change the port. The server binds to `0.0.0.0` so remote preview environments can access it; run it only in a trusted environment. No Node.js, npm, React, JavaScript build process, or external Rust packages are required for this demo.

```sh
cargo test
cargo build --release
```

The pages and HTML forms are rendered in `web/src/views.rs`; `web/src/model.rs` holds demo state and deterministic answers; `web/src/server.rs` is the small standard-library HTTP server; `web/src/demo.rs` contains compiled-in example records; and `web/static/style.css` contains styling. The server embeds its CSS in the executable.

```text
Browser ── HTTP / HTML forms ──> Rust web demo
                                 ├─ Rust-rendered HTML + CSS
                                 ├─ compiled-in fictional example data
                                 └─ local demo state file

Separate unfinished prototype: Actix Web ──> SQLite
```

## Demo capabilities

- Dashboard, Memory Center, Data Center, Agent Chat, Workflow Forge, workflows, integrations, activity log, and settings.
- Create, edit, delete and search memory entries. Browse example source columns and sample rows. Add UTF-8 `.txt`, `.md` and `.csv` files (maximum 100 KB) or paste their content. Uploaded text can be browsed and removed. XLSX and PDF uploads, spreadsheet parsing, and PDF text extraction are **not** implemented in this Rust frontend.
- The agent returns deterministic, source-labelled example answers for payroll, inventory, COD, customer order payments, supplier invoices, contracts, refund policy and company profile. It uses the built-in sample records, does not search arbitrary user uploads or changed memory, and does not use an LLM. Tool calls shown are simulated.
- Workflow drafts are rule-based. Review the suggested steps, remove steps, choose a trigger, save, duplicate, archive, and record simulated dry runs. No workflow tools actually execute. Scheduling and webhooks are not implemented; email drafts require a retained human approval step.
- Gmail connection is simulated. Email composition displays a preview only: no Google account is accessed, no Gmail draft is created, and no email is sent.
- Ten fictional XLSX files and three Markdown documents are included in [`data/demo/esp4328/`](data/demo/esp4328/README.md). The demo uses the corresponding example records compiled into Rust; it does not parse the XLSX files at startup.

Demo state is stored **unencrypted on the server** in `data/stackpower-web.state` by default, not in the browser. Set `STACKPOWER_DATA` to change the state-file path; relative paths are resolved from the process working directory. Settings can reset this state. The state is shared by visitors to the running server; it is not multi-tenant. Existing data from the previous React browser-local demo is not automatically migrated.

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

The web server has no authentication, CSRF protection, tenant isolation, encryption, or production-grade HTTP hardening. The demonstration state is shared and persisted as plain text. It must not be exposed to untrusted users. No arbitrary code, LLM-generated SQL, or real email is executed by the demo. Further work is needed to integrate the Actix backend, support durable SQLite-backed workflows and file indexing, add PDF/OCR, test and connect Groq/Gmail OAuth, implement execution and approvals, and provide production security, scheduling and audit logging. Potential future integrations include PostgreSQL/pgvector, Odoo, WooCommerce, WhatsApp Business, and local Qwen/Ollama.

# stackpower

Build a complete, runnable, visually polished DEMO web application called “StackPower”.

Product name: StackPower
Repository/project name: stackpower-demo
Tagline: “Your company memory, data center, and workflow forge.”
Positioning: StackPower helps a company turn scattered Excel files, PDFs, notes, people, decisions, and business data into a private AI assistant that can answer questions, prepare reports, and create safe workflows.

IMPORTANT SCOPE
- This is a DEMONSTRATION / MVP, not production-ready.
- Do not implement real multi-tenant isolation, billing, enterprise SSO, advanced security, or full production email sending.
- Use mock/demo data and clearly label anything that is simulated.
- Focus on making the core idea understandable, useful, and impressive in a browser demo.
- The UI must look modern, clean, professional, dark-mode-first, responsive, and fast.
- Use French + English UI labels where useful; make the interface feel like a real SaaS product.
- The demo company is “ESP4328”, a fictional Tunisian manufacturing/import-export company.
- Do not use Docker unless absolutely necessary.
- Make the project easy to run locally with clear commands.

TECH STACK
- Backend: Rust with Actix Web.
- Frontend: React + Vite + TypeScript.
- Styling: Tailwind CSS.
- Icons: use Lucide icons in React. If an “actix-icons” crate/npm package genuinely exists and is suitable, use it for backend/Actix-related icons; otherwise use Lucide consistently. Do not invent packages.
- Database: SQLite for the demo.
- AI provider: Groq API using 4 API keys provided through environment variables.
- Email: Google Gmail OAuth integration, but in DEMO MODE by default: implement connection and email drafting; do not send real emails unless explicitly enabled.
- File handling: support .xlsx, .csv, .pdf, .txt, and .md uploads.
- Excel generation: generate 10 realistic sample Excel files for ESP4328 on first startup.
- Use RustXLSX or another real, maintained Rust Excel-generation library. Do not invent libraries.

CORE PRODUCT IDEA
StackPower has five main concepts:

1. Memory Center
Stores company knowledge: company profile, people, decisions, important dates, notes, preferences, and relationships.

2. Data Center
Stores metadata and extracted knowledge about company files: Excel, CSV, PDF, scanned-like documents, policies, and reports. It does not need to copy every raw file permanently into the database.

3. Agent
An AI assistant that searches memory and data sources, answers questions with sources, calls safe tools, and proposes workflows.

4. Workflow Forge
Lets the user describe a workflow in natural language. The AI proposes a structured workflow; the user can review, edit, save, dry-run, and run it.

5. Integrations
Gmail connection for drafting emails from workflow results. In demo mode, emails are drafted and simulated, not sent.

The key differentiator:
The agent does not merely execute fixed templates. It can propose a new workflow from a natural-language request, and the user can review/edit/save it as a reusable workflow.

BACKEND REQUIREMENTS — RUST + ACTIX WEB
Create a modular Rust backend using Actix Web.

Use this folder structure:

stackpower-demo/
├── backend/
│   ├── src/
│   │   ├── main.rs
│   │   ├── config.rs
│   │   ├── routes/
│   │   ├── services/
│   │   ├── models/
│   │   ├── db/
│   │   ├── groq/
│   │   ├── workflows/
│   │   ├── files/
│   │   ├── gmail/
│   │   └── utils/
│   ├── Cargo.toml
│   └── .env.example
├── frontend/
│   ├── src/
│   │   ├── main.tsx
│   │   ├── App.tsx
│   │   ├── api/
│   │   ├── components/
│   │   ├── pages/
│   │   ├── hooks/
│   │   ├── types/
│   │   └── styles/
│   ├── package.json
│   ├── vite.config.ts
│   └── .env.example
├── data/
│   ├── demo/
│   │   └── esp4328/
│   ├── uploads/
│   └── stackpower.db
├── README.md
└── .gitignore

Use serde for JSON serialization/deserialization.
Use proper Rust error handling; never panic on user input.
Use SQLite through a maintained Rust crate such as rusqlite or sqlx. Choose one and use it consistently.
Do not create one giant main.rs.
Separate routes, services, database access, Groq client, workflow engine, and file-processing utilities.

BACKEND API GROUPS

1. Health and metadata
- GET /api/health
- GET /api/meta

GET /api/meta returns:
- app name: StackPower
- version
- demo_mode
- connected providers
- available Groq models
- feature flags
- Gmail connection status
- number of memory items
- number of data sources
- number of workflows

2. Memory Center
- GET /api/memory
- POST /api/memory
- PATCH /api/memory/:id
- DELETE /api/memory/:id
- GET /api/memory/search?q=

Memory item fields:
- id
- type: company | person | decision | note | event | preference | relationship
- title
- content
- company_id
- people: string[]
- tags: string[]
- importance: low | medium | high
- valid_from
- valid_until
- source
- created_at
- updated_at

Seed the Memory Center with a fictional Tunisian company:

Company:
- Name: ESP4328
- Sector: manufacturing / import-export
- Owner: Sara Ben Salah
- Location: Tunis, Tunisia
- Currency: Tunisian Dinar (TND)
- Languages: Arabic, French, English

People:
- Sara Ben Salah: owner
- Ahmed: operations manager
- Mariem: accountant
- Youssef: warehouse manager
- Nour: customer-support agent

Important dates:
- Monthly payroll deadline: 15th of each month
- Supplier meeting: 2026-12-10
- Major delivery deadline: 2026-12-20

Important notes:
- Salary files are confidential.
- COD orders must be confirmed before shipping.
- Monthly reports must be written in French.
- Do not send emails without approval.

Preferences:
- Always answer in French unless the user writes in Arabic.
- Never invent policies, prices, names, dates, or IDs.
- Always show sources when answering from documents.
- Ask for approval before sending emails or changing records.

Relationships:
- Sara manages ESP4328.
- Mariem manages payroll and accounting.
- Ahmed manages operations and deliveries.
- Youssef manages inventory.
- Nour handles customer support.

3. Data Center
- POST /api/data/upload
- GET /api/data/sources
- GET /api/data/sources/:id
- DELETE /api/data/sources/:id
- POST /api/data/sources/:id/reindex
- GET /api/data/search?q=

When a file is uploaded:
- Save the original file locally under /data/uploads/esp4328/
- Extract text:
  - .xlsx/.csv: parse rows, detect columns, infer types, create a schema summary
  - .pdf/.txt/.md: extract text and split into chunks
- Create a Data Source record.

Data Source fields:
- id
- company_id
- original_filename
- stored_path
- file_type
- category: payroll | invoice | contract | inventory | customer | policy | delivery | report | other
- summary
- detected_language
- contains_pii: boolean
- sensitivity: public | internal | confidential
- schema: column names, inferred types, sample values
- row_count or page_count
- query_hints
- status: uploaded | processing | indexed | failed
- created_at
- updated_at

Do not store all raw file contents permanently in the database.
Store:
- File metadata
- Extracted text chunks
- A simple keyword/full-text index
- Optional lightweight embeddings only if practical

For this demo, keyword search plus simple relevance ranking is enough.
Do not require a separate vector database server.

4. Sample company data
On first startup, automatically generate 10 realistic Excel files for ESP4328.

Create these files under /data/demo/esp4328/:

1. employees.xlsx
2. employees_salary_history.xlsx
3. monthly_payroll_november_2026.xlsx
4. customers.xlsx
5. sales_orders_2026.xlsx
6. inventory_products.xlsx
7. supplier_invoices.xlsx
8. delivery_tracking_cod.xlsx
9. supplier_contracts.xlsx
10. company_policies.xlsx

Requirements:
- Use realistic Tunisian-style names.
- Use Tunisian Dinar amounts.
- Use dates in 2026.
- Include clear column headers.
- Include 20–100 rows where appropriate.
- Make the data internally consistent:
  - Employees exist in employee and payroll files.
  - Products exist in inventory and sales orders.
  - Customers exist in customers and sales orders.
  - Suppliers exist in supplier invoices and contracts.
  - COD deliveries reference real sales orders.

Also create:
- /data/demo/esp4328/company_profile.md
- /data/demo/esp4328/refund_policy.md
- /data/demo/esp4328/delivery_zones.md

Automatically index all sample files into the Data Center on first startup.

Create a README.md beside the sample files explaining:
- What each file contains
- Its columns
- How to query it
- Which workflows can use it

5. Workflow Forge
- GET /api/workflows
- POST /api/workflows
- GET /api/workflows/:id
- PATCH /api/workflows/:id
- DELETE /api/workflows/:id
- POST /api/workflows/:id/run
- POST /api/workflows/preview
- POST /api/workflows/from-prompt

A workflow must be a JSON graph, not generated executable code.

Workflow fields:
- id
- company_id
- name
- description
- trigger: manual | schedule | webhook
- inputs: [{name, type, required, description}]
- steps: []
- created_by
- version
- status: draft | active | archived
- last_run_at
- created_at
- updated_at

Each step:
- id
- name
- tool
- args
- depends_on: string[]
- approval_required: boolean
- output_key
- on_error: stop | retry | ask_user

Allowed tools in the demo:
- memory.search
- data.search_sources
- data.read_excel
- data.read_document
- data.calculate
- report.create_markdown
- report.create_csv
- email.draft
- email.send_demo
- human.approve
- workflow.create
- workflow.edit

Security rules:
- The LLM may propose workflows and fill parameters.
- The backend must validate every tool name and argument against a whitelist.
- The backend must never execute arbitrary LLM-generated code.
- The backend must never allow raw SQL generated by the LLM.
- Any email-sending action must require explicit approval.
- In demo mode, “email.send_demo” must only simulate sending and log the action.

Seed these workflows:
1. “Monthly salary summary”
2. “Unpaid invoice follow-up”
3. “COD delivery follow-up”
4. “Inventory low-stock report”
5. “Customer refund policy answer”

6. Agent chat
- POST /api/agent/chat
- GET /api/agent/conversations
- GET /api/agent/conversations/:id
- POST /api/agent/conversations/:id/messages

The agent must:
- Search Memory Center.
- Search Data Center.
- Decide whether it needs a workflow.
- Call allowed tools.
- Return a structured response.

Agent response fields:
- answer
- sources[]
- tool_calls[]
- confidence
- suggested_workflow (optional)
- requires_approval (boolean)

Example questions the demo must handle:
- “What was the total salary expense in November 2026?”
- “Which customers have unpaid invoices?”
- “What is our refund policy for damaged products?”
- “Which COD deliveries are still pending?”
- “Create a workflow that sends a monthly salary report to Sara.”
- “Find all supplier contracts expiring soon.”
- “Summarize the company profile.”
- “Which products are low in stock?”
- “Prepare a daily COD report.”

The response must clearly show:
- Which memory records were used
- Which data sources were used
- Which tools were called
- What calculation was performed
- What file, table, page, or document the answer came from

7. Groq integration
Create a Groq client module in Rust.

Environment variables:
- GROQ_API_KEY_1
- GROQ_API_KEY_2
- GROQ_API_KEY_3
- GROQ_API_KEY_4
- GROQ_MODEL_1
- GROQ_MODEL_2
- GROQ_MODEL_3
- GROQ_MODEL_4

Requirements:
- Rotate keys using round-robin.
- If one key fails with a rate-limit or authentication error, retry with the next key.
- Log which key index was used, but never log the actual API key.
- Use Groq’s OpenAI-compatible endpoint:
  https://api.groq.com/openai/v1/chat/completions
- Use JSON mode or structured output where useful.
- If no Groq key is configured, run in “offline demo mode” using deterministic mock responses.
- Do not expose API keys to the frontend.
- Do not hardcode API keys anywhere in the code.

8. Gmail connection
Implement a demo Gmail integration:
- GET /api/gmail/status
- GET /api/gmail/auth-url
- GET /api/gmail/callback
- POST /api/gmail/disconnect
- POST /api/gmail/draft
- POST /api/gmail/send

In demo mode:
- Gmail connection may be simulated if OAuth credentials are absent.
- The UI must clearly show: “Demo mode: emails are drafted, not sent.”
- If real Gmail credentials are configured, implement OAuth 2.0 and allow sending only after explicit user approval.
- Never store Gmail passwords.
- Store only refresh/access tokens securely in local configuration or database.

FRONTEND REQUIREMENTS — REACT
Create a modern React + Vite + TypeScript frontend.

Pages:
1. Dashboard
2. Memory Center
3. Data Center
4. Agent Chat
5. Workflow Forge
6. Workflows
7. Gmail / Integrations
8. Activity / Audit Log
9. Settings

Design direction:
- Dark, premium SaaS interface.
- Sidebar navigation.
- Clean cards, rounded corners, subtle gradients.
- Use Lucide icons consistently.
- Arabic/French-friendly typography.
- Mobile responsive.
- No generic Bootstrap look.
- Use skeleton loaders while fetching.
- Use toasts for success/error messages.
- Use empty states with helpful explanations.
- Use a consistent color system:
  - Primary: electric indigo or violet
  - Background: near-black slate
  - Cards: dark gray with subtle borders
  - Success: emerald
  - Warning: amber
  - Danger: rose

Dashboard:
- Company selector: ESP4328
- Cards:
  - Memory items
  - Data sources
  - Workflows
  - Recent runs
  - Pending approvals
- Recent activity timeline
- Quick actions:
  - Ask the agent
  - Upload a document
  - Create workflow
  - Connect Gmail

Memory Center:
- Create/edit/delete memory items
- Filter by type, tag, importance
- Search memory
- Show relationships between people, company, decisions, and documents
- Show important dates as a timeline

Data Center:
- Upload files by drag-and-drop
- Show upload progress
- Show file cards with:
  - File name
  - Category
  - Sensitivity
  - Status
  - Detected language
  - Rows/pages
  - Summary
  - Schema preview
- Search across sources
- Open a source detail page:
  - Schema
  - Sample rows
  - Extracted text preview
  - Query hints
  - Reindex button
  - Related memory items

Agent Chat:
- Chat interface with streaming-like typing effect
- Show tool calls as collapsible steps:
  - “Searching memory…”
  - “Found salary history…”
  - “Reading Excel…”
  - “Calculating total…”
  - “Drafting report…”
- Show sources as clickable chips
- Show suggested workflow as a card:
  - “Create this workflow?”
  - Preview steps
  - Save / Edit / Run

Workflow Forge:
- Natural-language input:
  “Every month, calculate total salaries by department, create a French report, and ask Sara for approval before emailing it.”
- AI generates a workflow draft
- User can edit:
  - Workflow name
  - Trigger
  - Inputs
  - Steps
  - Tool arguments
  - Approval requirement
- Visual step list or simple flow diagram
- Dry-run preview:
  - “This workflow will read X”
  - “This workflow will calculate Y”
  - “This workflow will email Z after approval”
- Run workflow
- Show live execution timeline
- Show result, generated report, and approval state

Workflows:
- List of workflows
- Status badges
- Last run
- Run history
- Run button
- Edit button
- Duplicate button
- Archive button

Gmail:
- Connect Gmail button
- Connection status
- Draft email preview
- Approval required before send
- Demo-mode warning

Activity / Audit Log:
- Every memory change
- Every file upload
- Every indexing job
- Every agent tool call
- Every workflow run
- Every approval
- Every simulated email

README.md REQUIREMENTS
Create a complete README.md with:

1. Project title: StackPower
2. One-paragraph explanation
3. Core concept:
   - Memory Center
   - Data Center
   - Workflow Forge
   - Agent
   - Gmail integration
4. Architecture diagram in ASCII or Mermaid
5. Feature list
6. Demo limitations
7. Tech stack
8. Folder structure
9. Setup instructions:
   - Install Rust
   - Install Node.js
   - Install dependencies
   - Create .env
   - Run backend
   - Run frontend
   - Open the app
10. Groq API key setup
11. Gmail OAuth setup
12. API documentation table
13. Database schema
14. Workflow JSON example
15. Security notes:
   - API keys stay server-side
   - No arbitrary code execution
   - No raw SQL from the LLM
   - Approval required for emails
   - Demo mode explanation
16. Roadmap:
   - PostgreSQL + pgvector
   - Multi-tenant isolation
   - OCR
   - Odoo integration
   - WooCommerce integration
   - WhatsApp Business integration
   - Real email sending
   - Workflow scheduling
   - Role-based permissions
   - Audit logs
   - Local Qwen3/Ollama support

ENVIRONMENT FILE
Create `.env.example`:

GROQ_API_KEY_1=your_first_key
GROQ_API_KEY_2=your_second_key
GROQ_API_KEY_3=your_third_key
GROQ_API_KEY_4=your_fourth_key
GROQ_MODEL_1=llama-3.3-70b-versatile
GROQ_MODEL_2=llama-3.1-8b-instant
GROQ_MODEL_3=mixtral-8x7b-32768
GROQ_MODEL_4=gemma2-9b-it
GMAIL_CLIENT_ID=
GMAIL_CLIENT_SECRET=
GMAIL_REDIRECT_URI=http://localhost:5173/api/gmail/callback
APP_PORT=8080
FRONTEND_PORT=5173
DATABASE_URL=sqlite://./data/stackpower.db
UPLOAD_DIR=./data/uploads
DEMO_MODE=true
ALLOW_REAL_EMAIL_SENDING=false

Do not hardcode API keys anywhere in the code.

CODE QUALITY
- Write clean, modular Rust code.
- Separate routes, services, database layer, Groq client, workflow engine, and file-processing utilities.
- Use serde for JSON serialization.
- Use proper error handling; never panic on user input.
- Use TypeScript types for all frontend API responses.
- Create reusable React components.
- Do not create a giant single-file backend or frontend.
- Add comments only where necessary.
- Make the project runnable with clear commands.
- Ensure the frontend and backend run successfully together.
- Handle missing Groq keys gracefully with offline demo mode.
- Handle missing Gmail credentials gracefully with demo mode.

FINAL DELIVERABLE
Create:
- Complete Rust Actix Web backend
- Complete React frontend
- SQLite database and migrations/seed logic
- 10 generated Excel files
- Demo Markdown policy/company files
- Groq integration with 4-key rotation
- Gmail demo integration
- Workflow Forge with AI-generated workflow drafts
- Agent chat with memory + data-center retrieval
- README.md
- .env.example
- A beautiful, modern, responsive UI

The final result should feel like a credible early version of a private company-memory and workflow platform—not a basic chatbot.

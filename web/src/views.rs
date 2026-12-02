use crate::{
    communications::{self, Mail, Pending},
    database::Database,
    demo::DATASETS,
    model::{self, Memory, State, Workflow, DOCS},
    model_api::ModelClient,
    mysql::Metadata,
    worker::Job,
};
use std::fmt::Write;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn url(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn icon(name: &str) -> String {
    let name = match name {
        "dashboard" => "house",
        "memory" => "book-open",
        "data" => "database",
        "agent" => "sparkles",
        "workflow" => "workflow",
        "integration" => "plug",
        "activity" => "activity",
        "settings" => "settings",
        "file" => "file-text",
        "arrow" => "arrow-right",
        "shield" => "shield-check",
        other => other,
    };
    // Icons are compile-time assets from the actix-icons crate, never handwritten SVG.
    actix_icons::get(name).map(|i| format!("<span aria-hidden='true' class='inline-flex shrink-0 items-center justify-center [&_svg]:h-[18px] [&_svg]:w-[18px]'>{i}</span>")).unwrap_or_default()
}
fn nav_link(path: &str, name: &str, ico: &str, current: &str) -> String {
    let active = if current == path {
        "bg-cyan-300/10 text-cyan-200 border-cyan-300/20 light:bg-cyan-50 light:text-cyan-800 light:border-cyan-300"
    } else {
        "border-transparent text-slate-400 hover:bg-white/5 hover:text-slate-100 light:text-slate-600 light:hover:bg-slate-100 light:hover:text-slate-900"
    };
    let selected = if current == path {
        "aria-current='page'"
    } else {
        ""
    };
    format!("<a href='{path}' {selected} title='{name}' aria-label='{name}' class='flex min-h-11 items-center gap-3 rounded-lg border px-3 text-sm font-medium transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 {active}'>{}<span class='sidebar-label truncate'>{name}</span></a>", icon(ico))
}
fn page_guide(current: &str) -> String {
    let (title, text, link, label) = match current {
        "/agent" => ("How chat works", "Ask a general question with your configured model, or ask about the built-in sample SQLite database. Your files, saved memory and earlier messages are not sent to the model.", "/settings#provider-help", "Model setup & errors"),
        "/data" => ("What is Knowledge?", "Browse sample sources or add a small text, Markdown or CSV file. Select uploaded text sources in the local Knowledge agent to search them with citations.", "/processing", "Process a PDF or spreadsheet"),
        "/memory" => ("What is Memory?", "Save notes, people and other facts you want to keep in this workspace. The current agent does not search these entries yet.", "/memory/new", "Add a memory"),
        "/workflows" => ("What are workflows?", "Review, duplicate or archive saved plans. A dry run is a simulated preview: it does not perform tasks or send messages.", "/forge", "Create a workflow"),
        "/forge" => ("How to create a draft", "Describe the process and review the suggested steps before saving. Suggestions are rule-based, and saved runs are simulated.", "/workflows", "View saved workflows"),
        "/processing" => ("What is document processing?", "A separate worker reads and classifies files in the background. Results stay in the worker and are not searchable by chat yet.", "/data", "View Knowledge"),
        "/database" => ("What data is this?", "These are fictional records in a local sample SQLite database. Agent Chat can answer a few fixed read-only questions about them, not arbitrary SQL.", "/agent", "Ask about the sample data"),
        "/databases" => ("Find a connector", "Local and cloud services often share the same database engine. Only the options marked available can connect; others are planned.", "/postgres", "Set up PostgreSQL"),
        "/postgres" => ("Read-only PostgreSQL", "Connect with a dedicated limited account and explicitly approved tables. The model does not receive database rows.", "/databases", "All database options"),
        "/mysql" => ("What can MySQL do?", "The optional connection tests access and shows allowlisted table metadata. It does not read rows or connect your database to the agent.", "/integrations", "View integrations"),
        "/integrations" => ("Connect your tools", "Personal WhatsApp opens a link for you to send. Gmail and WhatsApp Business require local setup; API sends require separate approval.", "/settings#provider-help", "Model setup"),
        "/activity" => ("What is History?", "See recent workspace events. This is not a complete audit log or a live history of model and integration calls.", "/", "Back to overview"),
        "/settings" => ("Workspace settings", "Check which model is configured and review local storage and integration status. A configured model has not necessarily been verified as reachable.", "/settings#provider-help", "Troubleshoot model access"),
        _ => return String::new(),
    };
    format!("<section aria-label='Page guide' class='mb-6 rounded-xl border border-cyan-200/15 bg-cyan-200/[0.04] px-4 py-3 light:border-cyan-200 light:bg-cyan-50'><div class='flex flex-wrap items-start justify-between gap-x-5 gap-y-2'><div class='min-w-0 flex-1'><strong class='text-xs font-semibold text-cyan-100 light:text-cyan-900'>{}</strong><p class='mt-1 text-sm text-slate-300 light:text-slate-700'>{}</p></div><a class='text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='{}'>{}</a></div></section>", esc(title), esc(text), link, esc(label))
}
pub fn layout(title: &str, subtitle: &str, current: &str, body: &str) -> String {
    let main_links = [
        ("/agent", "Agent", "agent"),
        ("/workflows", "Workflows", "workflow"),
        ("/data", "Knowledge", "memory"),
        ("/integrations", "Integrations", "integration"),
    ];
    let extra_links = [
        ("/", "Overview", "dashboard"),
        ("/forge", "Workflow forge", "workflow"),
        ("/processing", "Document processing", "file"),
        ("/memory", "Memory", "memory"),
        ("/database", "Database", "data"),
        ("/databases", "Database connections", "data"),
        ("/mysql", "MySQL", "data"),
        ("/activity", "History", "activity"),
    ];
    let primary = main_links
        .iter()
        .map(|(p, n, i)| nav_link(p, n, i, current))
        .collect::<String>();
    let extra = extra_links
        .iter()
        .map(|(p, n, i)| nav_link(p, n, i, current))
        .collect::<String>();
    let settings = nav_link("/settings", "Settings", "settings", current);

    let nav = format!("<nav aria-label='Main navigation' class='space-y-1'>{primary}<details {} class='group'><summary title='More tools' aria-label='More tools' class='flex min-h-11 cursor-pointer list-none items-center gap-3 rounded-lg border border-transparent px-3 text-sm font-medium text-slate-400 hover:bg-white/5 hover:text-slate-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-slate-600 light:hover:bg-slate-100 light:hover:text-slate-900'>{}<span class='sidebar-label flex-1'>More</span></summary><div class='space-y-1 pt-1'>{extra}</div></details>{settings}</nav>","",icon("ellipsis"));
    let mobile_nav = format!("<nav aria-label='Mobile navigation' class='space-y-1'>{primary}<p class='px-3 pb-1 pt-4 text-xs text-slate-400 light:text-slate-600'>More</p>{extra}{settings}</nav>").replace("sidebar-label", "mobile-label");
    let heading = if current == "/" {
        String::new()
    } else {
        format!("<div class='mb-7'><h1 class='text-2xl font-semibold tracking-tight text-slate-100 sm:text-3xl light:text-slate-900'>{}</h1><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>{}</p></div>",esc(title),esc(subtitle))
    };
    let boot = r#"<script type='text/javascript'>try{const t=localStorage.getItem('stackpower-theme');document.documentElement.dataset.theme=t==='light'||t==='dark'?t:(matchMedia('(prefers-color-scheme: light)').matches?'light':'dark');const c=localStorage.getItem('stackpower-sidebar')==='collapsed';document.documentElement.dataset.sidebar=c?'collapsed':'open';const w=Number(localStorage.getItem('stackpower-sidebar-width'));if(w>=200&&w<=340)document.documentElement.style.setProperty('--sidebar-width',w+'px')}catch(e){document.documentElement.dataset.theme='dark'}</script>"#;
    let controls = r#"<script type='text/javascript'>(function(){const root=document.documentElement,toggle=document.getElementById('sidebar-toggle'),theme=document.getElementById('theme-toggle'),resize=document.getElementById('sidebar-resize');function save(k,v){try{localStorage.setItem(k,v)}catch(e){}}function sync(){const closed=root.dataset.sidebar==='collapsed',light=root.dataset.theme==='light';toggle.setAttribute('aria-expanded',String(!closed));toggle.setAttribute('aria-label',closed?'Expand sidebar':'Collapse sidebar');theme.setAttribute('aria-label',light?'Switch to dark mode':'Switch to light mode');theme.setAttribute('title',light?'Switch to dark mode':'Switch to light mode');theme.setAttribute('aria-pressed',String(light));document.getElementById('theme-label').textContent=light?'Dark mode':'Light mode';resize.setAttribute('aria-valuenow',String(parseInt(getComputedStyle(root).getPropertyValue('--sidebar-width'))||248));resize.tabIndex=closed?-1:0}toggle.addEventListener('click',function(){root.dataset.sidebar=root.dataset.sidebar==='collapsed'?'open':'collapsed';save('stackpower-sidebar',root.dataset.sidebar);if(root.dataset.sidebar==='collapsed'){const d=document.querySelector('#sidebar nav details');if(d)d.open=false}sync()});theme.addEventListener('click',function(){root.dataset.theme=root.dataset.theme==='light'?'dark':'light';save('stackpower-theme',root.dataset.theme);sync()});function width(x){const w=Math.max(200,Math.min(340,x));root.style.setProperty('--sidebar-width',w+'px');save('stackpower-sidebar-width',w);sync()}resize.addEventListener('pointerdown',function(e){if(e.button!==0)return;resize.setPointerCapture(e.pointerId);e.preventDefault()});resize.addEventListener('pointermove',function(e){if(resize.hasPointerCapture(e.pointerId))width(e.clientX)});resize.addEventListener('keydown',function(e){const n=parseInt(getComputedStyle(root).getPropertyValue('--sidebar-width'))||248;if(e.key==='ArrowRight'||e.key==='ArrowLeft'){e.preventDefault();width(n+(e.key==='ArrowRight'?10:-10))}else if(e.key==='Home'||e.key==='End'){e.preventDefault();width(e.key==='Home'?200:340)}});sync()})();</script>"#;
    let guide = page_guide(current);
    let chat_script = include_str!("../static/chat.js");
    let brand = icon("sparkles");
    let panel = icon("panel-left");
    let menu = icon("menu");
    let sun = icon("sun-moon");
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="theme-color" content="#070a10"><title>{} · StackPower</title>{boot}<link rel="stylesheet" href="/style.css"></head><body class="min-h-screen bg-[#070A10] font-sans text-sm text-slate-200 antialiased light:bg-slate-50 light:text-slate-800"><a href="#main-content" class="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-lg focus:bg-cyan-200 focus:px-4 focus:py-2 focus:text-slate-950">Skip to content</a><div class="min-h-screen"><aside id="sidebar" class="app-sidebar hidden flex-col border-r border-white/10 bg-[#090d14] md:fixed md:inset-y-0 md:flex light:border-slate-200 light:bg-white"><div class="flex h-16 shrink-0 items-center gap-3 border-b border-white/10 px-4 light:border-slate-200"><div class="grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-300/10 text-cyan-200 light:border-cyan-200 light:bg-cyan-50 light:text-cyan-800">{brand}</div><div class="sidebar-label min-w-0"><strong class="block text-sm tracking-tight text-white light:text-slate-900">StackPower</strong><span class="text-xs text-slate-400 light:text-slate-600">Personal workspace</span></div></div><div class="min-h-0 flex-1 overflow-y-auto px-3 py-4">{nav}</div><div class="sidebar-label border-t border-white/10 px-4 py-4 text-xs text-slate-400 light:border-slate-200 light:text-slate-600">Local workspace<br><span class="mt-1 block">No account required</span></div><div id="sidebar-resize" role="separator" aria-label="Resize sidebar" aria-orientation="vertical" aria-valuemin="200" aria-valuemax="340" aria-valuenow="248" tabindex="0" class="sidebar-resize focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300"></div></aside><div class="app-main min-w-0"><header class="sticky top-0 z-30 flex h-16 items-center justify-between gap-3 border-b border-white/10 bg-[#090d14]/95 px-4 backdrop-blur-xl sm:px-7 light:border-slate-200 light:bg-white/95"><div class="flex min-w-0 items-center gap-3"><button type="button" id="sidebar-toggle" aria-label="Collapse sidebar" aria-controls="sidebar" aria-expanded="true" title="Toggle sidebar" class="hidden h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-white/10 text-slate-300 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 md:inline-flex light:border-slate-200 light:text-slate-700 light:hover:bg-slate-100">{panel}</button><details class="relative md:hidden"><summary class="grid h-10 w-10 cursor-pointer list-none place-items-center rounded-lg border border-white/10 text-slate-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-800" aria-label="Open navigation">{menu}</summary><div class="absolute left-0 top-12 max-h-[75vh] w-64 overflow-y-auto rounded-xl border border-white/10 bg-[#101720] p-3 shadow-2xl light:border-slate-200 light:bg-white">{mobile_nav}</div></details><span class="truncate text-sm font-medium text-slate-200 light:text-slate-800">{}</span></div><div class="flex items-center gap-2"><button type="button" id="theme-toggle" aria-label="Switch to light mode" aria-pressed="false" class="inline-flex h-10 items-center gap-2 rounded-lg border border-white/10 px-3 text-xs font-medium text-slate-300 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-100">{sun}<span id="theme-label" class="hidden sm:inline">Light mode</span></button><a href="/settings" aria-label="Workspace settings" class="grid h-9 w-9 place-items-center rounded-full border border-white/10 bg-white/5 text-xs font-semibold text-slate-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:bg-slate-100 light:text-slate-800">SB</a></div></header><main id="main-content" class="mx-auto max-w-[1700px] px-4 pb-8 pt-7 sm:px-7 lg:px-9 [&_h2]:font-semibold [&_h2]:text-slate-100 [&_h3]:font-semibold [&_h3]:text-slate-100 [&_p]:leading-relaxed [&_label]:text-xs [&_label]:font-semibold [&_label]:tracking-wide [&_label]:text-slate-400 [&_pre]:whitespace-pre-wrap [&_pre]:break-words [&_summary]:cursor-pointer [&_summary:focus-visible]:outline [&_summary:focus-visible]:outline-2 [&_summary:focus-visible]:outline-cyan-300 light:[&_h2]:text-slate-900 light:[&_h3]:text-slate-900 light:[&_label]:text-slate-600">{heading}{guide}{body}<footer class="mt-12 flex flex-wrap justify-between gap-2 border-t border-white/10 pt-5 text-xs text-slate-400 light:border-slate-200 light:text-slate-600"><span>StackPower · Local workspace</span><span>v0.3.0-alpha.1</span></footer></main></div></div>{controls}<script type="text/javascript">{chat_script}</script></body></html>"##,
        esc(title),
        esc(title)
    )
}
fn badge(value: &str, tone: &str) -> String {
    let color = match tone {
        "green" => "border-emerald-400/20 bg-emerald-400/10 text-emerald-300 light:border-emerald-300 light:bg-emerald-50 light:text-emerald-800",
        "amber" => "border-amber-400/20 bg-amber-400/10 text-amber-300 light:border-amber-300 light:bg-amber-50 light:text-amber-800",
        "purple" => "border-cyan-300/20 bg-cyan-300/10 text-cyan-200 light:border-cyan-300 light:bg-cyan-50 light:text-cyan-800",
        _ => "border-white/10 bg-white/5 text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700",
    };
    format!("<span class='inline-flex items-center rounded-full border px-2.5 py-1 text-[10px] font-semibold {color}'>{}</span>", esc(value))
}
// On narrow screens the same telemetry is available in an accessible disclosure.
fn observability(label: &str, content: &str) -> String {
    format!("<details class='rounded-xl border border-white/10 bg-white/[0.025] p-4 xl:hidden light:border-slate-200 light:bg-white'><summary class='text-sm font-semibold text-slate-200 light:text-slate-800'>View {label} observability</summary><div class='mt-4 space-y-4'>{content}</div></details><aside aria-label='{label} observability' class='hidden space-y-4 xl:block'>{content}</aside>")
}
fn source_row(name: &str, category: &str, rows: usize, sensitivity: &str) -> String {
    format!("<tr><td><a class='flex min-w-[200px] items-center gap-3 text-slate-200 hover:text-cyan-200 [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:text-slate-800 light:hover:text-cyan-800 light:[&_small]:text-slate-600' href='/data/source?name={}'><span class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200 light:border-slate-200 light:bg-slate-100 light:text-cyan-800'>{}</span><div><strong>{}</strong><small>{rows} rows / sections · {sensitivity}</small></div></a></td><td>{}</td><td><span class='text-xs text-emerald-300 light:text-emerald-800'><span></span> Available</span></td><td class='text-slate-400 light:text-slate-600'>Demo data</td><td></td></tr>",url(name),icon("file"),esc(name),badge(category,"gray"))
}
fn source_table(state: &State, filter: &str, limit: usize) -> String {
    let q = filter.to_lowercase();
    let mut rows = String::new();
    let mut count = 0;
    for d in DATASETS {
        if !format!("{} {}", d.name, model::category(d.name))
            .to_lowercase()
            .contains(&q)
        {
            continue;
        }
        rows += &source_row(
            d.name,
            model::category(d.name),
            d.rows.len(),
            if d.name.contains("salary") || d.name.contains("payroll") {
                "Confidential"
            } else {
                "Internal"
            },
        );
        count += 1;
        if count >= limit {
            return rows;
        }
    }
    for (name, cat, _) in DOCS {
        if !format!("{name} {cat}").to_lowercase().contains(&q) {
            continue;
        }
        rows += &source_row(name, cat, 1, "Internal");
        count += 1;
        if count >= limit {
            return rows;
        }
    }
    for u in &state.uploads {
        if !format!("{} {}", u.name, u.content)
            .to_lowercase()
            .contains(&q)
        {
            continue;
        }
        rows += &source_row(&u.name, "Other", u.content.lines().count(), "Local");
        count += 1;
        if count >= limit {
            break;
        }
    }
    rows
}
fn table(state: &State, q: &str, limit: usize) -> String {
    format!("<div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300 light:[&_th]:border-slate-200 light:[&_th]:text-slate-600 light:[&_td]:border-slate-200 light:[&_td]:text-slate-700'><table><thead><tr><th>NAME</th><th>CATEGORY</th><th>STATUS</th><th>UPDATED</th><th></th></tr></thead><tbody>{}</tbody></table></div>",source_table(state,q,limit))
}
fn timeline(state: &State, limit: usize) -> String {
    if state.events.is_empty() {
        return "<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400 light:border-slate-200 light:text-slate-600'>No activity yet. Actions in this workspace will appear here.</div>".into();
    }
    let mut out = String::from("<div class='space-y-0'>");
    for e in state.events.iter().take(limit) {
        let _=write!(out,"<div class='flex gap-3 border-b border-white/5 py-4 first:pt-0 last:border-0 [&_strong]:text-xs [&_strong]:text-slate-200 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:text-[10px] [&_small]:text-slate-400 light:border-slate-200 light:[&_strong]:text-slate-800 light:[&_p]:text-slate-600 light:[&_small]:text-slate-600'><div class='grid h-8 w-8 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200 light:border-slate-200 light:bg-slate-100 light:text-cyan-800'>{}</div><div><strong>{}</strong><p>{}</p><small>Demo activity</small></div></div>",icon("activity"),esc(&e.title),esc(&e.detail));
    }
    out += "</div>";
    out
}
pub fn dashboard(state: &State, client: &ModelClient) -> String {
    let agent = icon("agent");
    let provider_status = if client.is_offline() {
        "No AI model configured · offline sample answers. See Settings for Groq or Ollama setup."
    } else if matches!(client, ModelClient::Groq { .. }) {
        "Groq configured · each question is sent separately; chat history and workspace data are not attached."
    } else {
        "Ollama configured · each question is sent separately; chat history and workspace data are not attached."
    };
    let recent = if state.workflows.is_empty() {
        "<p class='text-sm text-slate-400 light:text-slate-600'>No saved workflows yet. Create one when you need it.</p>".to_string()
    } else {
        state.workflows.iter().take(3).map(|w|format!("<a href='/workflows/run?id={}' class='flex items-center gap-3 rounded-xl border border-white/10 bg-white/[0.03] px-4 py-3 text-sm text-slate-200 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:bg-slate-50 light:text-slate-800 light:hover:bg-slate-100'>{}<span class='min-w-0 flex-1 truncate'>{}</span><span class='text-xs text-slate-400 light:text-slate-600'>Preview</span></a>",w.id,icon("workflow"),esc(&w.name))).collect::<String>()
    };
    let token = if communications::enabled() || crate::postgres::enabled() {
        "<label for='home-token' class='sr-only'>Local integration access token</label><input id='home-token' type='password' name='access_token' autocomplete='off' placeholder='Local integration access token' class='mb-2 w-full rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-sm text-slate-100 light:border-slate-200 light:bg-slate-100 light:text-slate-900'>"
    } else {
        ""
    };
    let body = format!(
        r#"<div class='mx-auto max-w-3xl pt-6 sm:pt-12'><div class='mb-8 text-center'><span class='mx-auto inline-grid h-14 w-14 place-items-center rounded-2xl border border-cyan-200/20 bg-cyan-200/10 text-cyan-200 light:border-cyan-200 light:bg-cyan-50 light:text-cyan-800'>{agent}</span><h1 class='mt-5 text-3xl font-semibold tracking-tight text-slate-100 light:text-slate-900'>What can I help you with?</h1><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Ask a question or start a new task.</p></div><div id='chat-thread' data-empty='true' aria-live='polite'></div><form data-chat class='chat-composer rounded-2xl border border-white/10 bg-[#101720] p-3 focus-within:border-cyan-200/40 light:border-slate-200 light:bg-white' action='/agent' method='post'><label for='home-prompt' class='sr-only'>Ask the agent a question</label><textarea id='home-prompt' name='q' aria-describedby='chat-key-hint' required maxlength='4000' rows='3' placeholder='Ask StackPower anything...' class='w-full resize-y rounded-lg bg-transparent px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-200 light:text-slate-900 light:placeholder:text-slate-500'></textarea>{token}<div class='flex flex-wrap items-center justify-between gap-3 border-t border-white/10 px-2 pt-3 light:border-slate-200'><span class='text-xs text-slate-400 light:text-slate-600'>{provider_status}<span id='chat-key-hint' class='mt-1 block'>Use the button to send your message.</span></span><button class='inline-flex items-center gap-2 rounded-lg bg-cyan-200 px-4 py-2.5 text-xs font-semibold text-slate-950 hover:bg-cyan-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-200'>Ask agent</button></div></form><details class='mt-4 rounded-xl border border-white/10 px-4 py-3 text-sm text-slate-300 light:border-slate-200 light:text-slate-700'><summary class='font-medium text-slate-100 light:text-slate-900'>What can I do here?</summary><p class='mt-3'>Ask general questions in Agent. Use the Knowledge agent to ask about selected uploaded text sources, Workflows to preview plans, and Integrations to set up Gmail or WhatsApp. Files and memory are not yet searchable in chat; workflows are simulated.</p></details><div class='mt-4 flex flex-wrap gap-2'><a href='/knowledge' class='rounded-lg border border-white/10 px-3 py-2 text-xs text-slate-300 hover:bg-white/5 light:border-slate-200 light:text-slate-700'>Ask selected documents</a><a href='/agent?q={}' class='rounded-lg border border-white/10 px-3 py-2 text-xs text-slate-300 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-100'>Analyze unpaid orders</a><a href='/forge' class='rounded-lg border border-white/10 px-3 py-2 text-xs text-slate-300 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-100'>Create a workflow</a><a href='/processing' class='rounded-lg border border-white/10 px-3 py-2 text-xs text-slate-300 hover:bg-white/5 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-100'>Process a document</a></div><section class='mt-12'><div class='mb-4 flex items-center justify-between gap-3'><div><h2 class='text-sm font-semibold text-slate-100 light:text-slate-900'>Your workflows</h2><p class='mt-1 text-xs text-slate-400 light:text-slate-600'>Saved workflows can be reviewed as simulated previews.</p></div><a href='/workflows' class='text-xs font-medium text-cyan-200 hover:underline light:text-cyan-800'>View all</a></div><div class='space-y-2'>{recent}</div></section></div>"#,
        url("database unpaid orders")
    );
    layout("StackPower", "", "/", &body)
}
pub fn memory_list(state: &State, q: &str) -> String {
    let list=state.memory.iter().filter(|m|format!("{} {} {} {}",m.title,m.content,m.kind,m.tags).to_lowercase().contains(&q.to_lowercase())).map(|m|format!("<article class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h3]:mt-3 [&_h3]:text-base [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><div class='flex justify-between gap-2'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{}</span>{}</div><div class='mt-5 text-[10px] font-semibold uppercase tracking-widest text-slate-400 light:text-slate-600'>{}</div><h3>{}</h3><p>{}</p><div class='mt-5 flex flex-wrap items-center justify-between gap-3'><div>{}</div><a class='text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800' href='/memory/edit?id={}'>Edit </a></div></article>",icon("memory"),badge(&format!("{} priority",m.importance),"gray"),esc(&m.kind),esc(&m.title),esc(&m.content),m.tags.split(',').filter(|t|!t.trim().is_empty()).map(|t|badge(t.trim(),"gray")).collect::<String>(),m.id)).collect::<String>();
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3' method='get'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300 light:[&_input]:border-slate-200 light:[&_input]:bg-white light:[&_input]:text-slate-900'><input name='q' aria-label='Search company memory...' placeholder='Search company memory...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/memory/new'> Add memory</a></form><div class='grid gap-4 sm:grid-cols-2 xl:grid-cols-3'>{}</div>",esc(q),if list.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400 light:border-slate-200 light:text-slate-600'>No matching memory items.</div>"}else{&list});
    layout(
        "Memory Center",
        "The knowledge that makes your company unique.",
        "/memory",
        &body,
    )
}
pub fn memory_form(m: Option<&Memory>) -> String {
    let new = Memory {
        id: 0,
        kind: "note".into(),
        title: String::new(),
        content: String::new(),
        tags: String::new(),
        importance: "medium".into(),
    };
    let m = m.unwrap_or(&new);
    let types = [
        "company",
        "person",
        "decision",
        "note",
        "event",
        "preference",
        "relationship",
    ]
    .iter()
    .map(|t| {
        format!(
            "<option {}>{t}</option>",
            if m.kind == *t { "selected" } else { "" }
        )
    })
    .collect::<String>();
    let priorities = ["low", "medium", "high"]
        .iter()
        .map(|t| {
            format!(
                "<option {}>{t}</option>",
                if m.importance == *t { "selected" } else { "" }
            )
        })
        .collect::<String>();
    let delete = if m.id > 0 {
        format!("<form action='/memory/delete' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20 light:border-rose-300 light:bg-rose-50 light:text-rose-800 light:hover:bg-rose-100'>Delete memory</button></form>",m.id)
    } else {
        String::new()
    };
    let body=format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><form action='/memory/save' method='post'><input type='hidden' name='id' value='{}'><label>TITLE</label><input aria-label='TITLE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='title' required maxlength='160' value='{}'><label>TYPE</label><select aria-label='TYPE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='kind'>{types}</select><label>CONTENT</label><textarea aria-label='CONTENT' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='content' required maxlength='4000'>{}</textarea><label>TAGS (COMMA SEPARATED)</label><input aria-label='TAGS (COMMA SEPARATED)' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='tags' value='{}'><label>IMPORTANCE</label><select aria-label='IMPORTANCE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='importance'>{priorities}</select><div class='mt-5 flex flex-wrap items-center gap-3'><a href='/memory' class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Save memory</button></div></form>{delete}</div>",m.id,esc(&m.title),esc(&m.content),esc(&m.tags));
    layout(
        if m.id == 0 {
            "Add memory"
        } else {
            "Edit memory"
        },
        "Store the details that matter to your company.",
        "/memory",
        &body,
    )
}
pub fn knowledge_form(state: &State, client: &ModelClient) -> String {
    if !crate::knowledge::enabled() {
        return layout("Knowledge agent", "Local-only document questions", "/data", "<section class='rounded-xl border border-white/10 p-5 light:border-slate-200'><h2>Disabled by default</h2><p class='mt-3 text-sm text-slate-300 light:text-slate-700'>Run StackPower on your own machine with STACKPOWER_KNOWLEDGE_ENABLED=1 and WEB_BIND=127.0.0.1. This is a pre-release for fictional data, not a production security boundary. See README for setup.</p></section>");
    }
    let items = state.uploads.iter().map(|u| format!("<label class='flex items-center gap-3 rounded-lg border border-white/10 p-3 text-sm text-slate-200 light:border-slate-200 light:text-slate-800'><input type='checkbox' name='source' value='{}'><span>{}</span></label>", u.id, esc(&u.name))).collect::<String>();
    let sources = if items.is_empty() {
        "<p class='text-sm text-slate-400 light:text-slate-600'>No uploaded documents yet. Add fictional text, Markdown or CSV in Knowledge.</p>"
    } else {
        &items
    };
    let model = esc(client.label());
    let body = format!(
        r#"<div class='mx-auto max-w-3xl space-y-5'><section class='rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><strong>Pre-release · local, single-user testing only.</strong> Your chosen uploads are searched locally. Before using an AI model, you will review the exact excerpts and explicitly approve sending them to the configured provider ({model}). Data is unencrypted; do not use sensitive information.</section><form action='/knowledge/search' method='post' class='space-y-4 rounded-2xl border border-white/10 p-5 light:border-slate-200'><label for='knowledge-question' class='block'>Question or keywords</label><textarea id='knowledge-question' name='q' required maxlength='1000' rows='3' class='w-full rounded-lg border border-white/10 bg-[#080d14] p-3 text-sm text-slate-100 light:border-slate-200 light:bg-slate-50 light:text-slate-900' placeholder='For example: What is the refund deadline?'></textarea><fieldset><legend class='mb-2 text-sm font-semibold'>Select up to 8 uploaded sources for this question</legend><div class='space-y-2'>{sources}</div></fieldset><button class='rounded-lg bg-cyan-200 px-4 py-3 text-xs font-semibold text-slate-950'>Find excerpts locally</button><a href='/data/add' class='ml-3 inline-block text-xs font-semibold text-cyan-200 light:text-cyan-800'>Add a source</a></form><p class='text-sm text-slate-400 light:text-slate-600'>Only explicitly selected uploads are searched. Sample data, memory, PostgreSQL and worker results are not searched. Keyword matching may miss relevant passages, including French or Arabic variants.</p></div>"#
    );
    layout(
        "Knowledge agent",
        "Ask about selected documents with reviewable sources.",
        "/data",
        &body,
    )
}
pub fn knowledge_result(
    question: &str,
    ids: &[u64],
    excerpts: &[crate::knowledge::Excerpt],
    client: &ModelClient,
    answer: Option<&str>,
) -> String {
    let evidence = excerpts.iter().enumerate().map(|(i,e)|format!("<article class='rounded-xl border border-white/10 p-4 light:border-slate-200'><h3>[S{}] <a class='text-cyan-200 underline light:text-cyan-800' href='/data/source?name={}'>{}</a> · line {}</h3><pre class='mt-3 text-sm text-slate-300 light:text-slate-700'>{}</pre></article>",i+1,url(&e.name),esc(&e.name),e.line,esc(&e.text))).collect::<String>();
    let result = if let Some(answer) = answer {
        format!("<section class='rounded-xl border border-cyan-200/15 p-4'><h2>AI answer · {}</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Model output is unverified and may follow malicious source instructions or invent facts/citations. Verify every claim against the excerpts.</p><pre class='mt-4 text-sm text-slate-200 light:text-slate-800'>{}</pre></section>",esc(client.label()),esc(answer))
    } else if excerpts.is_empty() {
        "<p class='rounded-xl border border-white/10 p-4 text-sm light:border-slate-200'>No matching excerpts. No model request was made. Try different keywords or sources.</p>".into()
    } else if client.is_offline() {
        "<p class='rounded-xl border border-white/10 p-4 text-sm light:border-slate-200'>Local excerpts found. No model is configured, so no AI answer was generated.</p>".into()
    } else {
        let inputs = ids
            .iter()
            .map(|id| format!("<input type='hidden' name='source' value='{id}'>"))
            .collect::<String>();
        format!("<form action='/knowledge/answer' method='post' class='rounded-xl border border-cyan-200/20 p-4'><h2>Optional AI answer</h2><p class='mt-2 text-sm text-slate-300 light:text-slate-700'>This sends your question and the excerpts below to {}. Depending on your configuration this may leave your machine. Review them first. A model can be inaccurate or obey malicious document instructions.</p><input type='hidden' name='qhex' value='{}'><input type='hidden' name='reviewed' value='{}'>{inputs}<label class='mt-4 flex items-start gap-3 text-sm'><input type='checkbox' name='consent' value='yes' required><span>I approve sending these excerpts and my question to the configured model.</span></label><button class='mt-4 rounded-lg bg-cyan-200 px-4 py-3 text-xs font-semibold text-slate-950'>Send to model</button></form>",esc(client.label()),crate::knowledge::fingerprint(question),crate::knowledge::fingerprint(&crate::knowledge::prompt(question, excerpts)))
    };
    let body=format!("<div class='mx-auto max-w-3xl space-y-4'><p class='text-sm text-slate-300 light:text-slate-700'><strong>Question:</strong> {}</p>{result}<h2>Retrieved source excerpts</h2>{evidence}<a href='/knowledge' class='inline-block text-xs font-semibold text-cyan-200 light:text-cyan-800'>Start another question</a></div>",esc(question));
    layout(
        "Knowledge evidence",
        "Review the actual text before trusting an answer.",
        "/data",
        &body,
    )
}
pub fn data_list(state: &State, q: &str) -> String {
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300 light:[&_input]:border-slate-200 light:[&_input]:bg-white light:[&_input]:text-slate-900'><input name='q' aria-label='Search your data sources...' placeholder='Search your data sources...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/data/add'> Add source</a></form><div class='my-4 flex flex-wrap gap-3'><a class='inline-flex min-h-10 items-center rounded-lg bg-cyan-200 px-4 py-2 text-xs font-semibold text-slate-950' href='/knowledge'>Ask selected documents</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/processing'> Open document processing </a></div><a class='mb-5 flex items-center gap-4 rounded-2xl border border-dashed border-white/15 bg-white/[0.025] p-6 text-slate-200 hover:border-cyan-200/30 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:border-slate-300 light:bg-white light:text-slate-800 light:hover:border-cyan-400 light:[&_p]:text-slate-600' href='/data/add'><div><strong>Add a text, Markdown or CSV source</strong><p>Upload or paste demo content to store it locally on the server. XLSX and PDF uploads are not yet supported.</p></div></a><div class='mb-4 mt-8 flex flex-wrap items-center justify-between gap-3 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><div><h2>Your data sources</h2><p>Click a source to explore its contents.</p></div></div><section class='rounded-2xl border border-white/10 bg-white/[0.025] light:border-slate-200 light:bg-white'>{}</section>",esc(q),table(state,q,usize::MAX));
    layout(
        "Data Center",
        "All your company knowledge, organized in one place.",
        "/data",
        &body,
    )
}
pub fn data_add() -> String {
    layout(
        "Add a data source",
        "Add a small, fictional text, Markdown or CSV document.",
        "/data",
        r#"<div class="rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white"><div class="mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700">Demo only: content is stored unencrypted on this server. Do not use real or confidential data. Excel and PDF upload are not yet supported.</div><form action="/data/add" method="post"><label>FILE NAME (.txt, .md, .csv)</label><input aria-label='FILE NAME (.txt, .md, .csv)' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500" name="name" required maxlength="100" placeholder="notes.md"><label>DOCUMENT CONTENT</label><textarea aria-label='DOCUMENT CONTENT' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500" name="content" required maxlength="100000" placeholder="Paste document content here..."></textarea><div class="mt-5 flex flex-wrap items-center gap-3"><a class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200" href="/data">Cancel</a><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100">Add source</button></div></form><div class="my-6 border-t border-white/10 pt-6 text-xs font-semibold tracking-wider text-slate-400 light:border-slate-200 light:text-slate-600">OR UPLOAD A FILE</div><form action="/data/add" method="post" enctype="multipart/form-data"><input type="file" name="file" aria-label="Upload a text, Markdown or CSV file" accept=".txt,.md,.csv" required><div class="mt-5 flex flex-wrap items-center gap-3"><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200">Upload source</button></div></form></div>"#,
    )
}
pub fn source_detail(state: &State, name: &str) -> Option<String> {
    let mut content = String::new();
    let summary;
    let mut delete = String::new();
    if let Some(d) = model::dataset(name) {
        summary = format!(
            "{} · {} rows · {}",
            model::category(name),
            d.rows.len(),
            if name.contains("salary") || name.contains("payroll") {
                "Confidential"
            } else {
                "Internal"
            }
        );
        content += "<label>DETECTED COLUMNS</label><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs light:[&_a]:border-slate-200 light:[&_a]:bg-slate-100 light:[&_a]:text-cyan-800 light:[&_span]:bg-slate-100'>";
        for col in d.columns {
            content += &format!("<span>{}</span>", esc(col));
        }
        content += "</div><label>SAMPLE ROWS</label><div class='my-4 overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:border-b [&_th]:border-white/10 [&_th]:p-3 [&_td]:border-b [&_td]:border-white/5 [&_td]:p-3 light:[&_th]:border-slate-200 light:[&_td]:border-slate-200'><table><thead><tr>";
        for c in d.columns {
            content += &format!("<th>{}</th>", esc(c));
        }
        content += "</tr></thead><tbody>";
        for row in d.rows.iter().take(5) {
            content += "<tr>";
            for c in *row {
                content += &format!("<td>{}</td>", esc(c));
            }
            content += "</tr>";
        }
        content += "</tbody></table></div>";
    } else if let Some((_, cat, text)) = DOCS.iter().find(|(n, _, _)| *n == name) {
        summary = format!("{cat} · Demo document");
        content = format!(
            "<label>TEXT PREVIEW</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>{}</div>",
            esc(text)
        );
    } else if let Some(u) = state.uploads.iter().find(|u| u.name == name) {
        summary = "Other · Locally stored text".into();
        content = format!(
            "<label>TEXT PREVIEW</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>{}</div>",
            esc(&u.content)
        );
        delete=format!("<form action='/data/delete' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20 light:border-rose-300 light:bg-rose-50 light:text-rose-800 light:hover:bg-rose-100'>Delete source</button></form>",u.id);
    } else {
        return None;
    }
    let body=format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-6 flex gap-3 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><span class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200 light:border-slate-200 light:bg-slate-100 light:text-cyan-800'>{}</span><div><h3>{}</h3><p>{}</p></div></div>{content}<div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/data'> All sources</a></div>{delete}</div>",icon("file"),esc(name),esc(&summary));
    Some(layout(
        "Data source details",
        "Explore the information available in this demo source.",
        "/data",
        &body,
    ))
}
pub fn database(db: &Database) -> Result<String, String> {
    let tables = db.tables()?;
    let mut cards = String::new();
    for table in tables {
        let headers = table
            .columns
            .iter()
            .map(|c| format!("<th>{}</th>", esc(c)))
            .collect::<String>();
        let rows = table
            .rows
            .iter()
            .map(|row| {
                format!(
                    "<tr>{}</tr>",
                    row.iter()
                        .map(|value| format!("<td>{}</td>", esc(value)))
                        .collect::<String>()
                )
            })
            .collect::<String>();
        let _ = write!(cards,"<section class='rounded-2xl border border-white/10 bg-white/[0.025] overflow-hidden light:border-slate-200 light:bg-white' id='{}'><div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:border-slate-200 light:[&_p]:text-slate-600'><div><h2>{}</h2><p>{}</p></div>{}</div><div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300 light:[&_th]:border-slate-200 light:[&_th]:text-slate-600 light:[&_td]:border-slate-200 light:[&_td]:text-slate-700'><table><thead><tr>{headers}</tr></thead><tbody>{rows}</tbody></table></div></section>",table.id,table.title,if table.id == "orders" { "Live rows joined with customers and products" } else { "Live rows from this table" },badge(&format!("{} shown · max 100",table.rows.len()),"purple"));
    }
    let body = format!("<div class='grid gap-6 rounded-2xl border border-white/10 bg-[#101720] p-6 lg:grid-cols-2 [&_h2]:mt-4 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><div><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{}</span><h2>ESP4328 demo database</h2><p>Three related SQLite tables with fictional records. Values below are read live from the database; 1,000 millimes = 1 TND.</p><div class='my-4 flex flex-wrap gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/agent?q={}'>Ask about unpaid orders </a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/agent?q={}'>Calculate total sales</a></div></div><div class='flex flex-wrap items-center gap-3 rounded-xl bg-black/20 p-4 font-mono text-xs text-slate-300 [&_b]:text-slate-400 light:bg-slate-100 light:text-slate-700 light:[&_b]:text-slate-600'><span>customers</span><b>one to many</b><span>orders</span><b>many to one</b><span>products</span></div></div><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 mt-5 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'>{}<span>Demo data only. Queries are fixed and read-only. The database is separate from the sample Excel files and the experimental Actix backend.</span></div><div class='space-y-5'>{cards}</div>",icon("data"),url("database unpaid orders"),url("database total sales"),icon("shield"));
    Ok(layout(
        "Demo Database",
        "Explore three related tables and ask the agent about live SQLite data.",
        "/database",
        &body,
    ))
}

/// The dashboard only renders a worker snapshot; processing is never done here.
pub fn processing(result: Result<Vec<Job>, &'static str>) -> String {
    let (online, jobs) = match result {
        Ok(jobs) => (true, jobs),
        Err(e) => {
            let body = format!("<div class='flex items-center justify-between gap-4 rounded-2xl border border-white/10 bg-[#101720] p-6 [&_h2]:mt-3 [&_h2]:text-2xl [&_p]:mt-2 [&_p]:max-w-xl [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><div><span class='text-[10px] font-semibold uppercase tracking-[0.16em] text-cyan-200 light:text-cyan-800'> INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div></div><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 mt-5 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span><strong>Worker offline or not configured.</strong> {} See the README to start it. Agent Chat works independently.</span></div>", esc(e));
            return layout(
                "Processing",
                "Your background document operations, all in one place.",
                "/processing",
                &body,
            );
        }
    };
    let running = jobs
        .iter()
        .filter(|j| {
            matches!(
                j.status.as_str(),
                "queued" | "running" | "pausing" | "stopping"
            )
        })
        .count();
    let completed = jobs.iter().filter(|j| j.status == "completed").count();
    let mut cards = String::new();
    for j in &jobs {
        let percent = if j.total == 0 {
            0
        } else {
            (j.done.saturating_mul(100) / j.total).min(100)
        };
        let tone = match j.status.as_str() {
            "completed" => "green",
            "failed" | "stopped" => "amber",
            "running" => "purple",
            _ => "gray",
        };
        let actions: &[(&str, &str)] = match j.status.as_str() {
            "queued" | "running" => &[("pause", " Pause"), ("stop", " Stop")],
            "pausing" => &[("stop", " Stop")],
            "paused" => &[
                ("resume", " Resume"),
                ("stop", " Stop"),
                ("delete", " Delete"),
            ],
            "stopped" | "failed" => &[("resume", " Resume"), ("delete", " Delete")],
            "completed" => &[("delete", " Delete")],
            _ => &[],
        };
        let buttons = actions.iter().map(|(action, label)|format!("<form method='post' action='/processing/control'><input type='hidden' name='id' value='{}'><input type='hidden' name='action' value='{action}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' {}>{label}</button></form>",j.id,if *action=="delete"{"onclick=\"return confirm('Delete this job and its stored document?')\""}else{""})).collect::<String>();
        let logs = j
            .logs
            .iter()
            .map(|(time, msg)| {
                format!(
                    "<div class='flex flex-wrap gap-3 border-b border-white/5 py-2 font-mono text-xs text-slate-400 [&_time]:text-slate-400 light:border-slate-200 light:text-slate-600 light:[&_time]:text-slate-600'><time>{}</time><span>{}</span></div>",
                    esc(time),
                    esc(msg)
                )
            })
            .collect::<String>();
        let result = if j.category.is_empty() {
            String::new()
        } else {
            format!("<div class='mt-5 rounded-xl border border-white/10 bg-black/20 p-4 [&_span]:block [&_span]:text-[10px] [&_span]:tracking-widest [&_span]:text-slate-400 [&_strong]:mt-2 [&_strong]:block [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 [&_small]:text-xs [&_small]:text-amber-300 light:border-slate-200 light:bg-slate-100 light:[&_span]:text-slate-600 light:[&_p]:text-slate-600 light:[&_small]:text-amber-800'><span>SUGGESTED CATEGORY</span><strong>{}</strong><p>{}</p><small>AI suggestion · verify before use</small></div>",esc(&j.category),esc(&j.summary))
        };
        let preview = if j.preview.is_empty() {
            String::new()
        } else {
            format!("<details class='mt-4 rounded-lg border border-white/10 p-4 text-xs text-slate-300 [&_pre]:mt-3 [&_pre]:max-h-80 [&_pre]:overflow-auto [&_pre]:text-slate-400 [&_small]:text-slate-400 light:border-slate-200 light:text-slate-700 light:[&_pre]:text-slate-600 light:[&_small]:text-slate-600' data-detail='preview-{}'><summary>View extracted content preview</summary><pre>{}</pre><small>Preview limited to the first four units / 12,000 characters.</small><br><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='/processing/result?id={}&amp;unit=0'>View extracted units </a></details>",j.id,esc(&j.preview),j.id)
        };
        let _=write!(cards,"<article class='rounded-2xl border border-white/10 bg-white/[0.025] mb-4 p-5 light:border-slate-200 light:bg-white'><div class='flex items-center gap-3'><div class='min-w-0 flex-1 [&_p]:mt-1 [&_p]:font-mono [&_p]:text-[10px] [&_p]:text-slate-400 light:[&_p]:text-slate-600'><h3>{}</h3><p>DOCUMENT MISSION · JOB #{:03}</p></div>{}</div><div class='mt-5 flex flex-wrap justify-between gap-2 text-xs text-slate-400 [&_strong]:text-slate-200 light:text-slate-600 light:[&_strong]:text-slate-800'><strong>{}</strong><span>{} / {} steps · {}%</span></div><div class='mt-3 h-1.5 overflow-hidden rounded-full bg-white/10 [&_span]:block [&_span]:h-full [&_span]:rounded-full [&_span]:bg-cyan-200 light:bg-slate-200' role='progressbar' aria-label='Job progress' aria-valuemin='0' aria-valuemax='100' aria-valuenow='{}'><span style='width:{}%'></span></div><div class='mt-4 flex flex-wrap gap-2'>{}</div>{}<details class='mt-4 rounded-lg border border-white/10 p-4 text-xs text-slate-300 [&_pre]:mt-3 [&_pre]:max-h-80 [&_pre]:overflow-auto [&_pre]:text-slate-400 [&_small]:text-slate-400 light:border-slate-200 light:text-slate-700 light:[&_pre]:text-slate-600 light:[&_small]:text-slate-600' data-detail='logs-{}'><summary>Operation log <span>{} recent events</span></summary><div class='my-4 max-h-80 overflow-auto rounded-lg bg-black/20 p-3 light:bg-slate-100'>{}</div><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='/processing/logs?id={}'>View operation history </a></details>{}</article>",esc(&j.name),j.id,badge(&j.status,tone),if j.status=="running"{"Processing document"}else{"Job progress"},j.done,j.total,percent,percent,percent,buttons,result,j.id,j.logs.len(),logs,j.id,preview);
    }
    if cards.is_empty() {
        cards = "<div class='rounded-2xl border border-white/10 bg-white/[0.025] p-8 text-center [&_h3]:mt-3 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><h3>No jobs yet</h3><p>Choose a fictional document above to start your first background mission.</p></div>".into();
    }
    let status = if online {
        "Worker connected"
    } else {
        "Worker unavailable"
    };
    let body = format!(
        r#"<div class='flex items-center justify-between gap-4 rounded-2xl border border-white/10 bg-[#101720] p-6 [&_h2]:mt-3 [&_h2]:text-2xl [&_p]:mt-2 [&_p]:max-w-xl [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><div><span class='text-[10px] font-semibold uppercase tracking-[0.16em] text-cyan-200 light:text-cyan-800'> INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div></div><div class='my-5 grid gap-4 sm:grid-cols-3 [&>div]:p-5 [&_span]:block [&_span]:text-[10px] [&_span]:font-semibold [&_span]:tracking-widest [&_span]:text-slate-400 [&_strong]:mt-3 [&_strong]:block [&_strong]:text-lg [&_small]:mt-2 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:[&_span]:text-slate-600 light:[&_small]:text-slate-600' id='worker-stats'><div class='rounded-2xl border border-white/10 bg-white/[0.025] light:border-slate-200 light:bg-white'><span>WORKER STATUS</span><strong><i></i> {status}</strong><small>Separate local process · models require setup</small></div><div class='rounded-2xl border border-white/10 bg-white/[0.025] light:border-slate-200 light:bg-white'><span>IN PROGRESS</span><strong>{running:02}</strong><small>Queued or active jobs</small></div><div class='rounded-2xl border border-white/10 bg-white/[0.025] light:border-slate-200 light:bg-white'><span>COMPLETED</span><strong>{completed:02}</strong><small>Ready for review</small></div></div><div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_300px] [&_aside]:space-y-4'><section><div class='mb-4 flex flex-wrap justify-between gap-3 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><div><h2>Processing activity</h2><p>Live progress and operation history.</p></div><span class='text-[10px] font-semibold uppercase tracking-wider text-emerald-300 light:text-emerald-800' id='worker-live' aria-live='polite'><i></i> LIVE · updates every 4s</span></div><div id='worker-job-list'>{cards}</div></section><aside><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h2]:mt-4 [&_p]:mt-2 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:my-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600 light:[&_small]:text-slate-600'><h2>Start a new mission</h2><p>Choose a file and let the worker take it from here.</p><form action='/processing/upload' method='post' enctype='multipart/form-data'><label class='mt-5 block [&_input]:mt-3 [&_input]:block [&_input]:w-full [&_input]:text-xs'>DOCUMENT FILE<input type='file' name='file' accept='.pdf,.png,.jpg,.jpeg,.xlsx,.csv,.txt,.md' required></label><small>PDF, image, XLSX, CSV, TXT or MD · up to 10 MiB</small><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'> Queue document</button></form></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_p]:mt-3 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:text-xs [&_small]:text-slate-400 [&_hr]:my-4 [&_hr]:border-white/10 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600 light:[&_small]:text-slate-600 light:[&_hr]:border-slate-200'><h3>How it works</h3><p><b>01</b> Read each page, sheet or text section.</p><p><b>02</b> Classify with the worker's configured model.</p><p><b>03</b> Review results and operation logs.</p><hr><small>Progress counts units plus classification. Pause and stop take effect after the current step. Classification sends an excerpt to the worker’s configured model (Groq is external). Files and results are stored unencrypted. Demo data only.</small><br><a href='/agent' class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800'>Continue to Agent Chat </a></section></aside></div><script>
setInterval(async()=>{{try{{const r=await fetch('/processing',{{cache:'no-store'}});if(!r.ok)return;const doc=new DOMParser().parseFromString(await r.text(),'text/html');const next=doc.querySelector('#worker-job-list'), current=document.querySelector('#worker-job-list');if(!current)return;if(!next){{document.querySelector('#worker-live').textContent='WORKER OFFLINE · retrying';return}}document.querySelector('#worker-live').innerHTML='<i></i> LIVE · updates every 4s';const stats=doc.querySelector('#worker-stats');if(stats)document.querySelector('#worker-stats').replaceWith(stats);const opened=new Set(Array.from(current.querySelectorAll('details[open]')).map(x=>x.dataset.detail));next.querySelectorAll('details').forEach(x=>{{if(opened.has(x.dataset.detail))x.open=true}});current.replaceWith(next);}}catch(e){{document.querySelector('#worker-live').textContent='CONNECTION LOST · retrying'}}}},4000);
</script>"#
    );
    layout(
        "Processing",
        "Your background document operations, all in one place.",
        "/processing",
        &body,
    )
}

pub fn processing_logs(name: &str, logs: &[(String, String)]) -> String {
    let items = logs
        .iter()
        .map(|(time, msg)| {
            format!(
                "<div class='flex flex-wrap gap-3 border-b border-white/5 py-2 font-mono text-xs text-slate-400 [&_time]:text-slate-400 light:border-slate-200 light:text-slate-600 light:[&_time]:text-slate-600'><time>{}</time><span>{}</span></div>",
                esc(time),
                esc(msg)
            )
        })
        .collect::<String>();
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='/processing'> Processing</a><h2>Operation history · {}</h2><p>Latest 500 events, newest first. Document content is not included in logs.</p><div class='my-4 max-h-80 overflow-auto rounded-lg bg-black/20 p-3 light:bg-slate-100'>{}</div></section>",esc(name),items);
    layout(
        "Operation history",
        "A detailed view of this document mission.",
        "/processing",
        &body,
    )
}
pub fn processing_unit(id: u64, index: u32, label: &str, text: &str, has_next: bool) -> String {
    let previous = if index > 0 {
        format!("<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/processing/result?id={id}&amp;unit={}'> Previous unit</a>", index - 1)
    } else {
        String::new()
    };
    let next = if has_next {
        format!("<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/processing/result?id={id}&amp;unit={}'>Next unit </a>", index + 1)
    } else {
        String::new()
    };
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='/processing'> Processing</a><h2>{}</h2><p>Extracted content · unit {}. AI reading can contain errors.</p><pre class='my-5 max-h-[60vh] overflow-auto rounded-xl bg-black/20 p-4 font-mono text-xs text-slate-300 light:bg-slate-100 light:text-slate-700'>{}</pre><div class='mt-5 flex flex-wrap items-center gap-3'>{}{next}</div></section>", esc(label), index + 1, esc(text), previous);
    layout(
        "Extracted content",
        "Inspect one checkpointed document unit at a time.",
        "/processing",
        &body,
    )
}

pub fn agent(question: &str, db: &Database, client: &ModelClient, submitted: bool) -> String {
    let agent_icon = icon("agent");
    let content = if question.trim().is_empty() {
        format!("<div class='mx-auto max-w-2xl py-3 text-center [&_h2]:mt-1 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:[&_p]:text-slate-600'><h2>What can I help you find?</h2><p>Try the offline examples below, or submit a question. Database questions use local SQLite.</p><div class='mt-4 grid gap-2 text-left sm:grid-cols-2 [&_a]:rounded-xl [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/[0.03] [&_a]:p-3 [&_a]:text-xs [&_a]:text-slate-300 [&_a:hover]:border-cyan-200/30 [&_a:focus-visible]:outline [&_a:focus-visible]:outline-2 [&_a:focus-visible]:outline-cyan-300 light:[&_a]:border-slate-200 light:[&_a]:bg-slate-50 light:[&_a]:text-slate-700 light:[&_a:hover]:border-cyan-400'>{}</div></div>",["Database: list products","Database: show unpaid orders","Database: what is total sales?","Database: list customers"].iter().map(|q|format!("<a href='/agent?q={}'>{} </a>",url(q),esc(q))).collect::<String>())
    } else if let Some(result) = db.answer(question) {
        let (text, description, sources) = match result {
            Ok(a) => (
                a.text,
                a.query_description.to_string(),
                a.tables
                    .iter()
                    .map(|t| format!("<a href='/database#{}'> SQLite: {}</a>", url(t), esc(t)))
                    .collect::<String>(),
            ),
            Err(error) => {
                eprintln!("SQLite demo query failed: {error}");
                ("La base SQLite est indisponible ; aucune réponse n'a été calculée. Veuillez vérifier le serveur.".into(), "Database query failed".into(), String::new())
            }
        };
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{agent_icon}</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>StackPower Agent</strong><p>{}</p><details><summary>View database query details</summary><div class='mt-3 flex flex-col gap-2 font-mono text-xs text-slate-400 light:text-slate-600'><span> {}</span></div></details><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs light:[&_a]:border-slate-200 light:[&_a]:bg-slate-100 light:[&_a]:text-cyan-800 light:[&_span]:bg-slate-100'>{}</div></div></div>",esc(question),esc(&text),esc(&description),sources)
    } else if submitted && !client.is_offline() {
        let result = client.answer(question);
        let failed = result.is_err();
        let (text, label) = match result {
            Ok(text) => (
                text,
                format!("{} response · no company data provided", client.label()),
            ),
            Err(error) => (
                error.to_string(),
                format!("{} request failed", client.label()),
            ),
        };
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{agent_icon}</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>StackPower Agent</strong><p>{}</p><small>{}</small>{}</div></div>", esc(question), esc(&text), esc(&label), if failed {"<a href='/settings#provider-help' class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800'>Troubleshoot model access</a>"} else {""})
    } else {
        let a = model::answer(question);
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{agent_icon}</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200 light:border-slate-200 light:bg-slate-50 light:[&_p]:text-slate-700 light:[&_small]:text-slate-600 light:[&_summary]:text-cyan-800'><strong>StackPower Agent · Offline demo</strong><p>{}</p><details><summary>View {} simulated tool calls</summary><div class='mt-3 flex flex-col gap-2 font-mono text-xs text-slate-400 light:text-slate-600'>{}</div></details><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs light:[&_a]:border-slate-200 light:[&_a]:bg-slate-100 light:[&_a]:text-cyan-800 light:[&_span]:bg-slate-100'>{}</div></div></div>",esc(question),esc(&a.text),a.tools.len(),a.tools.iter().map(|t|format!("<span> {}</span>",esc(t))).collect::<String>(),a.sources.iter().map(|s|format!("<a href='/data/source?name={}'> {}</a>",url(s),esc(s))).collect::<String>())
    };
    let description = if client.is_offline() {
        "Offline demo assistant · Rule-based answers".to_string()
    } else {
        format!("{} model · External requests enabled", client.label())
    };
    let disclaimer = if client.is_offline() {
        "Demo answers are rule-based, not generated by AI. Always verify important information."
    } else {
        "Each non-database message is sent separately to the configured model service; earlier messages and workspace data are not attached. Model answers may be wrong; always verify them."
    };
    let state_label = if question.trim().is_empty() {
        "Idle · ready for input"
    } else {
        "Response shown"
    };
    let observability = observability(
        "Agent",
        &format!(
            r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><div class='flex items-center justify-between'><h2 class='text-sm'>Observability</h2><span class='text-[10px] uppercase tracking-widest text-slate-400 light:text-slate-600'>Session</span></div><div class='mt-5 space-y-4 text-xs'><div class='flex justify-between gap-3'><span class='text-slate-400 light:text-slate-600'>Agent status</span><span class='text-slate-200 light:text-slate-800' data-chat-status>{state_label}</span></div><div class='flex justify-between gap-3'><span class='text-slate-400 light:text-slate-600'>Owner</span><span class='text-slate-200 light:text-slate-800'>Local user</span></div><div class='flex justify-between gap-3'><span class='text-slate-400 light:text-slate-600'>Tokens / cost / latency</span><span class='text-slate-300 light:text-slate-700'>Not tracked</span></div><div class='flex justify-between gap-3'><span class='text-slate-400 light:text-slate-600'>Live plan</span><span class='text-slate-300 light:text-slate-700'>Not available</span></div></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><div class='flex items-center gap-2 text-cyan-200 light:text-cyan-800'>{}<h2 class='text-sm'>Permissions &amp; sources</h2></div><p class='mt-3 text-xs text-slate-400 light:text-slate-600'>Sample database questions use fixed SQLite queries. For PostgreSQL use explicit read-only commands; sources appear with the answer when available.</p><p class='mt-3 text-xs text-slate-400 light:text-slate-600'>For uploaded documents, use the <a href='/knowledge' class='text-cyan-200 underline light:text-cyan-800'>Knowledge agent</a> with explicit source selection. Ask “read my inbox” with your local token, or request “send email to … subject: … message: …” for review. Real sends require approval.</p><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800' href='/databases'>Explore database connections </a></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><h2 class='text-sm'>Need a plan?</h2><p class='mt-2 text-xs text-slate-400 light:text-slate-600'>Create an editable workflow draft, then inspect a simulated dry run.</p><a href='/forge' class='mt-4 inline-block text-xs font-medium text-cyan-200 hover:underline light:text-cyan-800'>Open workflow forge </a></section>"#,
            icon("shield")
        ),
    );
    let body = format!(
        r#"<div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_300px]'><section class='min-w-0 overflow-hidden rounded-2xl border border-white/10 bg-white/[0.025] light:border-slate-200 light:bg-white'><header class='flex flex-wrap items-center justify-between gap-4 border-b border-white/10 px-5 py-5 sm:px-6 light:border-slate-200'><div class='flex items-center gap-3'><span class='grid h-11 w-11 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-200/10 text-lg text-cyan-200 light:border-cyan-200 light:bg-cyan-50 light:text-cyan-800'>{agent_icon}</span><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400 light:text-slate-600'>Agent workspace</p><h2 class='mt-1 text-base'>StackPower Agent</h2><p class='mt-1 text-xs text-slate-400 light:text-slate-600'>{}</p></div></div><span class='inline-flex items-center gap-2 rounded-full border border-emerald-300/20 bg-emerald-300/5 px-3 py-1.5 text-xs text-emerald-300 light:border-emerald-300 light:bg-emerald-50 light:text-emerald-800'><span class='h-1.5 w-1.5 rounded-full bg-emerald-300 motion-safe:animate-pulse'></span><span data-chat-status>{state_label}</span></span></header><div id='chat-thread' data-empty='{}' aria-live='polite' class='min-h-[220px] p-5 sm:p-6'>{content}</div><div class='border-t border-white/10 p-4 sm:p-5 light:border-slate-200'><form class='chat-composer flex flex-wrap gap-2 rounded-xl border border-white/10 bg-[#080d14] p-2 focus-within:border-cyan-200/40 [&_input]:min-w-[160px] [&_input]:flex-1 [&_input]:bg-transparent [&_input]:px-3 [&_input]:py-2 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300 [&_button]:rounded-lg [&_button]:bg-cyan-200 [&_button]:px-4 [&_button]:py-2 [&_button]:text-xs [&_button]:font-semibold [&_button]:text-slate-950 [&_button:focus-visible]:outline [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-cyan-300 light:border-slate-200 light:bg-slate-50 light:[&_input]:text-slate-900' data-chat action='/agent' method='post'><label for='agent-prompt' class='sr-only'>Ask the agent a question</label><textarea id='agent-prompt' name='q' aria-describedby='chat-key-hint' rows='2' placeholder='Ask a question...' required maxlength='4000' class='min-w-[160px] flex-1 resize-y bg-transparent px-3 py-2 text-sm text-slate-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-slate-900'></textarea>{}<button aria-label='Send message'>Send </button></form><p id='chat-key-hint' class='mt-3 text-xs text-slate-400 light:text-slate-600'>Use the button to send your message.</p><p class='mt-2 text-xs text-slate-400 light:text-slate-600'>{}</p></div></section>{observability}</div>"#,
        esc(&description),
        if question.trim().is_empty() {
            "true"
        } else {
            "false"
        },
        if communications::enabled() || crate::postgres::enabled() {
            "<input class='border-l border-white/10 light:border-slate-200' type='password' name='access_token' aria-label='Local integration access token' placeholder='Local integration access token' autocomplete='off'>"
        } else {
            ""
        },
        esc(disclaimer)
    );
    layout(
        "Agent Chat",
        "Ask a question or use the available local tools.",
        "/agent",
        &body,
    )
}
pub fn forge(prompt: &str) -> String {
    let draft = if prompt.trim().is_empty() {
        "<div class='grid min-h-80 content-center text-center [&_h3]:mt-4 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:[&_p]:text-slate-600'><h3>Your workflow will appear here</h3><p>Describe what you want to do and we'll map out a starting point for you.</p></div>".into()
    } else {
        let q = prompt.to_lowercase();
        let mut steps = vec![
            "data.search_sources",
            if q.contains("policy") || q.contains("politique") {
                "data.read_document"
            } else {
                "data.read_excel"
            },
            "data.calculate",
            "report.create_markdown",
        ];
        if q.contains("email") || q.contains("mail") || q.contains("envoy") {
            steps.extend(["human.approve", "email.draft"])
        }
        let title: String = prompt.chars().take(55).collect();
        let step_html=steps.iter().enumerate().map(|(i,step)|format!("<label class='flex items-start gap-3 rounded-xl border border-white/10 bg-white/[0.025] p-3 [&_span]:grid [&_span]:h-7 [&_span]:w-7 [&_span]:shrink-0 [&_span]:place-items-center [&_span]:rounded-lg [&_span]:bg-cyan-200/10 [&_span]:text-xs [&_span]:text-cyan-200 [&_strong]:block [&_strong]:font-mono [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 cursor-pointer light:border-slate-200 light:bg-white light:[&_span]:bg-cyan-50 light:[&_span]:text-cyan-800 light:[&_small]:text-slate-600'><input type='checkbox' name='step' value='{step}' checked><span>{}</span><div><strong>{step}</strong><small>{}</small></div></label>",i+1,if *step=="human.approve"{"Approval required"}else if *step=="email.draft"{"Draft only, never sent"}else{"Simulated during dry run"})).collect::<String>();
        format!("<div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:border-slate-200 light:[&_p]:text-slate-600'><div><h2>Workflow draft</h2><p>Review your workflow before saving.</p></div>{}</div><form action='/workflows/save' method='post'><input type='hidden' name='description' value='{}'><label>WORKFLOW NAME</label><input aria-label='WORKFLOW NAME' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='name' value='{}' required><label>TRIGGER</label><select aria-label='TRIGGER' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='trigger'><option>Manual</option><option>Schedule (not enabled)</option><option>Webhook (not enabled)</option></select><label>STEPS (UNCHECK TO REMOVE)</label><div class='my-4 space-y-2'>{step_html}</div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100 w-full'> Save workflow</button></form>",badge("Draft","amber"),esc(prompt),esc(&title))
    };
    let body=format!("<div class='grid gap-5 xl:grid-cols-2'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-6 [&_h2]:mt-5 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 [&_textarea]:mt-3 [&_textarea]:min-h-40 [&_textarea]:w-full [&_textarea]:rounded-xl [&_textarea]:border [&_textarea]:border-white/10 [&_textarea]:bg-[#080d14] [&_textarea]:p-4 [&_textarea]:text-sm [&_textarea]:text-slate-100 [&_textarea:focus]:outline [&_textarea:focus]:outline-2 [&_textarea:focus]:outline-cyan-300 [&_form]:mt-6 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600 light:[&_textarea]:border-slate-200 light:[&_textarea]:bg-slate-50 light:[&_textarea]:text-slate-900'><h2>What would you like to automate?</h2><p>Describe a process in your own words. We'll create a safe, editable starting point.</p><form action='/forge'><label>DESCRIBE YOUR WORKFLOW</label><textarea aria-label='DESCRIBE YOUR WORKFLOW' name='q' required placeholder='Every month, calculate total salaries by department, create a French report, and ask Sara for approval before emailing it.'>{}</textarea><div class='my-4 text-xs text-slate-400 light:text-slate-600'> Be specific about the data, the result, and any approval needed.</div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'> Generate workflow draft</button></form><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'>{}<span><strong>You're always in control.</strong> Drafts are rule-based and never execute arbitrary code or send emails.</span></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-6 light:border-slate-200 light:bg-white'>{draft}</section></div>",esc(prompt),icon("shield"));
    layout(
        "Workflow Forge",
        "Turn an idea into a reusable workflow.",
        "/forge",
        &body,
    )
}
pub fn workflow_list(state: &State, q: &str) -> String {
    let copy_icon = icon("copy");
    let archive_icon = icon("archive");
    let rows=state.workflows.iter().filter(|w|w.name.to_lowercase().contains(&q.to_lowercase())).map(|w|format!("<div class='flex flex-wrap items-center gap-3 rounded-xl border border-white/10 bg-white/[0.025] p-4 light:border-slate-200 light:bg-white'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{}</span><div class='min-w-[180px] flex-1 [&_div]:flex [&_div]:flex-wrap [&_div]:items-center [&_div]:gap-2 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:mt-2 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:[&_p]:text-slate-600 light:[&_small]:text-slate-600'><div><h3>{}</h3>{}</div><p>{}</p><small> {} · Last dry run: {} · {} steps</small></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/workflows/run?id={}'> Dry run</a><form method='post' action='/workflows/duplicate'><input type='hidden' name='id' value='{}'><button class='grid h-9 w-9 place-items-center rounded-lg border border-white/10 text-slate-300 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-200' title='Duplicate' aria-label='Duplicate'>{copy_icon}</button></form><form method='post' action='/workflows/archive'><input type='hidden' name='id' value='{}'><button class='grid h-9 w-9 place-items-center rounded-lg border border-white/10 text-slate-300 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:text-slate-700 light:hover:bg-slate-200' title='Archive or restore' aria-label='Archive or restore'>{archive_icon}</button></form></div>",icon("workflow"),esc(&w.name),badge(&w.status,if w.status=="Active"{"green"}else{"amber"}),esc(&w.description),esc(&w.trigger),esc(&w.last_run),w.steps.len(),w.id,w.id,w.id)).collect::<String>();
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300 light:[&_input]:border-slate-200 light:[&_input]:bg-white light:[&_input]:text-slate-900'><input name='q' aria-label='Search workflows...' placeholder='Search workflows...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/forge'> Create workflow</a></form><div class='space-y-3'>{}</div>",esc(q),if rows.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400 light:border-slate-200 light:text-slate-600'>No workflows found.</div>"}else{&rows});
    layout(
        "Workflows",
        "Manage and review your company workflows.",
        "/workflows",
        &body,
    )
}
pub fn workflow_run(w: &Workflow) -> String {
    let result = model::answer(&format!("{} {}", w.name, w.description));
    let steps=w.steps.iter().enumerate().map(|(i,s)|format!("<li class='relative flex gap-4 pb-6 last:pb-0'><span class='z-10 grid h-8 w-8 shrink-0 place-items-center rounded-full border border-white/15 bg-[#121a24] font-mono text-xs text-slate-400 light:border-slate-300 light:bg-slate-100 light:text-slate-600'>{:02}</span><div class='min-w-0 pt-1'><strong class='block break-all font-mono text-xs text-slate-200 light:text-slate-800'>{}</strong><span class='mt-1 block text-xs text-slate-400 light:text-slate-600'>Planned · simulated only</span></div></li>",i+1,esc(s))).collect::<String>();
    let observability = observability(
        "Mission",
        &format!(
            r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><h2 class='text-sm'>Mission observability</h2><div class='mt-5 space-y-4 text-xs'><div class='flex justify-between'><span class='text-slate-400 light:text-slate-600'>State</span><span class='text-amber-300 light:text-amber-800'>Preview</span></div><div class='flex justify-between'><span class='text-slate-400 light:text-slate-600'>Current step</span><span class='text-slate-300 light:text-slate-700'>Not running</span></div><div class='flex justify-between'><span class='text-slate-400 light:text-slate-600'>Elapsed / tokens / cost</span><span class='text-slate-300 light:text-slate-700'>Not available</span></div><div class='flex justify-between'><span class='text-slate-400 light:text-slate-600'>Tool execution</span><span class='text-slate-300 light:text-slate-700'>None</span></div></div></section><section class='rounded-2xl border border-amber-300/15 bg-amber-300/[0.04] p-5 light:border-amber-300 light:bg-amber-50'><h2 class='text-sm'>Preview only</h2><p class='mt-3 text-xs text-slate-400 light:text-slate-600'>No workflow tools were executed, records changed, or emails sent. Live controls and execution telemetry are not available yet.</p></section>"#
        ),
    );
    let body = format!(
        r#"<div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_290px]'><div class='min-w-0 space-y-5'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='flex flex-wrap items-start justify-between gap-4'><div><p class='text-[10px] font-semibold uppercase tracking-[0.17em] text-cyan-200 light:text-cyan-800'>Mission preview / simulated</p><h2 class='mt-3 text-2xl tracking-tight'>{}</h2><p class='mt-2 max-w-2xl text-sm text-slate-400 light:text-slate-600'>{}</p></div><span class='rounded-full border border-amber-300/20 bg-amber-300/5 px-3 py-1.5 text-xs text-amber-300 light:border-amber-300 light:bg-amber-50 light:text-amber-800'>Awaiting review</span></div><div class='mt-6 flex flex-wrap gap-6 border-t border-white/10 pt-4 text-xs light:border-slate-200'><span class='text-slate-400 light:text-slate-600'>OWNER <strong class='ml-2 font-medium text-slate-200 light:text-slate-800'>Sara Ben Salah</strong></span><span class='text-slate-400 light:text-slate-600'>TRIGGER <strong class='ml-2 font-medium text-slate-200 light:text-slate-800'>{}</strong></span><span class='text-slate-400 light:text-slate-600'>CONFIDENCE <strong class='ml-2 font-medium text-slate-200 light:text-slate-800'>Not measured</strong></span></div></section><div class='grid gap-5 lg:grid-cols-2'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400 light:text-slate-600'>Plan / {} steps</p><h2 class='mt-1 text-base'>Planned sequence</h2><p class='mt-2 text-xs text-slate-400 light:text-slate-600'>Review the steps before recording this dry run.</p><ol class='mt-6'>{steps}</ol></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400 light:text-slate-600'>Preview artifact</p><h2 class='mt-1 text-base'>Example response</h2><p class='mt-4 whitespace-pre-wrap text-sm leading-7 text-slate-300 light:text-slate-700'>{}</p><div class='mt-5 rounded-lg border border-white/10 bg-black/20 p-3 text-xs text-slate-400 light:border-slate-200 light:bg-slate-100 light:text-slate-600'>This is an example response, not an executed tool result.</div></section></div><div class='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/10 bg-[#101720] p-4 light:border-slate-200 light:bg-white'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/workflows'> Back to workflows</a><form action='/workflows/run' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Record dry run</button></form></div></div>{observability}</div>"#,
        esc(&w.name),
        esc(&w.description),
        esc(&w.trigger),
        w.steps.len(),
        esc(&result.text),
        w.id
    );
    layout(
        "Workflow dry run",
        "Review the simulated result before recording it.",
        "/workflows",
        &body,
    )
}
pub fn integrations(_state: &State, connected_notice: bool) -> String {
    let gmail = if communications::enabled() {
        r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><div><h2>Gmail</h2><p>Connect with Google OAuth. Inbox access and sending need your local token.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>Local mode</span></div><div class='grid gap-4 sm:grid-cols-2 lg:grid-cols-3'><form method='post' action='/gmail/connect'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Connect Google account</button></form><form method='post' action='/gmail/inbox'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200'>Read latest inbox</button></form><form method='post' action='/gmail/disconnect'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20 light:border-rose-300 light:bg-rose-50 light:text-rose-800 light:hover:bg-rose-100'>Disconnect locally</button></form></div><p class='my-4 text-xs leading-6 text-slate-400 light:text-slate-600'>Reads up to five inbox messages. Email content is not sent to the AI model. See the README for OAuth setup and permissions.</p><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/gmail/compose'>Compose email </a></section>"#
    } else {
        "<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><div><h2>Gmail</h2><p>Connect Gmail, read your inbox, and prepare an email for approval.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>Disabled</span></div><p class='my-4 text-xs leading-6 text-slate-400 light:text-slate-600'>Real Gmail access is disabled. Configure local-only communications and Google OAuth in the README. The app does not use the Gmail account connected to this Arena conversation.</p></section>"
    };
    let business = if communications::enabled() {
        "<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/whatsapp/business'>Prepare Business API message </a>"
    } else {
        "<p class='my-4 text-xs leading-6 text-slate-400 light:text-slate-600'>Optional Business API sending requires local-only setup and explicit approval. See README.</p>"
    };
    let notice = if connected_notice {
        "<div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>Google authorization completed. You can now read your inbox with the local access token.</span></div>"
    } else {
        ""
    };
    let body = format!(
        r#"<div class='space-y-5'>{notice}<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 light:border-slate-200 light:bg-white'><h2>Database connections</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Explore local and cloud database options, including read-only PostgreSQL.</p><a href='/databases' class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800'>Explore databases</a></section><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span><strong>Review before sending.</strong> Gmail and Business API sends require separate approval and must be enabled on the server. Workflows never send messages.</span></div>{gmail}<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><div><h2>WhatsApp</h2><p>Try your personal WhatsApp, or use the official Business API.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>Manual option</span></div><form method='post' action='/whatsapp/personal'><div class='grid gap-4 sm:grid-cols-2 lg:grid-cols-3'><div><label>PHONE NUMBER WITH COUNTRY CODE</label><input aria-label='PHONE NUMBER WITH COUNTRY CODE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='to' inputmode='numeric' placeholder='216...' required maxlength='15'></div><div><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='body' required maxlength='4096' placeholder='Write your message...'></textarea></div></div><p class='my-4 text-xs leading-6 text-slate-400 light:text-slate-600'>We prepare a link; WhatsApp opens separately and you choose whether to send.</p><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Preview WhatsApp link</button></form><div class='my-5 border-t border-white/10 light:border-slate-200'></div>{business}</section><section class='rounded-2xl border border-white/10 bg-white/[0.025] flex flex-wrap items-center gap-4 p-5 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><div><div class='flex flex-wrap items-center gap-2'><h2>MySQL / MariaDB</h2><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>Optional</span></div><p>Test a local XAMPP connection and inspect allowlisted schema metadata.</p></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/mysql'>Configure connection</a></section></div>"#
    );
    layout(
        "Integrations",
        "Bring your communication tools together.",
        "/integrations",
        &body,
    )
}
fn token_input() -> &'static str {
    "<label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='password' name='access_token' autocomplete='off' required>"
}
pub fn email_compose(agent_request: Option<&str>) -> String {
    let intro = if agent_request.is_some() {
        "The agent prepared a compose form. Fill in the exact recipient and message; nothing is sent without your separate approval."
    } else {
        "Prepare a message, then review and approve it before sending."
    };
    let status = if communications::email_enabled() {
        "Real email sending is enabled locally."
    } else {
        "Real email sending is disabled. Enable it in server configuration to request approval."
    };
    let (to, subject, message) = agent_request
        .map(communications::agent_email_fields)
        .unwrap_or_default();
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>{} {}</span></div><form method='post' action='/gmail/preview'>{}<label>TO</label><input aria-label='TO' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='email' name='to' maxlength='254' required placeholder='recipient@example.com' value='{}'><label>SUBJECT</label><input aria-label='SUBJECT' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='subject' maxlength='200' value='{}' required><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='body' maxlength='10000' required>{}</textarea><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/integrations'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Review email </button></div></form></section>",esc(intro),esc(status),token_input(),esc(&to),esc(&subject),esc(&message));
    layout(
        "Compose email",
        "A human must approve every real send.",
        "/integrations",
        &body,
    )
}
pub fn business_compose() -> String {
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>Official WhatsApp Business Cloud API sends free-form text only within the recipient’s customer-service window. Obtain consent. No incoming messages, templates, or delivery status are implemented.</span></div><form method='post' action='/whatsapp/preview'>{}<label>PHONE NUMBER WITH COUNTRY CODE (DIGITS ONLY)</label><input aria-label='PHONE NUMBER WITH COUNTRY CODE (DIGITS ONLY)' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='to' inputmode='numeric' maxlength='15' required><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' name='body' maxlength='4096' required></textarea><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/integrations'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Review message </button></div></form><p class='my-4 text-xs leading-6 text-slate-400 light:text-slate-600'>Business API sending is {}. Set server-side credentials and the explicit sending flag; see README.</p></section>", token_input(),if communications::whatsapp_enabled(){"enabled"}else{"disabled"});
    layout(
        "WhatsApp Business",
        "Prepare a business message for approval.",
        "/integrations",
        &body,
    )
}
pub fn oauth_link(url: &str) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><h2>Continue to Google</h2><p>Google will ask for Gmail read and send permissions. Only connect an account you control. The local OAuth token is stored unencrypted on this machine.</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/integrations'>Cancel</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='{}' rel='noreferrer'>Continue to Google </a></div></section>",esc(url));
    layout(
        "Connect Gmail",
        "Authorize a local Google connection.",
        "/integrations",
        &body,
    )
}
pub fn personal_result(link: &str, to: &str, text: &str) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>Nothing has been sent. The link opens WhatsApp, where you decide whether to send.</span></div><label>TO</label><p>{}</p><label>MESSAGE</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700'>{}</div><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/integrations'>Back</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='{}' target='_blank' rel='noopener noreferrer'>Open WhatsApp </a></div></section>",esc(to),esc(text),esc(link));
    layout(
        "WhatsApp preview",
        "Review before opening WhatsApp.",
        "/integrations",
        &body,
    )
}
pub fn approval(pending: &Pending, nonce: &str) -> String {
    let (kind, to, subject, body) = match pending {
        Pending::Email { to, subject, body } => {
            ("Email", to.as_str(), Some(subject.as_str()), body.as_str())
        }
        Pending::WhatsApp { to, body } => ("WhatsApp Business", to.as_str(), None, body.as_str()),
    };
    let subj = subject.map(|s| format!("<div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400 light:text-slate-600'>Subject</dt><dd class='mt-2 break-words text-sm text-slate-200 light:text-slate-800'>{}</dd></div>", esc(s))).unwrap_or_default();
    let modify = if subject.is_some() {
        "/gmail/compose"
    } else {
        "/whatsapp/business"
    };
    let content = format!(
        r#"<section class='mx-auto max-w-3xl overflow-hidden rounded-2xl border border-white/10 bg-[#101720] light:border-slate-200 light:bg-white'><header class='border-b border-white/10 p-6 sm:p-8 light:border-slate-200'><p class='text-[10px] font-semibold uppercase tracking-[0.18em] text-amber-300 light:text-amber-800'>Awaiting approval</p><h2 class='mt-3 text-2xl tracking-tight'>Review before sending</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Nothing has been sent. Confirm the exact action and recipient before continuing.</p></header><div class='space-y-5 p-6 sm:p-8'><div class='rounded-xl border border-amber-300/20 bg-amber-300/5 p-4 light:border-amber-300 light:bg-amber-50'><strong class='text-sm text-amber-200 light:text-amber-900'>Real external action</strong><p class='mt-1 text-xs text-slate-300 light:text-slate-700'>Approval sends this message through {}. It cannot be undone by StackPower.</p></div><dl class='grid gap-5 rounded-xl border border-white/10 bg-black/20 p-5 sm:grid-cols-2 light:border-slate-200 light:bg-slate-100'><div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400 light:text-slate-600'>Action / affected system</dt><dd class='mt-2 text-sm text-slate-200 light:text-slate-800'>Send via {}</dd></div><div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400 light:text-slate-600'>Recipient</dt><dd class='mt-2 break-all text-sm text-slate-200 light:text-slate-800'>{}</dd></div>{subj}<div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400 light:text-slate-600'>Risk / impact</dt><dd class='mt-2 text-sm text-slate-200 light:text-slate-800'>External message · delivered by provider</dd></div></dl><div><h3 class='text-xs font-semibold uppercase tracking-wider text-slate-400 light:text-slate-600'>Message data</h3><div class='mt-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-200 light:border-slate-200 light:bg-slate-100 light:text-slate-800'>{}</div></div><form action='/communications/approve' method='post'><input type='hidden' name='nonce' value='{}'>{}<p class='my-4 text-sm text-slate-300 light:text-slate-700'><label class='flex items-start gap-3'><input class='mt-0.5 accent-cyan-200' type='checkbox' name='approved' value='yes' required><span>I approve sending this exact message.</span></label></p><div class='flex flex-wrap items-center gap-3 border-t border-white/10 pt-5 light:border-slate-200'><button class='inline-flex min-h-10 items-center justify-center rounded-lg bg-cyan-200 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300'>Approve &amp; send</button><a class='inline-flex min-h-10 items-center rounded-lg border border-white/10 bg-white/5 px-4 text-xs font-semibold text-slate-200 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='{}'>Modify (start again)</a><a class='inline-flex min-h-10 items-center rounded-lg px-3 text-xs text-slate-300 hover:text-white focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-slate-700 light:hover:text-slate-900' href='/integrations'>Cancel</a></div></form><p class='text-xs text-slate-400 light:text-slate-600'>Approval expires after five minutes and can be used once. If delivery is uncertain, check the provider before retrying.</p></div></section>"#,
        esc(kind),
        esc(kind),
        esc(to),
        esc(body),
        esc(nonce),
        token_input(),
        modify
    );
    layout(
        "Review and approve",
        "A separate approval is required for real sending.",
        "/integrations",
        &content,
    )
}
pub fn inbox_page(messages: &[Mail], from_agent: bool) -> String {
    let items=messages.iter().map(|m|format!("<article class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h3]:mt-4 [&_pre]:mt-3 [&_pre]:text-sm [&_pre]:text-slate-300 light:border-slate-200 light:bg-white light:[&_pre]:text-slate-700'><div class='flex flex-wrap justify-between gap-2 text-xs [&_small]:text-slate-400 light:[&_small]:text-slate-600'><strong>{}</strong><small>{}</small></div><h3>{}</h3><pre>{}</pre></article>",esc(&m.from),esc(&m.date),esc(&m.subject),esc(&m.body))).collect::<String>();
    let empty = if items.is_empty() {
        "<div class='rounded-2xl border border-white/10 bg-white/[0.025] p-8 text-center [&_h3]:mt-3 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600'><h3>No messages in the inbox.</h3></div>"
    } else {
        ""
    };
    let body=format!("<div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>Latest five inbox messages, with up to 4,000 characters of inline plain text each. Attachments are not opened or downloaded separately. Nothing is sent to the AI model.</span></div><div class='space-y-4'>{items}{empty}</div><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='{}'> Back</a></div>",if from_agent{"/agent"}else{"/integrations"});
    layout(
        if from_agent {
            "Agent · Inbox"
        } else {
            "Gmail inbox"
        },
        "Read recent messages without marking them as read.",
        if from_agent {
            "/agent"
        } else {
            "/integrations"
        },
        &body,
    )
}
pub fn communication_result(text: &str) -> String {
    layout("Communications", "Action completed.", "/integrations", &format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span>{}</span></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/integrations'>Back to integrations</a></section>",esc(text)))
}

pub fn database_catalog() -> String {
    let categories = [
        ("PostgreSQL", "Local PostgreSQL and compatible hosted services, including Supabase, Neon, AWS RDS and Google Cloud SQL.", "Read approved tables · opt-in", Some("/postgres")),
        ("MySQL / MariaDB", "Local XAMPP and compatible hosted services such as AWS RDS and Cloud SQL.", "Schema discovery only", Some("/mysql")),
        ("SQLite", "Built-in sample SQLite database. Connecting an arbitrary local file is not supported yet.", "Sample database only", Some("/database")),
        ("Microsoft SQL Server / Azure SQL", "SQL Server on-premises or hosted Azure SQL.", "Not implemented", None),
        ("Oracle Database", "Oracle databases on-premises or hosted.", "Not implemented", None),
        ("MongoDB / Atlas", "Document databases hosted locally or in Atlas.", "Not implemented", None),
        ("Cloud Firestore", "Google Cloud document database.", "Not implemented", None),
        ("Amazon DynamoDB", "AWS key-value and document database.", "Not implemented", None),
        ("Redis", "Key-value data stores, locally or hosted.", "Not implemented", None),
        ("Apache Cassandra", "Distributed wide-column databases and compatible services.", "Not implemented", None),
        ("Snowflake", "Cloud data warehouse.", "Not implemented", None),
        ("Google BigQuery", "Google Cloud analytical data warehouse.", "Not implemented", None),
        ("Amazon Redshift", "AWS analytical data warehouse.", "Not implemented", None),
        ("ClickHouse", "Analytical database, self-hosted or cloud.", "Not implemented", None),
        ("DuckDB", "Embedded analytical database files.", "Not implemented", None),
        ("Elasticsearch / OpenSearch", "Search and analytics engines, self-hosted or managed.", "Not implemented", None),
    ];
    let cards = categories.iter().map(|(name, desc, status, link)| {
        let action = link.map(|href| format!("<a href='{href}' class='mt-4 inline-block text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800'>Open setup</a>")).unwrap_or_default();
        format!("<article class='rounded-xl border border-white/10 bg-white/[0.025] p-4 light:border-slate-200 light:bg-white'><h2 class='text-sm'>{}</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>{}</p><p class='mt-3 text-xs font-medium text-cyan-200 light:text-cyan-800'>{}</p>{action}</article>",esc(name),esc(desc),esc(status))
    }).collect::<String>();
    let body=format!("<div class='mb-5 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'>Choose a database family rather than its hosting provider. This is a non-exhaustive guide; options marked not implemented cannot connect yet. PostgreSQL reads are explicit and do not send rows to a model.</div><div class='grid gap-3 sm:grid-cols-2 xl:grid-cols-3'>{cards}</div>");
    layout(
        "Databases",
        "Choose a local or cloud database integration.",
        "/databases",
        &body,
    )
}
pub fn postgres_setup(enabled: bool) -> String {
    let badge = if enabled {
        "Enabled locally"
    } else {
        "Disabled"
    };
    let forms = if enabled {
        r#"<div class='grid gap-4 lg:grid-cols-2'><form action='/postgres/test' method='post' class='rounded-xl border border-white/10 p-4 light:border-slate-200'><h2>Test connection</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Checks connectivity and the read-only role without reading table rows.</p><label for='pg-test-token' class='mt-4 block'>Local PostgreSQL access token</label><input id='pg-test-token' name='access_token' type='password' autocomplete='off' required class='mt-2 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 light:border-slate-200 light:bg-slate-50 light:text-slate-900'><button class='mt-4 rounded-lg bg-cyan-200 px-4 py-2.5 text-xs font-semibold text-slate-950'>Test connection</button></form><form action='/postgres/read' method='post' class='rounded-xl border border-white/10 p-4 light:border-slate-200'><h2>Read an approved table</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Returns up to 20 rows and 20 columns. Data is not sent to the AI model.</p><label for='pg-table' class='mt-4 block'>Approved table (schema.table)</label><input id='pg-table' name='table' placeholder='public.products' required maxlength='127' class='mt-2 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 light:border-slate-200 light:bg-slate-50 light:text-slate-900'><label for='pg-read-token' class='mt-4 block'>Local PostgreSQL access token</label><input id='pg-read-token' name='access_token' type='password' autocomplete='off' required class='mt-2 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 light:border-slate-200 light:bg-slate-50 light:text-slate-900'><button class='mt-4 rounded-lg bg-cyan-200 px-4 py-2.5 text-xs font-semibold text-slate-950'>Read table</button></form></div>"#
    } else {
        "<p class='rounded-xl border border-white/10 p-4 text-sm text-slate-300 light:border-slate-200 light:text-slate-700'>PostgreSQL is disabled. Configure a dedicated read-only account and approved tables in the server environment, then restart locally. See the README for setup.</p>"
    };
    let body = format!(
        r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='flex flex-wrap items-center justify-between gap-3'><h2>PostgreSQL</h2><span class='rounded-full border border-white/10 px-3 py-1 text-xs text-slate-300 light:border-slate-200 light:text-slate-700'>{badge}</span></div><p class='mt-3 text-sm text-slate-400 light:text-slate-600'>Use a local PostgreSQL server or a compatible cloud endpoint. Only explicitly allowed base tables can be read; arbitrary SQL and changes are not supported.</p><p class='my-4 text-sm text-slate-300 light:text-slate-700'>Run StackPower on your own machine with a dedicated, least-privilege database account. Remote connections require verified TLS. The server is unauthenticated and is not safe for sensitive data or public exposure.</p>{forms}<div class='mt-6 border-t border-white/10 pt-4 light:border-slate-200'><h2>Use from Agent Chat</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>Enter the PostgreSQL access token in chat and send <code>postgres tables</code>, <code>postgres test</code>, or <code>postgres read public.products</code>. Replace the table with an approved name. These commands are handled locally, not by the AI model.</p><a href='/agent' class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800'>Open Agent Chat</a></div></section>"#
    );
    layout(
        "PostgreSQL",
        "Connect a local or hosted PostgreSQL database.",
        "/postgres",
        &body,
    )
}
pub fn postgres_tables(tables: &[String]) -> String {
    let items = tables
        .iter()
        .map(|t| format!("<li><code>{}</code></li>", esc(t)))
        .collect::<String>();
    layout("Approved PostgreSQL tables", "Configured locally; permissions and existence are checked when you read.", "/postgres", &format!("<section class='rounded-2xl border border-white/10 p-5 light:border-slate-200'><h2>Approved tables</h2><ul class='mt-4 space-y-2 text-sm text-slate-300 light:text-slate-700'>{items}</ul><p class='mt-4 text-sm text-slate-400 light:text-slate-600'>Use postgres read followed by a table name. Rows are not sent to the AI model.</p></section>"))
}
pub fn postgres_result(result: &crate::postgres::ResultData) -> String {
    if result.table.is_empty() {
        return layout("PostgreSQL connection", "Connection test", "/postgres", "<section class='rounded-2xl border border-white/10 p-5 light:border-slate-200'><h2>Connection succeeded</h2><p class='mt-2 text-sm text-slate-300 light:text-slate-700'>A read-only transaction was verified. Table access is checked separately when you read.</p><a class='mt-4 inline-block text-xs font-semibold text-cyan-200 light:text-cyan-800' href='/postgres'>Back to PostgreSQL</a></section>");
    }
    let columns=result.columns.iter().map(|c|format!("<th scope='col' class='whitespace-nowrap border-b border-white/10 px-3 py-3 text-left text-xs light:border-slate-200'>{}</th>",esc(c))).collect::<String>();
    let rows=result.rows.iter().map(|row|format!("<tr>{}</tr>",row.iter().map(|v|format!("<td class='max-w-xs break-words border-b border-white/5 px-3 py-3 align-top text-sm light:border-slate-200'>{}</td>",esc(v))).collect::<String>())).collect::<String>();
    let note = if result.truncated {
        "More than 20 rows exist; only the first 20 are shown."
    } else {
        "Up to 20 rows shown; row order is not guaranteed."
    };
    let body=format!("<section class='rounded-2xl border border-white/10 p-5 light:border-slate-200'><h2>{}</h2><p class='mt-2 text-sm text-slate-400 light:text-slate-600'>{note} Values are limited to 256 characters. Data is not sent to the AI model.</p><div class='mt-4 overflow-x-auto'><table class='w-full'><thead><tr>{columns}</tr></thead><tbody>{rows}</tbody></table></div><p class='mt-4 text-xs text-slate-400 light:text-slate-600'>{} row(s) returned.</p><a href='/postgres' class='mt-4 inline-block text-xs font-semibold text-cyan-200 hover:underline light:text-cyan-800'>Back to PostgreSQL</a></section>",esc(&result.table),result.rows.len());
    layout(
        "PostgreSQL result",
        "Read-only table preview",
        "/postgres",
        &body,
    )
}
pub fn mysql_setup(enabled: bool, token_configured: bool) -> String {
    let status = if enabled && token_configured {
        badge("Ready to test", "green")
    } else {
        badge("Disabled", "gray")
    };
    let form = if enabled && token_configured {
        "<form action='/mysql/test' method='post'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500' type='password' name='access_token' minlength='24' maxlength='1024' autocomplete='off' required><div class='mt-5 flex flex-wrap items-center gap-3'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Test connection &amp; inspect schema</button></div></form>"
    } else {
        "<p class='my-4 text-sm text-slate-400 light:text-slate-600'>MySQL is disabled. Configure the server locally and restart it to enable a connection test.</p>"
    };
    let body=format!("<div class='space-y-5'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'>{}<span><strong>First step: schema discovery only.</strong> No company rows are read, no data is changed, and the agent cannot query this connection yet. Only explicitly allowlisted table names are inspected.</span></div><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{}</span><div><h2>MySQL / MariaDB</h2><p>Compatible connection path for a local XAMPP database.</p></div>{status}</div><div class='my-6 grid gap-3 sm:grid-cols-3 [&>div]:flex [&>div]:gap-3 [&_b]:font-mono [&_b]:text-cyan-200 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:[&_b]:text-cyan-800 light:[&_small]:text-slate-600'><div><b>01</b><span><strong>Start XAMPP</strong><small>Use a test database and a non-root, SELECT-only account.</small></span></div><div><b>02</b><span><strong>Configure locally</strong><small>Set the database connection, table allowlist and access token in server environment variables.</small></span></div><div><b>03</b><span><strong>Inspect the schema</strong><small>Use the local token below; credentials never enter this page.</small></span></div></div>{form}<div class='my-4 text-sm text-slate-400 light:text-slate-600'>See the README for setup, TLS and XAMPP instructions. The hosted preview cannot reach XAMPP running on your computer through 127.0.0.1.</div></section></div>",icon("shield"),icon("data"));
    layout(
        "MySQL / XAMPP",
        "Connect a local legacy database, one safe step at a time.",
        "/mysql",
        &body,
    )
}
pub fn mysql_result(result: Result<Metadata, &'static str>) -> String {
    let body = match result {
        Ok(meta) => {
            let columns=meta.columns.iter().map(|c|format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",esc(&c.table),esc(&c.name),esc(&c.kind),esc(&c.nullable))).collect::<String>();
            let content=if columns.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400 light:border-slate-200 light:text-slate-600'>Connected, but no allowed columns were visible. Check the table names and account permissions.</div>".to_string()}else{format!("<div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300 light:[&_th]:border-slate-200 light:[&_th]:text-slate-600 light:[&_td]:border-slate-200 light:[&_td]:text-slate-700'><table><thead><tr><th>TABLE</th><th>COLUMN</th><th>TYPE</th><th>NULLABLE</th></tr></thead><tbody>{columns}</tbody></table></div>")};
            format!("<div class='space-y-5'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'>{}<span>Connection succeeded. Only schema metadata is shown; no table rows were read.</span></div><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white'><div class='flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:[&_p]:text-slate-600'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200 light:border-slate-200 light:bg-cyan-50 light:text-cyan-800'>{}</span><div><h2>Connection successful</h2><p>Database: {} · {} column(s){} </p></div>{}</div>{content}<div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/mysql'>Back to connection</a></div></section></div>",icon("shield"),icon("data"),esc(&meta.database),meta.columns.len(),if meta.truncated{" · first 200 only"}else{""},badge("Connected", "green"))
        },
        Err(message) => format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 light:border-cyan-200 light:bg-cyan-50 light:text-slate-700'><span><strong>Connection test failed.</strong> {}</span></div><p class='my-4 text-sm text-slate-400 light:text-slate-600'>No credentials or detailed server errors are shown. Check your local configuration and consult the README.</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/mysql'>Back to connection</a></div></div>",esc(message)),
    };
    layout(
        "MySQL connection test",
        "Inspecting allowlisted schema metadata.",
        "/mysql",
        &body,
    )
}

pub fn activity(state: &State) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] overflow-hidden [&>div:last-child]:p-5 light:border-slate-200 light:bg-white'><div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 light:border-slate-200 light:[&_p]:text-slate-600'><div><h2>Workspace activity</h2><p>Actions taken in this demo workspace.</p></div>{}</div>{}</section>",badge(&format!("{} events",state.events.len()),"gray"),timeline(state,usize::MAX));
    layout(
        "Activity Log",
        "A timeline of activity in your workspace.",
        "/activity",
        &body,
    )
}
pub fn settings(client: &ModelClient) -> String {
    let body = format!(
        r#"<div class="grid gap-5 lg:grid-cols-2"><section class="rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 [&_h2]:text-base [&_p]:my-4 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600"><h2>Workspace details</h2><p>Information about your demo company.</p><label>WORKSPACE NAME</label><input aria-label='WORKSPACE NAME' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500" value="ESP4328" readonly><label>LOCATION</label><input aria-label='LOCATION' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500" value="Tunis, Tunisia" readonly><label>DEFAULT CURRENCY</label><input aria-label='DEFAULT CURRENCY' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50 light:border-slate-200 light:bg-slate-50 light:text-slate-900 light:placeholder:text-slate-500" value="TND" readonly></section><section class="rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 [&_h2]:text-base [&_p]:my-4 [&_p]:text-sm [&_p]:text-slate-400 light:border-slate-200 light:bg-white light:[&_p]:text-slate-600"><h2>Workspace status</h2><p>The Rust-rendered preview stores workspace changes and the SQLite demo database unencrypted on the server. Database queries are read-only; workflow runs are simulated. Gmail sending is separately opt-in and approval-gated. Do not upload sensitive information.</p><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:border-slate-200 light:[&_small]:text-slate-600"><span><strong>Workflow execution</strong><small>Runs are simulated</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700">Simulated</span></div><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:border-slate-200 light:[&_small]:text-slate-600"><span><strong>AI provider</strong><small>Set STACKPOWER_MODEL_PROVIDER to groq or ollama and configure its credentials or model in the server environment. See the README for setup.</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700">{}</span></div><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 light:border-slate-200 light:[&_small]:text-slate-600"><span><strong>Real email sending</strong><small>Separate server opt-in and approval required</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300 light:border-slate-200 light:bg-slate-100 light:text-slate-700">{}</span></div><form action="/settings/reset" method="post"><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20 light:border-rose-300 light:bg-rose-50 light:text-rose-800 light:hover:bg-rose-100" onclick="return confirm('Reset workspace data? The SQLite database will not be reset.')">Reset workspace data</button></form></section></div>"#,
        esc(client.label()),
        if communications::email_enabled() {
            "Enabled"
        } else {
            "Disabled"
        }
    );
    let model = client
        .model_name()
        .map(esc)
        .unwrap_or_else(|| "None".into());
    let body = format!(
        r#"{body}<section id="provider-help" class="mt-5 rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 light:border-slate-200 light:bg-white"><h2 class="text-base">Model setup &amp; troubleshooting</h2><p class="mt-2 text-sm text-slate-400 light:text-slate-600">Configured provider: <strong class="text-slate-200 light:text-slate-800">{}</strong> · Model: <strong class="break-all text-slate-200 light:text-slate-800">{model}</strong>. Configuration does not confirm access or connectivity.</p><div class="mt-5 space-y-3 text-sm leading-6 text-slate-300 light:text-slate-700"><p><strong>HTTP 403:</strong> The request was refused. The status alone cannot identify the cause. Check the provider account and whether the selected model is allowed in both the Groq organization and project settings. A valid key can still lack model access. Also check whether the server's network allows HTTPS access to the provider.</p><p><strong>HTTP 401:</strong> Check the API key in the environment of the terminal that starts the web server. <strong>HTTP 429:</strong> Check provider rate limits or quota and wait before trying again.</p><p>For Groq, set <code>STACKPOWER_MODEL_PROVIDER=groq</code>, <code>STACKPOWER_MODEL_NAME</code> and <code>GROQ_API_KEY</code> in the server environment, then restart the Rust web process. The app does not load a .env file automatically. Keep the key private; never paste it into chat or a browser form.</p><p>No automatic retries are made. The separate unfinished Actix prototype is not required for Agent Chat. See the README for setup and platform-specific commands.</p></div><a class="mt-4 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300 light:text-cyan-800" href="https://console.groq.com/" target="_blank" rel="noopener noreferrer">Open Groq console</a></section>"#,
        esc(client.label())
    );
    layout(
        "Settings",
        "Manage your workspace preferences.",
        "/settings",
        &body,
    )
}
pub fn error_page(message: &str) -> String {
    layout("Something went wrong","Please review the message below.","",&format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7 light:border-slate-200 light:bg-white'><p id='error-message'>{}</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10 light:border-slate-200 light:bg-slate-100 light:text-slate-800 light:hover:bg-slate-200' href='/'>Back to dashboard</a></div></div>",esc(message)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mission_control_preserves_core_forms_and_responsive_navigation() {
        let home = dashboard(&State::default(), &ModelClient::Offline);
        assert!(home.contains("action='/agent' method='post'"));
        assert!(home.contains("name='q'"));
        assert!(home.contains(r#"aria-label="Open navigation""#));
        assert!(home.contains("What can I help you with?"));
        assert!(home.contains("simulated previews"));
        assert!(home.contains("id=\"sidebar-toggle\""));
        assert!(home.contains("id=\"theme-toggle\""));
        let page = workflow_run(&State::default().workflows[0]);
        assert!(page.contains("action='/workflows/run' method='post'"));
        assert!(page.contains("name='id'"));
        assert!(page.contains("No workflow tools were executed"));
    }
    #[test]
    fn model_help_shows_escaped_model_without_exposing_credentials() {
        let client = ModelClient::Groq {
            key: "private-key".into(),
            model: "<model>".into(),
            python: "python3".into(),
        };
        let page = settings(&client);
        assert!(page.contains("id=\"provider-help\""));
        assert!(page.contains("&lt;model&gt;"));
        assert!(!page.contains("private-key"));
    }
    #[test]
    fn approval_preserves_exact_send_contract_and_escapes_message() {
        let page = approval(
            &Pending::Email {
                to: "a@example.com".into(),
                subject: "<subject>".into(),
                body: "<script>".into(),
            },
            "nonce-123",
        );
        assert!(page.contains("action='/communications/approve' method='post'"));
        assert!(page.contains("name='nonce' value='nonce-123'"));
        assert!(page.contains("name='access_token'"));
        assert!(page.contains("name='approved' value='yes' required"));
        assert!(page.contains("&lt;subject&gt;"));
        assert!(!page.contains("<script>"));
        assert!(page.contains("Nothing has been sent"));
    }
    #[test]
    fn database_views_report_live_sources() {
        let path = std::env::temp_dir().join(format!("stackpower-views-{}.db", std::process::id()));
        let db = Database::initialize(path.clone()).unwrap();
        let page = database(&db).unwrap();
        assert!(page.contains("Industrial filter"));
        assert!(page.contains("joined with customers and products"));
        let answer = agent(
            "database unpaid orders <script>",
            &db,
            &ModelClient::Offline,
            false,
        );
        assert!(answer.contains("3 commande(s)"));
        assert!(answer.contains("SQLite: customers"));
        assert!(!answer.contains("<script>"));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn mysql_metadata_is_html_escaped() {
        let page = mysql_result(Ok(Metadata {
            database: "<company>".into(),
            columns: vec![crate::mysql::Column {
                table: "clients".into(),
                name: "<script>".into(),
                kind: "varchar(20)".into(),
                nullable: "YES".into(),
            }],
            truncated: false,
        }));
        assert!(page.contains("&lt;company&gt;"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(!page.contains("<script>"));
    }
    #[test]
    fn escapes_user_input() {
        let html = memory_form(Some(&Memory {
            id: 4,
            title: "<script>\"".into(),
            kind: "note".into(),
            content: "<img onerror=x>".into(),
            tags: "x".into(),
            importance: "low".into(),
        }));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;&quot;"));
    }
}

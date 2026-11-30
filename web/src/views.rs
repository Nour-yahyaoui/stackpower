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
    let path=match name {
 "dashboard"=>"<rect x='3' y='3' width='7' height='9' rx='1'/><rect x='14' y='3' width='7' height='5' rx='1'/><rect x='14' y='12' width='7' height='9' rx='1'/><rect x='3' y='16' width='7' height='5' rx='1'/>",
 "memory"=>"<path d='M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z'/>",
 "data"=>"<ellipse cx='12' cy='5' rx='9' ry='3'/><path d='M3 5v14c0 4 18 4 18 0V5M3 12c0 4 18 4 18 0'/>",
 "agent"=>"<path d='m12 3 1.8 5.5L19 10l-5.2 1.5L12 17l-1.8-5.5L5 10l5.2-1.5zM19 15l.7 2.3L22 18l-2.3.7L19 21l-.7-2.3L16 18l2.3-.7z'/>",
 "workflow"=>"<circle cx='6' cy='4' r='2'/><circle cx='18' cy='20' r='2'/><circle cx='6' cy='20' r='2'/><path d='M6 6v12M18 18v-4a4 4 0 0 0-4-4H6'/>",
 "integration"=>"<rect x='3' y='5' width='18' height='14' rx='2'/><path d='m3 7 9 6 9-6'/>",
 "activity"=>"<path d='M3 12h4l3-8 4 16 3-8h4'/>",
 "settings"=>"<circle cx='12' cy='12' r='3'/><circle cx='12' cy='12' r='9'/>",
 "file"=>"<path d='M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h8'/>",
 "arrow"=>"<path d='M5 12h14M12 5l7 7-7 7'/>",
 "shield"=>"<path d='M12 22s8-4 8-11V5l-8-3-8 3v6c0 7 8 11 8 11zM9 12l2 2 4-4'/>",
 _=>"<path d='M12 5v14M5 12h14'/>",
 };
    format!("<svg width='17' height='17' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'>{path}</svg>")
}
fn nav_link(path: &str, name: &str, ico: &str, current: &str) -> String {
    format!(
        "<a href='{path}' class='nav-item {}'>{}<span>{name}</span>{}</a>",
        if current == path { "active" } else { "" },
        icon(ico),
        if path == "/agent" {
            "<span class='new-label'>DEMO</span>"
        } else {
            ""
        }
    )
}
fn section(label: &str, links: &[(&str, &str, &str)], current: &str) -> String {
    let items = links
        .iter()
        .map(|(p, n, i)| nav_link(p, n, i, current))
        .collect::<String>();
    format!("<div class='nav-group'><div class='nav-label'>{label}</div>{items}</div>")
}
pub fn layout(title: &str, subtitle: &str, current: &str, body: &str) -> String {
    let nav = format!(
        "{}{}{}",
        section(
            "WORKSPACE",
            &[
                ("/", "Dashboard", "dashboard"),
                ("/memory", "Memory Center", "memory"),
                ("/data", "Data Center", "data"),
                ("/processing", "Processing", "workflow"),
                ("/database", "Demo Database", "data"),
                ("/agent", "Agent Chat", "agent")
            ],
            current
        ),
        section(
            "AUTOMATION",
            &[
                ("/forge", "Workflow Forge", "agent"),
                ("/workflows", "Workflows", "workflow")
            ],
            current
        ),
        section(
            "MANAGE",
            &[
                ("/integrations", "Integrations", "integration"),
                ("/mysql", "MySQL / XAMPP", "data"),
                ("/activity", "Activity Log", "activity"),
                ("/settings", "Settings", "settings")
            ],
            current
        )
    );
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="theme-color" content="#0b0d13"><title>{title} · StackPower</title><link rel="stylesheet" href="/style.css"></head><body><div class="app-shell"><aside class="sidebar"><div class="brand"><div class="brand-mark"><span></span><span></span><span></span></div><div><strong>stack<span>power</span></strong><small>YOUR WORK, CONNECTED</small></div></div><div class="workspace"><div class="workspace-logo">E</div><div><strong>ESP4328</strong><small>Demo workspace</small></div></div><div class="nav-scroll">{nav}</div><div class="side-bottom"><div class="demo-card"><div class="demo-icon">✦</div><strong>Exploring StackPower?</strong><p>You're in a safe demo workspace. Make yourself at home.</p><a href="/settings">About this demo →</a></div><div class="profile"><div class="avatar">SB</div><div><strong>Sara Ben Salah</strong><small>Workspace owner</small></div></div></div></aside><div class="main-wrap"><header class="topbar"><details class="mobile-menu"><summary aria-label="Open navigation">☰</summary><nav>{nav}</nav></details><div class="breadcrumb"><span>Workspace</span><span>›</span><strong>{title}</strong></div><div class="top-actions"><div class="top-demo"><span></span> DEMO MODE</div><div class="top-avatar">SB</div></div></header><main class="content"><div class="page-heading"><div><div class="eyebrow"><span class="eyebrow-dot"></span> ESP4328 WORKSPACE</div><h1>{title}</h1><p>{subtitle}</p></div></div>{body}<footer><span>© 2026 StackPower <span class="footer-divider">·</span> Built for better work.</span><span><span class="online-dot"></span> Demo workspace · v0.2.0</span></footer></main></div></div></body></html>"##
    )
}
fn badge(value: &str, tone: &str) -> String {
    format!("<span class='badge {tone}'>{}</span>", esc(value))
}
fn stats(icon_name: &str, color: &str, label: &str, n: usize, detail: &str, href: &str) -> String {
    format!("<a href='{href}' class='stat-card'><div class='stat-top'><span class='mini-icon {color}'>{}</span>↗</div><span class='stat-label'>{label}</span><div class='stat-number'>{n:02}</div><div class='stat-detail'><span></span>{detail}</div></a>",icon(icon_name))
}
fn quick(icon_name: &str, color: &str, title: &str, detail: &str, href: &str) -> String {
    format!("<a class='quick-card' href='{href}'><span class='mini-icon {color}'>{}</span><span><strong>{title}</strong><small>{detail}</small></span>↗</a>",icon(icon_name))
}
fn source_row(name: &str, category: &str, rows: usize, sensitivity: &str) -> String {
    format!("<tr><td><a class='file-cell' href='/data/source?name={}'><span class='file-icon {}'>{}</span><div><strong>{}</strong><small>{rows} rows / sections · {sensitivity}</small></div></a></td><td>{}</td><td><span class='status'><span></span> Available</span></td><td class='muted-cell'>Demo data</td><td>›</td></tr>",url(name),if name.ends_with(".xlsx"){"sheet"}else{"doc"},icon("file"),esc(name),badge(category,"gray"))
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
    format!("<div class='table-wrap'><table><thead><tr><th>NAME</th><th>CATEGORY</th><th>STATUS</th><th>UPDATED</th><th></th></tr></thead><tbody>{}</tbody></table></div>",source_table(state,q,limit))
}
fn timeline(state: &State, limit: usize) -> String {
    if state.events.is_empty() {
        return "<div class='empty'>No activity yet. Actions in this workspace will appear here.</div>".into();
    }
    let mut out = String::from("<div class='timeline'>");
    for e in state.events.iter().take(limit) {
        let _=write!(out,"<div class='timeline-item'><div class='timeline-icon purple'>{}</div><div><strong>{}</strong><p>{}</p><small>Demo activity</small></div></div>",icon("activity"),esc(&e.title),esc(&e.detail));
    }
    out += "</div>";
    out
}
pub fn dashboard(state: &State) -> String {
    let hero = r#"<section class="hero"><div class="hero-copy"><div class="hero-tag">✦ YOUR INTELLIGENT WORKSPACE</div><h2>Everything your company<br><span>knows, in one place.</span></h2><p>Turn your knowledge into clarity. Ask questions, find insights, and sketch your next workflow.</p><div class="hero-actions"><a class="button white" href="/agent">Ask StackPower →</a><a class="button hero-link" href="/forge">Explore workflows ↗</a></div></div><div class="hero-art" aria-hidden="true"><div class="orbit orbit-one"></div><div class="orbit orbit-two"></div><div class="orbit orbit-three"></div><div class="art-core"><div class="art-core-inner">✦</div></div><div class="art-node node-a">◇</div><div class="art-node node-b">▤</div><div class="art-node node-c">⌘</div><div class="art-spark spark-a">✦</div></div><div class="hero-index">01 / 03</div></section>"#;
    let cards = format!(
        "{}{}{}{}",
        stats(
            "memory",
            "purple",
            "Memory items",
            state.memory.len(),
            "Company knowledge",
            "/memory"
        ),
        stats(
            "data",
            "blue",
            "Data sources",
            DATASETS.len() + DOCS.len() + state.uploads.len(),
            "Files in your workspace",
            "/data"
        ),
        stats(
            "workflow",
            "orange",
            "Workflows",
            state.workflows.len(),
            "Ready to review",
            "/workflows"
        ),
        stats(
            "shield",
            "green",
            "Pending approvals",
            0,
            "You're all caught up",
            "/activity"
        )
    );
    let quicks = format!(
        "{}{}{}{}",
        quick(
            "agent",
            "purple",
            "Ask your agent",
            "Get answers from your data",
            "/agent"
        ),
        quick(
            "data",
            "blue",
            "Add a document",
            "Add to your Data Center",
            "/data/add"
        ),
        quick(
            "workflow",
            "orange",
            "Create a workflow",
            "Turn an idea into action",
            "/forge"
        ),
        quick(
            "integration",
            "green",
            "Connect Gmail",
            "Bring your tools together",
            "/integrations"
        )
    );
    let body=format!("{hero}<div class='section-title'><div><h2>Workspace overview</h2><p>A little snapshot of everything in your workspace.</p></div><span class='live-label'><span></span> DEMO MODE</span></div><div class='stat-grid'>{cards}</div><div class='dashboard-grid'><section class='panel'><div class='panel-head'><div><h2>Data sources</h2><p>Your company knowledge, all together.</p></div><a class='text-link' href='/data'>View all →</a></div>{}<a class='panel-footer' href='/data/add'>＋ Add a data source</a></section><section class='panel'><div class='panel-head'><div><h2>Recent activity</h2><p>What's been happening lately.</p></div><a class='text-link' href='/activity'>View all →</a></div>{}</section></div><div class='section-title'><div><h2>Quick actions</h2><p>Pick up right where you left off.</p></div></div><div class='quick-grid'>{quicks}</div>",table(state,"",5),timeline(state,4));
    layout(
        "Good morning, Sara",
        "Here's what's happening across your workspace today.",
        "/",
        &body,
    )
}
pub fn memory_list(state: &State, q: &str) -> String {
    let list=state.memory.iter().filter(|m|format!("{} {} {} {}",m.title,m.content,m.kind,m.tags).to_lowercase().contains(&q.to_lowercase())).map(|m|format!("<article class='memory-card'><div class='card-top'><span class='mini-icon purple'>{}</span>{}</div><div class='memory-type'>{}</div><h3>{}</h3><p>{}</p><div class='memory-bottom'><div>{}</div><a class='subtle-btn' href='/memory/edit?id={}'>Edit ↗</a></div></article>",icon("memory"),badge(&format!("{} priority",m.importance),"gray"),esc(&m.kind),esc(&m.title),esc(&m.content),m.tags.split(',').filter(|t|!t.trim().is_empty()).map(|t|badge(t.trim(),"gray")).collect::<String>(),m.id)).collect::<String>();
    let body=format!("<form class='toolbar' method='get'><div class='search-box'><input name='q' placeholder='Search company memory...' value='{}'></div><button class='button secondary'>Search</button><a class='button primary' href='/memory/new'>＋ Add memory</a></form><div class='memory-grid'>{}</div>",esc(q),if list.is_empty(){"<div class='empty'>No matching memory items.</div>"}else{&list});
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
        format!("<form action='/memory/delete' method='post'><input type='hidden' name='id' value='{}'><button class='button danger'>Delete memory</button></form>",m.id)
    } else {
        String::new()
    };
    let body=format!("<div class='panel form-panel'><form action='/memory/save' method='post'><input type='hidden' name='id' value='{}'><label>TITLE</label><input class='field' name='title' required maxlength='160' value='{}'><label>TYPE</label><select class='field' name='kind'>{types}</select><label>CONTENT</label><textarea class='field' name='content' required maxlength='4000'>{}</textarea><label>TAGS (COMMA SEPARATED)</label><input class='field' name='tags' value='{}'><label>IMPORTANCE</label><select class='field' name='importance'>{priorities}</select><div class='form-actions'><a href='/memory' class='button secondary'>Cancel</a><button class='button primary'>Save memory</button></div></form>{delete}</div>",m.id,esc(&m.title),esc(&m.content),esc(&m.tags));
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
pub fn data_list(state: &State, q: &str) -> String {
    let body=format!("<form class='toolbar'><div class='search-box'><input name='q' placeholder='Search your data sources...' value='{}'></div><button class='button secondary'>Search</button><a class='button primary' href='/data/add'>＋ Add source</a></form><div class='db-actions'><a class='button secondary' href='/processing'>✦ Open document processing →</a></div><a class='upload-zone' href='/data/add'><div class='upload-icon'>↑</div><div><strong>Add a text, Markdown or CSV source</strong><p>Upload or paste demo content to store it locally on the server. XLSX and PDF uploads are not yet supported.</p></div>↗</a><div class='section-title'><div><h2>Your data sources</h2><p>Click a source to explore its contents.</p></div></div><section class='panel'>{}</section>",esc(q),table(state,q,usize::MAX));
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
        r#"<div class="panel form-panel"><div class="notice">Demo only: content is stored unencrypted on this server. Do not use real or confidential data. Excel and PDF upload are not yet supported.</div><form action="/data/add" method="post"><label>FILE NAME (.txt, .md, .csv)</label><input class="field" name="name" required maxlength="100" placeholder="notes.md"><label>DOCUMENT CONTENT</label><textarea class="field" name="content" required maxlength="100000" placeholder="Paste document content here..."></textarea><div class="form-actions"><a class="button secondary" href="/data">Cancel</a><button class="button primary">Add source</button></div></form><div class="upload-separator">OR UPLOAD A FILE</div><form action="/data/add" method="post" enctype="multipart/form-data"><input type="file" name="file" accept=".txt,.md,.csv" required><div class="form-actions"><button class="button secondary">Upload source</button></div></form></div>"#,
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
        content += "<label>DETECTED COLUMNS</label><div class='source-chips'>";
        for col in d.columns {
            content += &format!("<span>{}</span>", esc(col));
        }
        content += "</div><label>SAMPLE ROWS</label><div class='sample-table'><table><thead><tr>";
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
            "<label>TEXT PREVIEW</label><div class='text-preview'>{}</div>",
            esc(text)
        );
    } else if let Some(u) = state.uploads.iter().find(|u| u.name == name) {
        summary = "Other · Locally stored text".into();
        content = format!(
            "<label>TEXT PREVIEW</label><div class='text-preview'>{}</div>",
            esc(&u.content)
        );
        delete=format!("<form action='/data/delete' method='post'><input type='hidden' name='id' value='{}'><button class='button danger'>Delete source</button></form>",u.id);
    } else {
        return None;
    }
    let body=format!("<div class='panel form-panel'><div class='source-detail-head'><span class='file-icon sheet'>{}</span><div><h3>{}</h3><p>{}</p></div></div>{content}<div class='form-actions'><a class='button secondary' href='/data'>← All sources</a></div>{delete}</div>",icon("file"),esc(name),esc(&summary));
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
        let _ = write!(cards,"<section class='panel database-card' id='{}'><div class='panel-head'><div><h2>{}</h2><p>{}</p></div>{}</div><div class='table-wrap'><table><thead><tr>{headers}</tr></thead><tbody>{rows}</tbody></table></div></section>",table.id,table.title,if table.id == "orders" { "Live rows joined with customers and products" } else { "Live rows from this table" },badge(&format!("{} shown · max 100",table.rows.len()),"purple"));
    }
    let body = format!("<div class='db-intro'><div><span class='mini-icon purple'>{}</span><h2>ESP4328 demo database</h2><p>Three related SQLite tables with fictional records. Values below are read live from the database; 1,000 millimes = 1 TND.</p><div class='db-actions'><a class='button primary' href='/agent?q={}'>Ask about unpaid orders →</a><a class='button secondary' href='/agent?q={}'>Calculate total sales</a></div></div><div class='db-relationship'><span>customers</span><b>1 → many</b><span>orders</span><b>many ← 1</b><span>products</span></div></div><div class='notice db-notice'>{}<span>Demo data only. Queries are fixed and read-only. The database is separate from the sample Excel files and the experimental Actix backend.</span></div><div class='database-grid'>{cards}</div>",icon("data"),url("database unpaid orders"),url("database total sales"),icon("shield"));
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
            let body = format!("<div class='worker-hero'><div><span class='worker-kicker'>✦ INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div><div class='worker-orb'>◇</div></div><div class='notice worker-alert'><span><strong>Worker offline or not configured.</strong> {} See the README to start it. Agent Chat works independently.</span></div>", esc(e));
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
            "queued" | "running" => &[("pause", "Ⅱ Pause"), ("stop", "■ Stop")],
            "pausing" => &[("stop", "■ Stop")],
            "paused" => &[
                ("resume", "▶ Resume"),
                ("stop", "■ Stop"),
                ("delete", "× Delete"),
            ],
            "stopped" | "failed" => &[("resume", "▶ Resume"), ("delete", "× Delete")],
            "completed" => &[("delete", "× Delete")],
            _ => &[],
        };
        let buttons = actions.iter().map(|(action, label)|format!("<form method='post' action='/processing/control'><input type='hidden' name='id' value='{}'><input type='hidden' name='action' value='{action}'><button class='button secondary' {}>{label}</button></form>",j.id,if *action=="delete"{"onclick=\"return confirm('Delete this job and its stored document?')\""}else{""})).collect::<String>();
        let logs = j
            .logs
            .iter()
            .map(|(time, msg)| {
                format!(
                    "<div class='worker-log'><time>{}</time><span>{}</span></div>",
                    esc(time),
                    esc(msg)
                )
            })
            .collect::<String>();
        let result = if j.category.is_empty() {
            String::new()
        } else {
            format!("<div class='worker-result'><span>SUGGESTED CATEGORY</span><strong>{}</strong><p>{}</p><small>AI suggestion · verify before use</small></div>",esc(&j.category),esc(&j.summary))
        };
        let preview = if j.preview.is_empty() {
            String::new()
        } else {
            format!("<details class='worker-detail' data-detail='preview-{}'><summary>View extracted content preview</summary><pre>{}</pre><small>Preview limited to the first four units / 12,000 characters.</small><br><a class='text-link' href='/processing/result?id={}&amp;unit=0'>View extracted units →</a></details>",j.id,esc(&j.preview),j.id)
        };
        let _=write!(cards,"<article class='panel worker-job'><div class='worker-job-head'><div class='worker-file-icon'>▤</div><div class='worker-job-title'><h3>{}</h3><p>DOCUMENT MISSION · JOB #{:03}</p></div>{}</div><div class='worker-progress-line'><strong>{}</strong><span>{} / {} steps · {}%</span></div><div class='worker-track' role='progressbar' aria-label='Job progress' aria-valuemin='0' aria-valuemax='100' aria-valuenow='{}'><span style='width:{}%'></span></div><div class='worker-actions'>{}</div>{}<details class='worker-detail' data-detail='logs-{}'><summary>Operation log <span>{} recent events</span></summary><div class='worker-logs'>{}</div><a class='text-link' href='/processing/logs?id={}'>View operation history →</a></details>{}</article>",esc(&j.name),j.id,badge(&j.status,tone),if j.status=="running"{"Processing document"}else{"Job progress"},j.done,j.total,percent,percent,percent,buttons,result,j.id,j.logs.len(),logs,j.id,preview);
    }
    if cards.is_empty() {
        cards = "<div class='panel worker-empty'><span>◇</span><h3>No jobs yet</h3><p>Choose a fictional document above to start your first background mission.</p></div>".into();
    }
    let status = if online {
        "Worker connected"
    } else {
        "Worker unavailable"
    };
    let body = format!(
        r#"<div class='worker-hero'><div><span class='worker-kicker'>✦ INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div><div class='worker-orb'>◇</div></div><div class='worker-stats' id='worker-stats'><div class='panel'><span>WORKER STATUS</span><strong><i></i> {status}</strong><small>Separate local process · models require setup</small></div><div class='panel'><span>IN PROGRESS</span><strong>{running:02}</strong><small>Queued or active jobs</small></div><div class='panel'><span>COMPLETED</span><strong>{completed:02}</strong><small>Ready for review</small></div></div><div class='worker-layout'><section><div class='worker-section-head'><div><h2>Processing activity</h2><p>Live progress and operation history.</p></div><span class='worker-live' id='worker-live'><i></i> LIVE · updates every 4s</span></div><div id='worker-job-list'>{cards}</div></section><aside><section class='panel worker-upload'><span class='mini-icon purple'>✦</span><h2>Start a new mission</h2><p>Choose a file and let the worker take it from here.</p><form action='/processing/upload' method='post' enctype='multipart/form-data'><label class='worker-file-label'>DOCUMENT FILE<input type='file' name='file' accept='.pdf,.png,.jpg,.jpeg,.xlsx,.csv,.txt,.md' required></label><small>PDF, image, XLSX, CSV, TXT or MD · up to 10 MiB</small><button class='button primary'>✦ Queue document</button></form></section><section class='panel worker-notes'><h3>How it works</h3><p><b>01</b> Read each page, sheet or text section.</p><p><b>02</b> Classify with the worker's configured model.</p><p><b>03</b> Review results and operation logs.</p><hr><small>Progress counts units plus classification. Pause and stop take effect after the current step. Classification sends an excerpt to the worker’s configured model (Groq is external). Files and results are stored unencrypted. Demo data only.</small><br><a href='/agent' class='text-link'>Continue to Agent Chat →</a></section></aside></div><script>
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
                "<div class='worker-log'><time>{}</time><span>{}</span></div>",
                esc(time),
                esc(msg)
            )
        })
        .collect::<String>();
    let body = format!("<section class='panel form-panel'><a class='text-link' href='/processing'>← Processing</a><h2>Operation history · {}</h2><p>Latest 500 events, newest first. Document content is not included in logs.</p><div class='worker-logs'>{}</div></section>",esc(name),items);
    layout(
        "Operation history",
        "A detailed view of this document mission.",
        "/processing",
        &body,
    )
}
pub fn processing_unit(id: u64, index: u32, label: &str, text: &str, has_next: bool) -> String {
    let previous = if index > 0 {
        format!("<a class='button secondary' href='/processing/result?id={id}&amp;unit={}'>← Previous unit</a>", index - 1)
    } else {
        String::new()
    };
    let next = if has_next {
        format!("<a class='button secondary' href='/processing/result?id={id}&amp;unit={}'>Next unit →</a>", index + 1)
    } else {
        String::new()
    };
    let body = format!("<section class='panel form-panel'><a class='text-link' href='/processing'>← Processing</a><h2>{}</h2><p>Extracted content · unit {}. AI reading can contain errors.</p><pre class='worker-output'>{}</pre><div class='form-actions'>{}{next}</div></section>", esc(label), index + 1, esc(text), previous);
    layout(
        "Extracted content",
        "Inspect one checkpointed document unit at a time.",
        "/processing",
        &body,
    )
}

pub fn agent(question: &str, db: &Database, client: &ModelClient, submitted: bool) -> String {
    let content = if question.trim().is_empty() {
        format!("<div class='chat-welcome'><div class='welcome-icon'>✦</div><h2>What can I help you find?</h2><p>Try the offline examples below, or submit a question. Database questions use local SQLite.</p><div class='suggestions'>{}</div></div>",["What was the total salary expense in November 2026?","Which products are low in stock?","Database: show unpaid orders","Database: what is total sales?","Database: list customers","Database: which products are low in stock?"].iter().map(|q|format!("<a href='/agent?q={}'>{} ↗</a>",url(q),esc(q))).collect::<String>())
    } else if let Some(result) = db.answer(question) {
        let (text, description, sources) = match result {
            Ok(a) => (
                a.text,
                a.query_description.to_string(),
                a.tables
                    .iter()
                    .map(|t| format!("<a href='/database#{}'>▤ SQLite: {}</a>", url(t), esc(t)))
                    .collect::<String>(),
            ),
            Err(error) => {
                eprintln!("SQLite demo query failed: {error}");
                ("La base SQLite est indisponible ; aucune réponse n'a été calculée. Veuillez vérifier le serveur.".into(), "Database query failed".into(), String::new())
            }
        };
        format!("<div class='message user'><div class='message-avatar'>SB</div><div class='message-content'><strong>You</strong><p>{}</p></div></div><div class='message assistant'><div class='message-avatar'>✦</div><div class='message-content'><strong>StackPower Agent</strong><p>{}</p><details><summary>View database query details</summary><div class='tool-list'><span>◉ {}</span></div></details><div class='source-chips'>{}</div></div></div>",esc(question),esc(&text),esc(&description),sources)
    } else if submitted && !client.is_offline() {
        let result = client.answer(question);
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
        format!("<div class='message user'><div class='message-avatar'>SB</div><div class='message-content'><strong>You</strong><p>{}</p></div></div><div class='message assistant'><div class='message-avatar'>✦</div><div class='message-content'><strong>StackPower Agent</strong><p>{}</p><small>{}</small></div></div>", esc(question), esc(&text), esc(&label))
    } else {
        let a = model::answer(question);
        format!("<div class='message user'><div class='message-avatar'>SB</div><div class='message-content'><strong>You</strong><p>{}</p></div></div><div class='message assistant'><div class='message-avatar'>✦</div><div class='message-content'><strong>StackPower Agent · Offline demo</strong><p>{}</p><details><summary>View {} simulated tool calls</summary><div class='tool-list'>{}</div></details><div class='source-chips'>{}</div></div></div>",esc(question),esc(&a.text),a.tools.len(),a.tools.iter().map(|t|format!("<span>✓ {}</span>",esc(t))).collect::<String>(),a.sources.iter().map(|s|format!("<a href='/data/source?name={}'>▤ {}</a>",url(s),esc(s))).collect::<String>())
    };
    let description = if client.is_offline() {
        "Offline demo assistant · Rule-based answers".to_string()
    } else {
        format!("{} model · External requests enabled", client.label())
    };
    let disclaimer = if client.is_offline() {
        "Demo answers are rule-based, not generated by AI. Always verify important information."
    } else {
        "Submitting a non-database question sends its text to the configured model service. No workspace data is attached. Model answers may be wrong; always verify them."
    };
    let body=format!("<div class='chat-layout'><section class='panel chat-panel'><div class='chat-heading'><span class='mini-icon purple'>✦</span><div><h2>StackPower Agent</h2><p><span class='online-dot'></span> {}</p></div>{}</div><div class='chat-body'>{content}</div><form class='chat-input' action='/agent' method='post'><input name='q' placeholder='Ask a question...' required maxlength='4000'>{}<button aria-label='Send message'>→</button></form><p class='chat-disclaimer'>{}</p></section><aside class='chat-aside'><div class='panel info-panel'><span class='mini-icon purple'>{}</span><h3>About answers</h3><p>Questions containing “database” use fixed read-only SQLite queries. Example links use the offline demo. Model requests do not search company files, uploads, memory or MySQL. Ask “read my inbox” with your local token, or request “send email to … subject: … message: …” for approval.</p><a class='text-link' href='/database'>Explore database →</a></div></aside></div>",esc(&description),badge("DEMO","purple"),if communications::enabled(){"<input class='chat-token' type='password' name='access_token' placeholder='Local token for Gmail' autocomplete='off'>"}else{""},esc(disclaimer),icon("shield"));
    layout(
        "Agent Chat",
        "Ask questions across your company knowledge.",
        "/agent",
        &body,
    )
}
pub fn forge(prompt: &str) -> String {
    let draft = if prompt.trim().is_empty() {
        "<div class='draft-empty'><div class='welcome-icon'>⌘</div><h3>Your workflow will appear here</h3><p>Describe what you want to do and we'll map out a starting point for you.</p></div>".into()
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
        let step_html=steps.iter().enumerate().map(|(i,step)|format!("<label class='step check-step'><input type='checkbox' name='step' value='{step}' checked><span>{}</span><div><strong>{step}</strong><small>{}</small></div></label>",i+1,if *step=="human.approve"{"Approval required"}else if *step=="email.draft"{"Draft only, never sent"}else{"Simulated during dry run"})).collect::<String>();
        format!("<div class='panel-head'><div><h2>Workflow draft</h2><p>Review your workflow before saving.</p></div>{}</div><form action='/workflows/save' method='post'><input type='hidden' name='description' value='{}'><label>WORKFLOW NAME</label><input class='field' name='name' value='{}' required><label>TRIGGER</label><select class='field' name='trigger'><option>Manual</option><option>Schedule (not enabled)</option><option>Webhook (not enabled)</option></select><label>STEPS (UNCHECK TO REMOVE)</label><div class='steps'>{step_html}</div><button class='button primary full'>✓ Save workflow</button></form>",badge("Draft","amber"),esc(prompt),esc(&title))
    };
    let body=format!("<div class='forge-layout'><section class='panel forge-panel'><span class='mini-icon purple'>✦</span><h2>What would you like to automate?</h2><p>Describe a process in your own words. We'll create a safe, editable starting point.</p><form action='/forge'><label>DESCRIBE YOUR WORKFLOW</label><textarea name='q' required placeholder='Every month, calculate total salaries by department, create a French report, and ask Sara for approval before emailing it.'>{}</textarea><div class='forge-tip'>✦ Be specific about the data, the result, and any approval needed.</div><button class='button primary'>✦ Generate workflow draft</button></form><div class='notice'>{}<span><strong>You're always in control.</strong> Drafts are rule-based and never execute arbitrary code or send emails.</span></div></section><section class='panel draft-panel'>{draft}</section></div>",esc(prompt),icon("shield"));
    layout(
        "Workflow Forge",
        "Turn an idea into a reusable workflow.",
        "/forge",
        &body,
    )
}
pub fn workflow_list(state: &State, q: &str) -> String {
    let rows=state.workflows.iter().filter(|w|w.name.to_lowercase().contains(&q.to_lowercase())).map(|w|format!("<div class='workflow-card'><span class='mini-icon purple'>{}</span><div class='workflow-info'><div><h3>{}</h3>{}</div><p>{}</p><small>◷ {} · Last dry run: {} · {} steps</small></div><a class='button secondary' href='/workflows/run?id={}'>▷ Dry run</a><form method='post' action='/workflows/duplicate'><input type='hidden' name='id' value='{}'><button class='icon-btn' title='Duplicate' aria-label='Duplicate'>⧉</button></form><form method='post' action='/workflows/archive'><input type='hidden' name='id' value='{}'><button class='icon-btn' title='Archive or restore' aria-label='Archive or restore'>▣</button></form></div>",icon("workflow"),esc(&w.name),badge(&w.status,if w.status=="Active"{"green"}else{"amber"}),esc(&w.description),esc(&w.trigger),esc(&w.last_run),w.steps.len(),w.id,w.id,w.id)).collect::<String>();
    let body=format!("<form class='toolbar'><div class='search-box'><input name='q' placeholder='Search workflows...' value='{}'></div><button class='button secondary'>Search</button><a class='button primary' href='/forge'>＋ Create workflow</a></form><div class='workflow-list'>{}</div>",esc(q),if rows.is_empty(){"<div class='empty'>No workflows found.</div>"}else{&rows});
    layout(
        "Workflows",
        "Manage and review your company workflows.",
        "/workflows",
        &body,
    )
}
pub fn workflow_run(w: &Workflow) -> String {
    let result = model::answer(&format!("{} {}", w.name, w.description));
    let steps=w.steps.iter().enumerate().map(|(i,s)|format!("<div class='step'><span>{}</span><div><strong>{}</strong><small>Simulated only</small></div></div>",i+1,esc(s))).collect::<String>();
    let body=format!("<div class='panel form-panel'><div class='notice'>{}<span>This is a simulated preview. No workflow tools were executed, records changed, or emails sent.</span></div><label>WORKFLOW</label><h2>{}</h2><label>PLANNED STEPS</label><div class='steps'>{steps}</div><label>EXAMPLE RESPONSE</label><div class='text-preview'>{}</div><div class='form-actions'><a class='button secondary' href='/workflows'>← Back to workflows</a><form action='/workflows/run' method='post'><input type='hidden' name='id' value='{}'><button class='button primary'>Record dry run</button></form></div></div>",icon("shield"),esc(&w.name),esc(&result.text),w.id);
    layout(
        "Workflow dry run",
        "Review the simulated result before recording it.",
        "/workflows",
        &body,
    )
}
pub fn integrations(_state: &State, connected_notice: bool) -> String {
    let gmail = if communications::enabled() {
        r#"<section class='panel comm-card'><div class='comm-head'><span class='mini-icon purple'>✉</span><div><h2>Gmail</h2><p>Connect with Google OAuth. Inbox access and sending need your local token.</p></div><span class='badge green'>Local mode</span></div><div class='comm-grid'><form method='post' action='/gmail/connect'><label>LOCAL ACCESS TOKEN</label><input class='field' type='password' name='access_token' autocomplete='off' required><button class='button secondary'>Connect Google account</button></form><form method='post' action='/gmail/inbox'><label>LOCAL ACCESS TOKEN</label><input class='field' type='password' name='access_token' autocomplete='off' required><button class='button secondary'>Read latest inbox</button></form><form method='post' action='/gmail/disconnect'><label>LOCAL ACCESS TOKEN</label><input class='field' type='password' name='access_token' autocomplete='off' required><button class='button danger'>Disconnect locally</button></form></div><p class='comm-note'>Reads up to five inbox messages. Email content is not sent to the AI model. See the README for OAuth setup and permissions.</p><a class='button primary' href='/gmail/compose'>Compose email →</a></section>"#
    } else {
        "<section class='panel comm-card'><div class='comm-head'><span class='mini-icon purple'>✉</span><div><h2>Gmail</h2><p>Connect Gmail, read your inbox, and prepare an email for approval.</p></div><span class='badge'>Disabled</span></div><p class='comm-note'>Real Gmail access is disabled. Configure local-only communications and Google OAuth in the README. The app does not use the Gmail account connected to this Arena conversation.</p></section>"
    };
    let business = if communications::enabled() {
        "<a class='button secondary' href='/whatsapp/business'>Prepare Business API message →</a>"
    } else {
        "<p class='comm-note'>Optional Business API sending requires local-only setup and explicit approval. See README.</p>"
    };
    let notice = if connected_notice {
        "<div class='notice'><span>Google authorization completed. You can now read your inbox with the local access token.</span></div>"
    } else {
        ""
    };
    let body = format!(
        r#"<div class='integrations'>{notice}<div class='notice'><span><strong>Review before sending.</strong> Gmail and Business API sends require separate approval and must be enabled on the server. Workflows never send messages.</span></div>{gmail}<section class='panel comm-card'><div class='comm-head'><span class='mini-icon green'>◉</span><div><h2>WhatsApp</h2><p>Try your personal WhatsApp, or use the official Business API.</p></div><span class='badge green'>Manual option</span></div><form method='post' action='/whatsapp/personal'><div class='comm-grid'><div><label>PHONE NUMBER WITH COUNTRY CODE</label><input class='field' name='to' inputmode='numeric' placeholder='216...' required maxlength='15'></div><div><label>MESSAGE</label><textarea class='field' name='body' required maxlength='4096' placeholder='Write your message...'></textarea></div></div><p class='comm-note'>We prepare a link; WhatsApp opens separately and you choose whether to send.</p><button class='button primary'>Preview WhatsApp link</button></form><div class='comm-separator'></div>{business}</section><section class='panel integration-card'><span class='mini-icon blue'>▤</span><div><div class='integration-title'><h2>MySQL / MariaDB</h2><span class='badge'>Optional</span></div><p>Test a local XAMPP connection and inspect allowlisted schema metadata.</p></div><a class='button secondary' href='/mysql'>Configure connection</a></section></div>"#
    );
    layout(
        "Integrations",
        "Bring your communication tools together.",
        "/integrations",
        &body,
    )
}
fn token_input() -> &'static str {
    "<label>LOCAL ACCESS TOKEN</label><input class='field' type='password' name='access_token' autocomplete='off' required>"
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
    let body = format!("<section class='panel form-panel'><div class='notice'><span>{} {}</span></div><form method='post' action='/gmail/preview'>{}<label>TO</label><input class='field' type='email' name='to' maxlength='254' required placeholder='recipient@example.com' value='{}'><label>SUBJECT</label><input class='field' name='subject' maxlength='200' value='{}' required><label>MESSAGE</label><textarea class='field' name='body' maxlength='10000' required>{}</textarea><div class='form-actions'><a class='button secondary' href='/integrations'>Cancel</a><button class='button primary'>Review email →</button></div></form></section>",esc(intro),esc(status),token_input(),esc(&to),esc(&subject),esc(&message));
    layout(
        "Compose email",
        "A human must approve every real send.",
        "/integrations",
        &body,
    )
}
pub fn business_compose() -> String {
    let body = format!("<section class='panel form-panel'><div class='notice'><span>Official WhatsApp Business Cloud API sends free-form text only within the recipient’s customer-service window. Obtain consent. No incoming messages, templates, or delivery status are implemented.</span></div><form method='post' action='/whatsapp/preview'>{}<label>PHONE NUMBER WITH COUNTRY CODE (DIGITS ONLY)</label><input class='field' name='to' inputmode='numeric' maxlength='15' required><label>MESSAGE</label><textarea class='field' name='body' maxlength='4096' required></textarea><div class='form-actions'><a class='button secondary' href='/integrations'>Cancel</a><button class='button primary'>Review message →</button></div></form><p class='comm-note'>Business API sending is {}. Set server-side credentials and the explicit sending flag; see README.</p></section>", token_input(),if communications::whatsapp_enabled(){"enabled"}else{"disabled"});
    layout(
        "WhatsApp Business",
        "Prepare a business message for approval.",
        "/integrations",
        &body,
    )
}
pub fn oauth_link(url: &str) -> String {
    let body=format!("<section class='panel form-panel'><h2>Continue to Google</h2><p>Google will ask for Gmail read and send permissions. Only connect an account you control. The local OAuth token is stored unencrypted on this machine.</p><div class='form-actions'><a class='button secondary' href='/integrations'>Cancel</a><a class='button primary' href='{}' rel='noreferrer'>Continue to Google →</a></div></section>",esc(url));
    layout(
        "Connect Gmail",
        "Authorize a local Google connection.",
        "/integrations",
        &body,
    )
}
pub fn personal_result(link: &str, to: &str, text: &str) -> String {
    let body=format!("<section class='panel form-panel'><div class='notice'><span>Nothing has been sent. The link opens WhatsApp, where you decide whether to send.</span></div><label>TO</label><p>{}</p><label>MESSAGE</label><div class='text-preview'>{}</div><div class='form-actions'><a class='button secondary' href='/integrations'>Back</a><a class='button primary' href='{}' target='_blank' rel='noopener noreferrer'>Open WhatsApp ↗</a></div></section>",esc(to),esc(text),esc(link));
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
    let subj = subject
        .map(|s| format!("<label>SUBJECT</label><p>{}</p>", esc(s)))
        .unwrap_or_default();
    let content=format!("<section class='panel form-panel'><div class='notice'><span><strong>Not sent yet.</strong> Review the recipient and message carefully. This action sends a real message after approval.</span></div><label>CHANNEL</label><p>{}</p><label>TO</label><p>{}</p>{subj}<label>MESSAGE</label><div class='text-preview'>{}</div><form action='/communications/approve' method='post'><input type='hidden' name='nonce' value='{}'>{}<p class='comm-check'><label><input type='checkbox' name='approved' value='yes' required> I approve sending this exact message.</label></p><div class='form-actions'><a class='button secondary' href='/integrations'>Cancel</a><button class='button primary'>Approve &amp; send</button></div></form><small>Approval expires after five minutes and can be used once. If delivery is uncertain, check the provider before retrying.</small></section>",esc(kind),esc(to),esc(body),esc(nonce),token_input());
    layout(
        "Review and approve",
        "A separate approval is required for real sending.",
        "/integrations",
        &content,
    )
}
pub fn inbox_page(messages: &[Mail], from_agent: bool) -> String {
    let items=messages.iter().map(|m|format!("<article class='panel comm-mail'><div class='comm-mail-top'><strong>{}</strong><small>{}</small></div><h3>{}</h3><pre>{}</pre></article>",esc(&m.from),esc(&m.date),esc(&m.subject),esc(&m.body))).collect::<String>();
    let empty = if items.is_empty() {
        "<div class='panel worker-empty'><h3>No messages in the inbox.</h3></div>"
    } else {
        ""
    };
    let body=format!("<div class='notice'><span>Latest five inbox messages, with up to 4,000 characters of inline plain text each. Attachments are not opened or downloaded separately. Nothing is sent to the AI model.</span></div><div class='comm-inbox'>{items}{empty}</div><div class='form-actions'><a class='button secondary' href='{}'>← Back</a></div>",if from_agent{"/agent"}else{"/integrations"});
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
    layout("Communications", "Action completed.", "/integrations", &format!("<section class='panel form-panel'><div class='notice'><span>{}</span></div><a class='button secondary' href='/integrations'>Back to integrations</a></section>",esc(text)))
}

pub fn mysql_setup(enabled: bool, token_configured: bool) -> String {
    let status = if enabled && token_configured {
        badge("Ready to test", "green")
    } else {
        badge("Disabled", "gray")
    };
    let form = if enabled && token_configured {
        "<form action='/mysql/test' method='post'><label>LOCAL ACCESS TOKEN</label><input class='field' type='password' name='access_token' minlength='24' maxlength='1024' autocomplete='off' required><div class='form-actions'><button class='button primary'>Test connection &amp; inspect schema</button></div></form>"
    } else {
        "<p class='mysql-help'>MySQL is disabled. Configure the server locally and restart it to enable a connection test.</p>"
    };
    let body=format!("<div class='integrations'><div class='notice'>{}<span><strong>First step: schema discovery only.</strong> No company rows are read, no data is changed, and the agent cannot query this connection yet. Only explicitly allowlisted table names are inspected.</span></div><section class='panel mysql-panel'><div class='mysql-head'><span class='mini-icon blue'>{}</span><div><h2>MySQL / MariaDB</h2><p>Compatible connection path for a local XAMPP database.</p></div>{status}</div><div class='mysql-steps'><div><b>01</b><span><strong>Start XAMPP</strong><small>Use a test database and a non-root, SELECT-only account.</small></span></div><div><b>02</b><span><strong>Configure locally</strong><small>Set the database connection, table allowlist and access token in server environment variables.</small></span></div><div><b>03</b><span><strong>Inspect the schema</strong><small>Use the local token below; credentials never enter this page.</small></span></div></div>{form}<div class='mysql-help'>See the README for setup, TLS and XAMPP instructions. The hosted preview cannot reach XAMPP running on your computer through 127.0.0.1.</div></section></div>",icon("shield"),icon("data"));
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
            let content=if columns.is_empty(){"<div class='empty'>Connected, but no allowed columns were visible. Check the table names and account permissions.</div>".to_string()}else{format!("<div class='table-wrap'><table><thead><tr><th>TABLE</th><th>COLUMN</th><th>TYPE</th><th>NULLABLE</th></tr></thead><tbody>{columns}</tbody></table></div>")};
            format!("<div class='integrations'><div class='notice'>{}<span>Connection succeeded. Only schema metadata is shown; no table rows were read.</span></div><section class='panel mysql-panel'><div class='mysql-head'><span class='mini-icon green'>{}</span><div><h2>Connection successful</h2><p>Database: {} · {} column(s){} </p></div>{}</div>{content}<div class='form-actions'><a class='button secondary' href='/mysql'>Back to connection</a></div></section></div>",icon("shield"),icon("data"),esc(&meta.database),meta.columns.len(),if meta.truncated{" · first 200 only"}else{""},badge("Connected", "green"))
        },
        Err(message) => format!("<div class='panel form-panel'><div class='notice'><span><strong>Connection test failed.</strong> {}</span></div><p class='mysql-help'>No credentials or detailed server errors are shown. Check your local configuration and consult the README.</p><div class='form-actions'><a class='button secondary' href='/mysql'>Back to connection</a></div></div>",esc(message)),
    };
    layout(
        "MySQL connection test",
        "Inspecting allowlisted schema metadata.",
        "/mysql",
        &body,
    )
}

pub fn activity(state: &State) -> String {
    let body=format!("<section class='panel activity-full'><div class='panel-head'><div><h2>Workspace activity</h2><p>Actions taken in this demo workspace.</p></div>{}</div>{}</section>",badge(&format!("{} events",state.events.len()),"gray"),timeline(state,usize::MAX));
    layout(
        "Activity Log",
        "A timeline of activity in your workspace.",
        "/activity",
        &body,
    )
}
pub fn settings(client: &ModelClient) -> String {
    let body = format!(
        r#"<div class="settings-grid"><section class="panel settings-card"><h2>Workspace details</h2><p>Information about your demo company.</p><label>WORKSPACE NAME</label><input class="field" value="ESP4328" readonly><label>LOCATION</label><input class="field" value="Tunis, Tunisia" readonly><label>DEFAULT CURRENCY</label><input class="field" value="TND" readonly></section><section class="panel settings-card"><h2>Demo environment</h2><p>The Rust-rendered preview stores workspace changes and the SQLite demo database unencrypted on the server. Database queries are read-only; workflow runs are simulated. Gmail sending is separately opt-in and approval-gated. Do not upload sensitive information.</p><div class="setting-row"><span><strong>Demo mode</strong><small>Safe simulated actions</small></span><span class="badge green">Enabled</span></div><div class="setting-row"><span><strong>AI provider</strong><small>Configured on the server</small></span><span class="badge">{}</span></div><div class="setting-row"><span><strong>Real email sending</strong><small>Separate server opt-in and approval required</small></span><span class="badge">{}</span></div><form action="/settings/reset" method="post"><button class="button danger" onclick="return confirm('Reset workspace data? The SQLite database will not be reset.')">Reset workspace data</button></form></section></div>"#,
        esc(client.label()),
        if communications::email_enabled() {
            "Enabled"
        } else {
            "Disabled"
        }
    );
    layout(
        "Settings",
        "Manage your demo workspace preferences.",
        "/settings",
        &body,
    )
}
pub fn error_page(message: &str) -> String {
    layout("Something went wrong","Please review the message below.","",&format!("<div class='panel form-panel'><p>{}</p><div class='form-actions'><a class='button secondary' href='/'>Back to dashboard</a></div></div>",esc(message)))
}
#[cfg(test)]
mod tests {
    use super::*;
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

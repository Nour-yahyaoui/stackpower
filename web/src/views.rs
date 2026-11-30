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
    let active = if current == path {
        "bg-cyan-300/10 text-cyan-200 border-cyan-300/20"
    } else {
        "border-transparent text-slate-400 hover:bg-white/5 hover:text-slate-100"
    };
    let selected = if current == path {
        "aria-current='page'"
    } else {
        ""
    };
    format!("<a href='{path}' {selected} title='{name}' class='flex min-h-10 items-center gap-3 rounded-lg border px-3 text-sm font-medium transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 {active}'>{}<span class='md:hidden xl:inline'>{name}</span></a>", icon(ico))
}
fn section(label: &str, links: &[(&str, &str, &str)], current: &str) -> String {
    let items = links
        .iter()
        .map(|(p, n, i)| nav_link(p, n, i, current))
        .collect::<String>();
    format!("<div class='space-y-1'><p class='px-3 pb-2 pt-5 text-[10px] font-semibold uppercase tracking-[0.18em] text-slate-400 md:hidden xl:block'>{label}</p>{items}</div>")
}
pub fn layout(title: &str, subtitle: &str, current: &str, body: &str) -> String {
    let nav = format!(
        "{}{}{}",
        section(
            "Workspace",
            &[
                ("/", "Home", "dashboard"),
                ("/agent", "Agent", "agent"),
                ("/workflows", "Missions", "workflow"),
                ("/forge", "Workflow forge", "workflow"),
                ("/processing", "Document worker", "file")
            ],
            current
        ),
        section(
            "Resources",
            &[
                ("/data", "Knowledge", "memory"),
                ("/memory", "Memory", "memory"),
                ("/database", "Database", "data"),
                ("/integrations", "Tools & integrations", "integration"),
                ("/mysql", "MySQL / XAMPP", "data")
            ],
            current
        ),
        section(
            "Workspace",
            &[
                ("/activity", "History", "activity"),
                ("/settings", "Settings", "settings")
            ],
            current
        )
    );
    let email_status = if communications::email_enabled() {
        "Send enabled · approval required"
    } else {
        "Sending disabled"
    };
    let heading = if current == "/" {
        String::new()
    } else {
        format!("<div class='mb-7'><div class='mb-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-cyan-200/80'>ESP4328 / workspace</div><h1 class='text-2xl font-semibold tracking-tight text-slate-100 sm:text-3xl'>{}</h1><p class='mt-2 text-sm text-slate-400'>{}</p></div>", esc(title), esc(subtitle))
    };
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="theme-color" content="#070a10"><title>{} · StackPower</title><link rel="stylesheet" href="/style.css"></head><body class="min-h-screen bg-[#070A10] font-sans text-sm text-slate-200 antialiased"><a href="#main-content" class="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-lg focus:bg-cyan-200 focus:px-4 focus:py-2 focus:text-slate-950">Skip to content</a><div class="min-h-screen md:flex"><aside class="hidden shrink-0 flex-col border-r border-white/10 bg-[#090d14] md:fixed md:inset-y-0 md:flex md:w-20 xl:w-60"><div class="flex h-20 items-center gap-3 border-b border-white/10 px-5"><div class="grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-300/10 text-lg text-cyan-200">✳</div><div class="hidden xl:block"><strong class="block text-sm tracking-tight text-white">stackpower<span class="text-cyan-200">.</span></strong><span class="text-[10px] uppercase tracking-[0.16em] text-slate-400">Mission control</span></div></div><div class="min-h-0 flex-1 overflow-y-auto px-3 pb-4"><div class="hidden items-center gap-3 rounded-xl border border-white/10 bg-white/[0.03] p-3 xl:mt-5 xl:flex"><span class="grid h-9 w-9 place-items-center rounded-lg bg-slate-700 text-xs font-bold text-white">E</span><span><strong class="block text-xs text-slate-100">ESP4328</strong><small class="text-xs text-slate-400">Demo workspace</small></span></div><nav aria-label="Main navigation">{nav}</nav></div><div class="hidden border-t border-white/10 p-4 xl:block"><p class="text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400">Permissions</p><p class="mt-3 flex items-center gap-2 text-xs text-slate-300"><span class="h-1.5 w-1.5 rounded-full bg-amber-400"></span> Email: {email_status}</p><a class="mt-3 inline-block text-xs text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300" href="/integrations">Manage integrations ↗</a></div></aside><div class="min-w-0 flex-1 md:ml-20 xl:ml-60"><header class="sticky top-0 z-30 flex h-16 items-center justify-between gap-3 border-b border-white/10 bg-[#090d14]/95 px-4 backdrop-blur-xl sm:px-7 lg:px-9"><div class="flex min-w-0 items-center gap-3"><details class="relative md:hidden"><summary class="grid h-10 w-10 cursor-pointer list-none place-items-center rounded-lg border border-white/10 text-slate-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300" aria-label="Open navigation">☰</summary><nav aria-label="Mobile navigation" class="absolute left-0 top-12 max-h-[75vh] w-64 overflow-y-auto rounded-xl border border-white/10 bg-[#101720] p-3 shadow-2xl">{nav}</nav></details><div class="flex min-w-0 items-center gap-2 text-xs"><span class="hidden text-slate-400 sm:inline">ESP4328</span><span class="hidden text-slate-600 sm:inline">/</span><span class="truncate font-medium text-slate-200">{}</span></div></div><div class="flex items-center gap-3"><span class="hidden items-center gap-2 rounded-full border border-white/10 px-3 py-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400 sm:flex"><span class="h-1.5 w-1.5 rounded-full bg-amber-400"></span> Demo environment</span><a href="/settings" aria-label="Workspace settings" class="grid h-9 w-9 place-items-center rounded-full border border-white/10 bg-white/5 text-xs font-semibold text-slate-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300">SB</a></div></header><main id="main-content" class="mx-auto max-w-[1700px] px-4 pb-8 pt-7 sm:px-7 lg:px-9 [&_h2]:font-semibold [&_h2]:text-slate-100 [&_h3]:font-semibold [&_h3]:text-slate-100 [&_p]:leading-relaxed [&_label]:text-xs [&_label]:font-semibold [&_label]:tracking-wide [&_label]:text-slate-400 [&_pre]:whitespace-pre-wrap [&_pre]:break-words [&_summary]:cursor-pointer [&_summary:focus-visible]:outline [&_summary:focus-visible]:outline-2 [&_summary:focus-visible]:outline-cyan-300">{heading}{body}<footer class="mt-12 flex flex-wrap justify-between gap-2 border-t border-white/10 pt-5 text-xs text-slate-400"><span>StackPower · ESP4328 demo workspace</span><span>Built for thoughtful work · v0.2.0</span></footer></main></div></div></body></html>"##,
        esc(title),
        esc(title)
    )
}
fn badge(value: &str, tone: &str) -> String {
    let color = match tone {
        "green" => "border-emerald-400/20 bg-emerald-400/10 text-emerald-300",
        "amber" => "border-amber-400/20 bg-amber-400/10 text-amber-300",
        "purple" => "border-cyan-300/20 bg-cyan-300/10 text-cyan-200",
        _ => "border-white/10 bg-white/5 text-slate-300",
    };
    format!("<span class='inline-flex items-center rounded-full border px-2.5 py-1 text-[10px] font-semibold {color}'>{}</span>", esc(value))
}
// On narrow screens the same telemetry is available in an accessible disclosure.
fn observability(label: &str, content: &str) -> String {
    format!("<details class='rounded-xl border border-white/10 bg-white/[0.025] p-4 xl:hidden'><summary class='text-sm font-semibold text-slate-200'>View {label} observability</summary><div class='mt-4 space-y-4'>{content}</div></details><aside aria-label='{label} observability' class='hidden space-y-4 xl:block'>{content}</aside>")
}
fn source_row(name: &str, category: &str, rows: usize, sensitivity: &str) -> String {
    format!("<tr><td><a class='flex min-w-[200px] items-center gap-3 text-slate-200 hover:text-cyan-200 [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400' href='/data/source?name={}'><span class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200'>{}</span><div><strong>{}</strong><small>{rows} rows / sections · {sensitivity}</small></div></a></td><td>{}</td><td><span class='text-xs text-emerald-300'><span></span> Available</span></td><td class='text-slate-400'>Demo data</td><td>›</td></tr>",url(name),icon("file"),esc(name),badge(category,"gray"))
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
    format!("<div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300'><table><thead><tr><th>NAME</th><th>CATEGORY</th><th>STATUS</th><th>UPDATED</th><th></th></tr></thead><tbody>{}</tbody></table></div>",source_table(state,q,limit))
}
fn timeline(state: &State, limit: usize) -> String {
    if state.events.is_empty() {
        return "<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400'>No activity yet. Actions in this workspace will appear here.</div>".into();
    }
    let mut out = String::from("<div class='space-y-0'>");
    for e in state.events.iter().take(limit) {
        let _=write!(out,"<div class='flex gap-3 border-b border-white/5 py-4 first:pt-0 last:border-0 [&_strong]:text-xs [&_strong]:text-slate-200 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:text-[10px] [&_small]:text-slate-400'><div class='grid h-8 w-8 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200'>{}</div><div><strong>{}</strong><p>{}</p><small>Demo activity</small></div></div>",icon("activity"),esc(&e.title),esc(&e.detail));
    }
    out += "</div>";
    out
}
pub fn dashboard(state: &State) -> String {
    let workflows = if state.workflows.is_empty() {
        "<div class='px-5 py-8 text-sm text-slate-400'>No saved workflows yet. <a href='/forge' class='text-cyan-200 underline'>Create a draft</a> to get started.</div>".to_string()
    } else {
        state.workflows.iter().take(3).map(|w| format!("<a href='/workflows/run?id={}' class='group flex items-center gap-3 border-t border-white/5 px-5 py-4 transition hover:bg-white/[0.03] focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300'><span class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200'>{}</span><span class='min-w-0 flex-1'><strong class='block truncate text-sm font-medium text-slate-200'>{}</strong><small class='mt-1 block text-xs text-slate-400'>{} · {} steps · Last dry run: {}</small></span><span class='hidden rounded-full border border-white/10 px-2 py-1 text-[10px] text-slate-400 sm:inline'>SIMULATED</span><span class='text-slate-400 group-hover:text-cyan-200'>↗</span></a>",w.id,icon("workflow"),esc(&w.name),esc(&w.trigger),w.steps.len(),esc(&w.last_run))).collect::<String>()
    };
    let quick = [("Research", "What is the customer refund policy?"), ("Analyze", "Database: show unpaid orders"), ("Automate", ""), ("Build", ""), ("Monitor", "")].iter().map(|(label,q)| {
        let href = match *label { "Automate" | "Build" => "/forge".to_string(), "Monitor" => "/processing".to_string(), _ => format!("/agent?q={}",url(q)) };
        format!("<a href='{href}' class='rounded-lg border border-white/10 bg-white/[0.03] px-3 py-2 text-xs font-medium text-slate-300 transition hover:border-cyan-200/30 hover:text-cyan-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300'>{label} <span aria-hidden='true' class='ml-1 text-slate-400'>↗</span></a>")
    }).collect::<String>();
    let observability = observability(
        "Workspace",
        &format!(
            r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex items-center justify-between'><h2 class='text-sm'>Workspace status</h2><span class='text-[10px] uppercase tracking-widest text-slate-400'>Overview</span></div><div class='mt-5 space-y-4'><div class='flex justify-between text-xs'><span class='text-slate-400'>Agent</span><span class='text-emerald-300'>● Ready</span></div><div class='flex justify-between text-xs'><span class='text-slate-400'>Workflow execution</span><span class='text-amber-300'>Simulated</span></div><div class='flex justify-between text-xs'><span class='text-slate-400'>Live run telemetry</span><span class='text-slate-300'>Not available</span></div><div class='flex justify-between text-xs'><span class='text-slate-400'>Pending approvals</span><span class='text-slate-300'>Not tracked</span></div></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Workspace resources</p><div class='mt-4 grid grid-cols-2 gap-2'><a href='/data' class='rounded-xl border border-white/10 bg-white/[0.03] p-3 hover:border-white/20'><strong class='block text-xl font-semibold text-slate-100'>{:02}</strong><span class='mt-1 block text-xs text-slate-400'>Data sources</span></a><a href='/memory' class='rounded-xl border border-white/10 bg-white/[0.03] p-3 hover:border-white/20'><strong class='block text-xl font-semibold text-slate-100'>{:02}</strong><span class='mt-1 block text-xs text-slate-400'>Memory items</span></a></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex items-center gap-2 text-cyan-200'>{}<h2 class='text-sm'>Human in the loop</h2></div><p class='mt-3 text-xs text-slate-400'>Real messages require explicit approval. Workflow runs are previews and do not execute actions.</p><a href='/integrations' class='mt-4 inline-block text-xs font-medium text-cyan-200 hover:underline'>Review permissions ↗</a></section>"#,
            DATASETS.len() + DOCS.len() + state.uploads.len(),
            state.memory.len(),
            icon("shield")
        ),
    );
    let body = format!(
        r#"<div class='grid gap-6 xl:grid-cols-[minmax(0,1fr)_288px]'><div class='min-w-0 space-y-6'><div class='flex flex-wrap items-end justify-between gap-4'><div><div class='mb-3 flex items-center gap-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-cyan-200'><span class='h-1.5 w-1.5 rounded-full bg-cyan-200'></span> Your workspace, in focus</div><h1 class='text-3xl font-semibold tracking-tight text-white sm:text-4xl'>Mission control<span class='text-cyan-200'>.</span></h1><p class='mt-2 text-sm text-slate-400'>A clearer view of your work, with you in control.</p></div><span class='rounded-full border border-white/10 bg-white/[0.03] px-3 py-1.5 text-xs text-slate-400'>ESP4328 <span class='mx-1 text-slate-600'>/</span> Tunis, Tunisia</span></div>
<section class='relative overflow-hidden rounded-2xl border border-white/10 bg-[#101720] p-5 shadow-[0_20px_60px_rgba(0,0,0,0.16)] sm:p-7'><div class='flex flex-wrap items-center justify-between gap-3'><span class='text-[10px] font-semibold uppercase tracking-[0.19em] text-cyan-200'>✳ &nbsp; StackPower agent</span><span class='inline-flex items-center gap-2 rounded-full border border-emerald-300/20 bg-emerald-300/5 px-2.5 py-1 text-[10px] font-medium text-emerald-300'><span class='h-1.5 w-1.5 rounded-full bg-emerald-300'></span> Ready for a question</span></div><h2 class='mt-8 text-2xl font-semibold tracking-tight text-white sm:text-[28px]'>What would you like to work on?</h2><p class='mt-2 max-w-2xl text-sm text-slate-400'>Ask a question, explore your demo data, or sketch a workflow. You stay in charge of every consequential action.</p><form action='/agent' method='post' class='mt-6 rounded-xl border border-white/10 bg-[#080d14] p-2 focus-within:border-cyan-200/40'><label for='home-prompt' class='sr-only'>Ask the agent a question</label><textarea id='home-prompt' name='q' required maxlength='4000' rows='2' placeholder='Ask a question about your workspace...' class='w-full resize-y bg-transparent px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-200'></textarea>{}<div class='flex flex-wrap items-center justify-between gap-3 border-t border-white/5 px-2 pt-3'><span class='text-xs text-slate-400'>Questions use your configured agent mode</span><button class='inline-flex items-center gap-2 rounded-lg bg-cyan-200 px-4 py-2.5 text-xs font-semibold text-slate-950 transition hover:bg-cyan-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-200'>Ask agent <span aria-hidden='true'>↗</span></button></div></form><div class='mt-5 flex flex-wrap items-center gap-2'><span class='mr-1 text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-400'>Quick start</span>{quick}</div></section>
<section class='flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Active missions</p><h2 class='mt-1 text-base'>Follow document jobs</h2><p class='mt-1 text-xs text-slate-400'>Document worker progress is available on its own screen. Other mission execution is not yet supported.</p></div><a href='/processing' class='rounded-lg border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-semibold text-slate-200 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300'>Open processing ↗</a></section>
<div class='grid gap-6 lg:grid-cols-[1.2fr_1fr]'><section class='overflow-hidden rounded-2xl border border-white/10 bg-white/[0.025]'><div class='flex items-center justify-between gap-3 px-5 py-5'><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Your workspace</p><h2 class='mt-1 text-base'>Saved workflows</h2></div><a href='/workflows' class='text-xs font-medium text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300'>View all ↗</a></div>{workflows}</section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex items-center justify-between'><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Workspace log</p><h2 class='mt-1 text-base'>Recent activity</h2></div><a href='/activity' class='text-xs font-medium text-cyan-200 hover:underline'>View history ↗</a></div><div class='mt-5'>{}</div></section></div>
<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex flex-wrap items-center justify-between gap-2'><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Available assistant</p><h2 class='mt-1 text-base'>Your agent</h2></div><a href='/agent' class='text-xs font-medium text-cyan-200 hover:underline'>Open agent ↗</a></div><div class='mt-5 flex flex-wrap items-center gap-4 rounded-xl border border-white/10 bg-[#0c121b] p-4'><div class='grid h-11 w-11 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-200/10 text-lg text-cyan-200'>✳</div><div class='min-w-0 flex-1'><strong class='block text-sm text-slate-100'>StackPower Agent</strong><span class='mt-1 block text-xs text-slate-400'>Answers questions · explores demo data · drafts workflows</span></div><span class='text-xs text-emerald-300'>● Available</span></div></section></div>
{observability}</div>"#,
        if communications::enabled() {
            "<label for='home-token' class='sr-only'>Local token for Gmail</label><input id='home-token' type='password' name='access_token' autocomplete='off' placeholder='Local token for Gmail' class='mb-2 w-full rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-sm text-slate-100'>"
        } else {
            ""
        },
        timeline(state, 3)
    );
    layout("Mission control", "", "/", &body)
}
pub fn memory_list(state: &State, q: &str) -> String {
    let list=state.memory.iter().filter(|m|format!("{} {} {} {}",m.title,m.content,m.kind,m.tags).to_lowercase().contains(&q.to_lowercase())).map(|m|format!("<article class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h3]:mt-3 [&_h3]:text-base [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><div class='flex justify-between gap-2'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>{}</span>{}</div><div class='mt-5 text-[10px] font-semibold uppercase tracking-widest text-slate-400'>{}</div><h3>{}</h3><p>{}</p><div class='mt-5 flex flex-wrap items-center justify-between gap-3'><div>{}</div><a class='text-xs font-semibold text-cyan-200 hover:underline' href='/memory/edit?id={}'>Edit ↗</a></div></article>",icon("memory"),badge(&format!("{} priority",m.importance),"gray"),esc(&m.kind),esc(&m.title),esc(&m.content),m.tags.split(',').filter(|t|!t.trim().is_empty()).map(|t|badge(t.trim(),"gray")).collect::<String>(),m.id)).collect::<String>();
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3' method='get'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300'><input name='q' aria-label='Search company memory...' placeholder='Search company memory...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/memory/new'>＋ Add memory</a></form><div class='grid gap-4 sm:grid-cols-2 xl:grid-cols-3'>{}</div>",esc(q),if list.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400'>No matching memory items.</div>"}else{&list});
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
        format!("<form action='/memory/delete' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20'>Delete memory</button></form>",m.id)
    } else {
        String::new()
    };
    let body=format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><form action='/memory/save' method='post'><input type='hidden' name='id' value='{}'><label>TITLE</label><input aria-label='TITLE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='title' required maxlength='160' value='{}'><label>TYPE</label><select aria-label='TYPE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='kind'>{types}</select><label>CONTENT</label><textarea aria-label='CONTENT' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='content' required maxlength='4000'>{}</textarea><label>TAGS (COMMA SEPARATED)</label><input aria-label='TAGS (COMMA SEPARATED)' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='tags' value='{}'><label>IMPORTANCE</label><select aria-label='IMPORTANCE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='importance'>{priorities}</select><div class='mt-5 flex flex-wrap items-center gap-3'><a href='/memory' class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Save memory</button></div></form>{delete}</div>",m.id,esc(&m.title),esc(&m.content),esc(&m.tags));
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
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300'><input name='q' aria-label='Search your data sources...' placeholder='Search your data sources...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/data/add'>＋ Add source</a></form><div class='my-4 flex flex-wrap gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/processing'>✦ Open document processing →</a></div><a class='mb-5 flex items-center gap-4 rounded-2xl border border-dashed border-white/15 bg-white/[0.025] p-6 text-slate-200 hover:border-cyan-200/30 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400' href='/data/add'><div class='grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-cyan-200/10 text-cyan-200'>↑</div><div><strong>Add a text, Markdown or CSV source</strong><p>Upload or paste demo content to store it locally on the server. XLSX and PDF uploads are not yet supported.</p></div>↗</a><div class='mb-4 mt-8 flex flex-wrap items-center justify-between gap-3 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><div><h2>Your data sources</h2><p>Click a source to explore its contents.</p></div></div><section class='rounded-2xl border border-white/10 bg-white/[0.025]'>{}</section>",esc(q),table(state,q,usize::MAX));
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
        r#"<div class="rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7"><div class="mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300">Demo only: content is stored unencrypted on this server. Do not use real or confidential data. Excel and PDF upload are not yet supported.</div><form action="/data/add" method="post"><label>FILE NAME (.txt, .md, .csv)</label><input aria-label='FILE NAME (.txt, .md, .csv)' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50" name="name" required maxlength="100" placeholder="notes.md"><label>DOCUMENT CONTENT</label><textarea aria-label='DOCUMENT CONTENT' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50" name="content" required maxlength="100000" placeholder="Paste document content here..."></textarea><div class="mt-5 flex flex-wrap items-center gap-3"><a class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10" href="/data">Cancel</a><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100">Add source</button></div></form><div class="my-6 border-t border-white/10 pt-6 text-xs font-semibold tracking-wider text-slate-400">OR UPLOAD A FILE</div><form action="/data/add" method="post" enctype="multipart/form-data"><input type="file" name="file" aria-label="Upload a text, Markdown or CSV file" accept=".txt,.md,.csv" required><div class="mt-5 flex flex-wrap items-center gap-3"><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10">Upload source</button></div></form></div>"#,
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
        content += "<label>DETECTED COLUMNS</label><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs'>";
        for col in d.columns {
            content += &format!("<span>{}</span>", esc(col));
        }
        content += "</div><label>SAMPLE ROWS</label><div class='my-4 overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:border-b [&_th]:border-white/10 [&_th]:p-3 [&_td]:border-b [&_td]:border-white/5 [&_td]:p-3'><table><thead><tr>";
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
            "<label>TEXT PREVIEW</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300'>{}</div>",
            esc(text)
        );
    } else if let Some(u) = state.uploads.iter().find(|u| u.name == name) {
        summary = "Other · Locally stored text".into();
        content = format!(
            "<label>TEXT PREVIEW</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300'>{}</div>",
            esc(&u.content)
        );
        delete=format!("<form action='/data/delete' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20'>Delete source</button></form>",u.id);
    } else {
        return None;
    }
    let body=format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-6 flex gap-3 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/5 text-cyan-200'>{}</span><div><h3>{}</h3><p>{}</p></div></div>{content}<div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/data'>← All sources</a></div>{delete}</div>",icon("file"),esc(name),esc(&summary));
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
        let _ = write!(cards,"<section class='rounded-2xl border border-white/10 bg-white/[0.025] overflow-hidden' id='{}'><div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><div><h2>{}</h2><p>{}</p></div>{}</div><div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300'><table><thead><tr>{headers}</tr></thead><tbody>{rows}</tbody></table></div></section>",table.id,table.title,if table.id == "orders" { "Live rows joined with customers and products" } else { "Live rows from this table" },badge(&format!("{} shown · max 100",table.rows.len()),"purple"));
    }
    let body = format!("<div class='grid gap-6 rounded-2xl border border-white/10 bg-[#101720] p-6 lg:grid-cols-2 [&_h2]:mt-4 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><div><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>{}</span><h2>ESP4328 demo database</h2><p>Three related SQLite tables with fictional records. Values below are read live from the database; 1,000 millimes = 1 TND.</p><div class='my-4 flex flex-wrap gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/agent?q={}'>Ask about unpaid orders →</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/agent?q={}'>Calculate total sales</a></div></div><div class='flex flex-wrap items-center gap-3 rounded-xl bg-black/20 p-4 font-mono text-xs text-slate-300 [&_b]:text-slate-400'><span>customers</span><b>1 → many</b><span>orders</span><b>many ← 1</b><span>products</span></div></div><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 mt-5'>{}<span>Demo data only. Queries are fixed and read-only. The database is separate from the sample Excel files and the experimental Actix backend.</span></div><div class='space-y-5'>{cards}</div>",icon("data"),url("database unpaid orders"),url("database total sales"),icon("shield"));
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
            let body = format!("<div class='flex items-center justify-between gap-4 rounded-2xl border border-white/10 bg-[#101720] p-6 [&_h2]:mt-3 [&_h2]:text-2xl [&_p]:mt-2 [&_p]:max-w-xl [&_p]:text-sm [&_p]:text-slate-400'><div><span class='text-[10px] font-semibold uppercase tracking-[0.16em] text-cyan-200'>✦ INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div><div class='hidden text-5xl text-cyan-200/30 sm:block'>◇</div></div><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300 mt-5'><span><strong>Worker offline or not configured.</strong> {} See the README to start it. Agent Chat works independently.</span></div>", esc(e));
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
        let buttons = actions.iter().map(|(action, label)|format!("<form method='post' action='/processing/control'><input type='hidden' name='id' value='{}'><input type='hidden' name='action' value='{action}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' {}>{label}</button></form>",j.id,if *action=="delete"{"onclick=\"return confirm('Delete this job and its stored document?')\""}else{""})).collect::<String>();
        let logs = j
            .logs
            .iter()
            .map(|(time, msg)| {
                format!(
                    "<div class='flex flex-wrap gap-3 border-b border-white/5 py-2 font-mono text-xs text-slate-400 [&_time]:text-slate-400'><time>{}</time><span>{}</span></div>",
                    esc(time),
                    esc(msg)
                )
            })
            .collect::<String>();
        let result = if j.category.is_empty() {
            String::new()
        } else {
            format!("<div class='mt-5 rounded-xl border border-white/10 bg-black/20 p-4 [&_span]:block [&_span]:text-[10px] [&_span]:tracking-widest [&_span]:text-slate-400 [&_strong]:mt-2 [&_strong]:block [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 [&_small]:text-xs [&_small]:text-amber-300'><span>SUGGESTED CATEGORY</span><strong>{}</strong><p>{}</p><small>AI suggestion · verify before use</small></div>",esc(&j.category),esc(&j.summary))
        };
        let preview = if j.preview.is_empty() {
            String::new()
        } else {
            format!("<details class='mt-4 rounded-lg border border-white/10 p-4 text-xs text-slate-300 [&_pre]:mt-3 [&_pre]:max-h-80 [&_pre]:overflow-auto [&_pre]:text-slate-400 [&_small]:text-slate-400' data-detail='preview-{}'><summary>View extracted content preview</summary><pre>{}</pre><small>Preview limited to the first four units / 12,000 characters.</small><br><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/processing/result?id={}&amp;unit=0'>View extracted units →</a></details>",j.id,esc(&j.preview),j.id)
        };
        let _=write!(cards,"<article class='rounded-2xl border border-white/10 bg-white/[0.025] mb-4 p-5'><div class='flex items-center gap-3'><div class='grid h-10 w-10 shrink-0 place-items-center rounded-lg bg-white/5 text-cyan-200'>▤</div><div class='min-w-0 flex-1 [&_p]:mt-1 [&_p]:font-mono [&_p]:text-[10px] [&_p]:text-slate-400'><h3>{}</h3><p>DOCUMENT MISSION · JOB #{:03}</p></div>{}</div><div class='mt-5 flex flex-wrap justify-between gap-2 text-xs text-slate-400 [&_strong]:text-slate-200'><strong>{}</strong><span>{} / {} steps · {}%</span></div><div class='mt-3 h-1.5 overflow-hidden rounded-full bg-white/10 [&_span]:block [&_span]:h-full [&_span]:rounded-full [&_span]:bg-cyan-200' role='progressbar' aria-label='Job progress' aria-valuemin='0' aria-valuemax='100' aria-valuenow='{}'><span style='width:{}%'></span></div><div class='mt-4 flex flex-wrap gap-2'>{}</div>{}<details class='mt-4 rounded-lg border border-white/10 p-4 text-xs text-slate-300 [&_pre]:mt-3 [&_pre]:max-h-80 [&_pre]:overflow-auto [&_pre]:text-slate-400 [&_small]:text-slate-400' data-detail='logs-{}'><summary>Operation log <span>{} recent events</span></summary><div class='my-4 max-h-80 overflow-auto rounded-lg bg-black/20 p-3'>{}</div><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/processing/logs?id={}'>View operation history →</a></details>{}</article>",esc(&j.name),j.id,badge(&j.status,tone),if j.status=="running"{"Processing document"}else{"Job progress"},j.done,j.total,percent,percent,percent,buttons,result,j.id,j.logs.len(),logs,j.id,preview);
    }
    if cards.is_empty() {
        cards = "<div class='rounded-2xl border border-white/10 bg-white/[0.025] p-8 text-center [&_h3]:mt-3 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><span>◇</span><h3>No jobs yet</h3><p>Choose a fictional document above to start your first background mission.</p></div>".into();
    }
    let status = if online {
        "Worker connected"
    } else {
        "Worker unavailable"
    };
    let body = format!(
        r#"<div class='flex items-center justify-between gap-4 rounded-2xl border border-white/10 bg-[#101720] p-6 [&_h2]:mt-3 [&_h2]:text-2xl [&_p]:mt-2 [&_p]:max-w-xl [&_p]:text-sm [&_p]:text-slate-400'><div><span class='text-[10px] font-semibold uppercase tracking-[0.16em] text-cyan-200'>✦ INDEPENDENT DOCUMENT WORKER</span><h2>Make room for the work that matters.</h2><p>Read, classify and track documents in the background. Your agent stays ready while the worker runs separately.</p></div><div class='hidden text-5xl text-cyan-200/30 sm:block'>◇</div></div><div class='my-5 grid gap-4 sm:grid-cols-3 [&>div]:p-5 [&_span]:block [&_span]:text-[10px] [&_span]:font-semibold [&_span]:tracking-widest [&_span]:text-slate-400 [&_strong]:mt-3 [&_strong]:block [&_strong]:text-lg [&_small]:mt-2 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400' id='worker-stats'><div class='rounded-2xl border border-white/10 bg-white/[0.025]'><span>WORKER STATUS</span><strong><i></i> {status}</strong><small>Separate local process · models require setup</small></div><div class='rounded-2xl border border-white/10 bg-white/[0.025]'><span>IN PROGRESS</span><strong>{running:02}</strong><small>Queued or active jobs</small></div><div class='rounded-2xl border border-white/10 bg-white/[0.025]'><span>COMPLETED</span><strong>{completed:02}</strong><small>Ready for review</small></div></div><div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_300px] [&_aside]:space-y-4'><section><div class='mb-4 flex flex-wrap justify-between gap-3 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><div><h2>Processing activity</h2><p>Live progress and operation history.</p></div><span class='text-[10px] font-semibold uppercase tracking-wider text-emerald-300' id='worker-live' aria-live='polite'><i></i> LIVE · updates every 4s</span></div><div id='worker-job-list'>{cards}</div></section><aside><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h2]:mt-4 [&_p]:mt-2 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:my-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>✦</span><h2>Start a new mission</h2><p>Choose a file and let the worker take it from here.</p><form action='/processing/upload' method='post' enctype='multipart/form-data'><label class='mt-5 block [&_input]:mt-3 [&_input]:block [&_input]:w-full [&_input]:text-xs'>DOCUMENT FILE<input type='file' name='file' accept='.pdf,.png,.jpg,.jpeg,.xlsx,.csv,.txt,.md' required></label><small>PDF, image, XLSX, CSV, TXT or MD · up to 10 MiB</small><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>✦ Queue document</button></form></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_p]:mt-3 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:text-xs [&_small]:text-slate-400 [&_hr]:my-4 [&_hr]:border-white/10'><h3>How it works</h3><p><b>01</b> Read each page, sheet or text section.</p><p><b>02</b> Classify with the worker's configured model.</p><p><b>03</b> Review results and operation logs.</p><hr><small>Progress counts units plus classification. Pause and stop take effect after the current step. Classification sends an excerpt to the worker’s configured model (Groq is external). Files and results are stored unencrypted. Demo data only.</small><br><a href='/agent' class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300'>Continue to Agent Chat →</a></section></aside></div><script>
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
                "<div class='flex flex-wrap gap-3 border-b border-white/5 py-2 font-mono text-xs text-slate-400 [&_time]:text-slate-400'><time>{}</time><span>{}</span></div>",
                esc(time),
                esc(msg)
            )
        })
        .collect::<String>();
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/processing'>← Processing</a><h2>Operation history · {}</h2><p>Latest 500 events, newest first. Document content is not included in logs.</p><div class='my-4 max-h-80 overflow-auto rounded-lg bg-black/20 p-3'>{}</div></section>",esc(name),items);
    layout(
        "Operation history",
        "A detailed view of this document mission.",
        "/processing",
        &body,
    )
}
pub fn processing_unit(id: u64, index: u32, label: &str, text: &str, has_next: bool) -> String {
    let previous = if index > 0 {
        format!("<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/processing/result?id={id}&amp;unit={}'>← Previous unit</a>", index - 1)
    } else {
        String::new()
    };
    let next = if has_next {
        format!("<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/processing/result?id={id}&amp;unit={}'>Next unit →</a>", index + 1)
    } else {
        String::new()
    };
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/processing'>← Processing</a><h2>{}</h2><p>Extracted content · unit {}. AI reading can contain errors.</p><pre class='my-5 max-h-[60vh] overflow-auto rounded-xl bg-black/20 p-4 font-mono text-xs text-slate-300'>{}</pre><div class='mt-5 flex flex-wrap items-center gap-3'>{}{next}</div></section>", esc(label), index + 1, esc(text), previous);
    layout(
        "Extracted content",
        "Inspect one checkpointed document unit at a time.",
        "/processing",
        &body,
    )
}

pub fn agent(question: &str, db: &Database, client: &ModelClient, submitted: bool) -> String {
    let content = if question.trim().is_empty() {
        format!("<div class='mx-auto max-w-2xl py-8 text-center [&_h2]:mt-4 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><div class='mx-auto grid h-12 w-12 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-200/10 text-xl text-cyan-200'>✦</div><h2>What can I help you find?</h2><p>Try the offline examples below, or submit a question. Database questions use local SQLite.</p><div class='mt-6 grid gap-2 text-left sm:grid-cols-2 [&_a]:rounded-xl [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/[0.03] [&_a]:p-4 [&_a]:text-xs [&_a]:text-slate-300 [&_a:hover]:border-cyan-200/30 [&_a:focus-visible]:outline [&_a:focus-visible]:outline-2 [&_a:focus-visible]:outline-cyan-300'>{}</div></div>",["What was the total salary expense in November 2026?","Which products are low in stock?","Database: show unpaid orders","Database: what is total sales?","Database: list customers","Database: which products are low in stock?"].iter().map(|q|format!("<a href='/agent?q={}'>{} ↗</a>",url(q),esc(q))).collect::<String>())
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
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>✦</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>StackPower Agent</strong><p>{}</p><details><summary>View database query details</summary><div class='mt-3 flex flex-col gap-2 font-mono text-xs text-slate-400'><span>◉ {}</span></div></details><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs'>{}</div></div></div>",esc(question),esc(&text),esc(&description),sources)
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
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>✦</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>StackPower Agent</strong><p>{}</p><small>{}</small></div></div>", esc(question), esc(&text), esc(&label))
    } else {
        let a = model::answer(question);
        format!("<div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>SB</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>You</strong><p>{}</p></div></div><div class='mb-5 flex gap-3'><div class='grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-white/10 bg-cyan-200/5 text-xs text-cyan-200'>✦</div><div class='min-w-0 flex-1 rounded-xl border border-white/10 bg-white/[0.03] p-4 [&_strong]:text-xs [&_p]:mt-2 [&_p]:whitespace-pre-wrap [&_p]:text-sm [&_p]:leading-7 [&_p]:text-slate-300 [&_small]:mt-3 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 [&_details]:mt-4 [&_summary]:text-xs [&_summary]:text-cyan-200'><strong>StackPower Agent · Offline demo</strong><p>{}</p><details><summary>View {} simulated tool calls</summary><div class='mt-3 flex flex-col gap-2 font-mono text-xs text-slate-400'>{}</div></details><div class='mt-3 flex flex-wrap gap-2 [&_a]:rounded-lg [&_a]:border [&_a]:border-white/10 [&_a]:bg-white/5 [&_a]:px-3 [&_a]:py-2 [&_a]:text-xs [&_a]:text-cyan-200 [&_span]:rounded-lg [&_span]:bg-white/5 [&_span]:px-3 [&_span]:py-2 [&_span]:text-xs'>{}</div></div></div>",esc(question),esc(&a.text),a.tools.len(),a.tools.iter().map(|t|format!("<span>✓ {}</span>",esc(t))).collect::<String>(),a.sources.iter().map(|s|format!("<a href='/data/source?name={}'>▤ {}</a>",url(s),esc(s))).collect::<String>())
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
    let state_label = if question.trim().is_empty() {
        "Idle · ready for input"
    } else {
        "Response shown"
    };
    let observability = observability(
        "Agent",
        &format!(
            r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex items-center justify-between'><h2 class='text-sm'>Observability</h2><span class='text-[10px] uppercase tracking-widest text-slate-400'>Session</span></div><div class='mt-5 space-y-4 text-xs'><div class='flex justify-between gap-3'><span class='text-slate-400'>Agent status</span><span class='text-slate-200'>{state_label}</span></div><div class='flex justify-between gap-3'><span class='text-slate-400'>Owner</span><span class='text-slate-200'>Sara Ben Salah</span></div><div class='flex justify-between gap-3'><span class='text-slate-400'>Tokens / cost / latency</span><span class='text-slate-300'>Not tracked</span></div><div class='flex justify-between gap-3'><span class='text-slate-400'>Live plan</span><span class='text-slate-300'>Not available</span></div></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><div class='flex items-center gap-2 text-cyan-200'>{}<h2 class='text-sm'>Permissions &amp; sources</h2></div><p class='mt-3 text-xs text-slate-400'>Database questions use fixed read-only SQLite queries. Example tool calls are simulated; sources appear with the answer when available.</p><p class='mt-3 text-xs text-slate-400'>Ask “read my inbox” with your local token, or request “send email to … subject: … message: …” for review. Real sends require approval.</p><a class='mt-3 inline-block text-xs font-semibold text-cyan-200 hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/database'>Explore database →</a></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><h2 class='text-sm'>Need a plan?</h2><p class='mt-2 text-xs text-slate-400'>Create an editable workflow draft, then inspect a simulated dry run.</p><a href='/forge' class='mt-4 inline-block text-xs font-medium text-cyan-200 hover:underline'>Open workflow forge ↗</a></section>"#,
            icon("shield")
        ),
    );
    let body = format!(
        r#"<div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_300px]'><section class='min-w-0 overflow-hidden rounded-2xl border border-white/10 bg-white/[0.025]'><header class='flex flex-wrap items-center justify-between gap-4 border-b border-white/10 px-5 py-5 sm:px-6'><div class='flex items-center gap-3'><span class='grid h-11 w-11 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-200/10 text-lg text-cyan-200'>✳</span><div><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Agent workspace</p><h2 class='mt-1 text-base'>StackPower Agent</h2><p class='mt-1 text-xs text-slate-400'>{}</p></div></div><span class='inline-flex items-center gap-2 rounded-full border border-emerald-300/20 bg-emerald-300/5 px-3 py-1.5 text-xs text-emerald-300'><span class='h-1.5 w-1.5 rounded-full bg-emerald-300 motion-safe:animate-pulse'></span>{state_label}</span></header><div class='min-h-[300px] p-5 sm:p-6'>{content}</div><div class='border-t border-white/10 p-4 sm:p-5'><form class='flex flex-wrap gap-2 rounded-xl border border-white/10 bg-[#080d14] p-2 focus-within:border-cyan-200/40 [&_input]:min-w-[160px] [&_input]:flex-1 [&_input]:bg-transparent [&_input]:px-3 [&_input]:py-2 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300 [&_button]:rounded-lg [&_button]:bg-cyan-200 [&_button]:px-4 [&_button]:py-2 [&_button]:text-xs [&_button]:font-semibold [&_button]:text-slate-950 [&_button:focus-visible]:outline [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-cyan-300' action='/agent' method='post'><label for='agent-prompt' class='sr-only'>Ask the agent a question</label><input id='agent-prompt' name='q' placeholder='Ask a question...' required maxlength='4000'>{}<button aria-label='Send message'>Send <span aria-hidden='true'>↗</span></button></form><p class='mt-3 text-xs text-slate-400'>{}</p></div></section>{observability}</div>"#,
        esc(&description),
        if communications::enabled() {
            "<input class='border-l border-white/10' type='password' name='access_token' aria-label='Local token for Gmail' placeholder='Local token for Gmail' autocomplete='off'>"
        } else {
            ""
        },
        esc(disclaimer)
    );
    layout(
        "Agent Chat",
        "Ask questions across your company knowledge.",
        "/agent",
        &body,
    )
}
pub fn forge(prompt: &str) -> String {
    let draft = if prompt.trim().is_empty() {
        "<div class='grid min-h-80 content-center text-center [&_h3]:mt-4 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><div class='mx-auto grid h-12 w-12 place-items-center rounded-xl border border-cyan-200/20 bg-cyan-200/10 text-xl text-cyan-200'>⌘</div><h3>Your workflow will appear here</h3><p>Describe what you want to do and we'll map out a starting point for you.</p></div>".into()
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
        let step_html=steps.iter().enumerate().map(|(i,step)|format!("<label class='flex items-start gap-3 rounded-xl border border-white/10 bg-white/[0.025] p-3 [&_span]:grid [&_span]:h-7 [&_span]:w-7 [&_span]:shrink-0 [&_span]:place-items-center [&_span]:rounded-lg [&_span]:bg-cyan-200/10 [&_span]:text-xs [&_span]:text-cyan-200 [&_strong]:block [&_strong]:font-mono [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400 cursor-pointer'><input type='checkbox' name='step' value='{step}' checked><span>{}</span><div><strong>{step}</strong><small>{}</small></div></label>",i+1,if *step=="human.approve"{"Approval required"}else if *step=="email.draft"{"Draft only, never sent"}else{"Simulated during dry run"})).collect::<String>();
        format!("<div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><div><h2>Workflow draft</h2><p>Review your workflow before saving.</p></div>{}</div><form action='/workflows/save' method='post'><input type='hidden' name='description' value='{}'><label>WORKFLOW NAME</label><input aria-label='WORKFLOW NAME' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='name' value='{}' required><label>TRIGGER</label><select aria-label='TRIGGER' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='trigger'><option>Manual</option><option>Schedule (not enabled)</option><option>Webhook (not enabled)</option></select><label>STEPS (UNCHECK TO REMOVE)</label><div class='my-4 space-y-2'>{step_html}</div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100 w-full'>✓ Save workflow</button></form>",badge("Draft","amber"),esc(prompt),esc(&title))
    };
    let body=format!("<div class='grid gap-5 xl:grid-cols-2'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-6 [&_h2]:mt-5 [&_h2]:text-xl [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400 [&_textarea]:mt-3 [&_textarea]:min-h-40 [&_textarea]:w-full [&_textarea]:rounded-xl [&_textarea]:border [&_textarea]:border-white/10 [&_textarea]:bg-[#080d14] [&_textarea]:p-4 [&_textarea]:text-sm [&_textarea]:text-slate-100 [&_textarea:focus]:outline [&_textarea:focus]:outline-2 [&_textarea:focus]:outline-cyan-300 [&_form]:mt-6'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>✦</span><h2>What would you like to automate?</h2><p>Describe a process in your own words. We'll create a safe, editable starting point.</p><form action='/forge'><label>DESCRIBE YOUR WORKFLOW</label><textarea aria-label='DESCRIBE YOUR WORKFLOW' name='q' required placeholder='Every month, calculate total salaries by department, create a French report, and ask Sara for approval before emailing it.'>{}</textarea><div class='my-4 text-xs text-slate-400'>✦ Be specific about the data, the result, and any approval needed.</div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>✦ Generate workflow draft</button></form><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'>{}<span><strong>You're always in control.</strong> Drafts are rule-based and never execute arbitrary code or send emails.</span></div></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-6'>{draft}</section></div>",esc(prompt),icon("shield"));
    layout(
        "Workflow Forge",
        "Turn an idea into a reusable workflow.",
        "/forge",
        &body,
    )
}
pub fn workflow_list(state: &State, q: &str) -> String {
    let rows=state.workflows.iter().filter(|w|w.name.to_lowercase().contains(&q.to_lowercase())).map(|w|format!("<div class='flex flex-wrap items-center gap-3 rounded-xl border border-white/10 bg-white/[0.025] p-4'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>{}</span><div class='min-w-[180px] flex-1 [&_div]:flex [&_div]:flex-wrap [&_div]:items-center [&_div]:gap-2 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400 [&_small]:mt-2 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400'><div><h3>{}</h3>{}</div><p>{}</p><small>◷ {} · Last dry run: {} · {} steps</small></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/workflows/run?id={}'>▷ Dry run</a><form method='post' action='/workflows/duplicate'><input type='hidden' name='id' value='{}'><button class='grid h-9 w-9 place-items-center rounded-lg border border-white/10 text-slate-300 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' title='Duplicate' aria-label='Duplicate'>⧉</button></form><form method='post' action='/workflows/archive'><input type='hidden' name='id' value='{}'><button class='grid h-9 w-9 place-items-center rounded-lg border border-white/10 text-slate-300 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' title='Archive or restore' aria-label='Archive or restore'>▣</button></form></div>",icon("workflow"),esc(&w.name),badge(&w.status,if w.status=="Active"{"green"}else{"amber"}),esc(&w.description),esc(&w.trigger),esc(&w.last_run),w.steps.len(),w.id,w.id,w.id)).collect::<String>();
    let body=format!("<form class='mb-5 flex flex-wrap items-center gap-3'><div class='min-w-[180px] flex-1 [&_input]:w-full [&_input]:rounded-lg [&_input]:border [&_input]:border-white/10 [&_input]:bg-[#101720] [&_input]:px-4 [&_input]:py-3 [&_input]:text-sm [&_input]:text-slate-100 [&_input:focus-visible]:outline [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-cyan-300'><input name='q' aria-label='Search workflows...' placeholder='Search workflows...' value='{}'></div><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Search</button><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/forge'>＋ Create workflow</a></form><div class='space-y-3'>{}</div>",esc(q),if rows.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400'>No workflows found.</div>"}else{&rows});
    layout(
        "Workflows",
        "Manage and review your company workflows.",
        "/workflows",
        &body,
    )
}
pub fn workflow_run(w: &Workflow) -> String {
    let result = model::answer(&format!("{} {}", w.name, w.description));
    let steps=w.steps.iter().enumerate().map(|(i,s)|format!("<li class='relative flex gap-4 pb-6 last:pb-0'><span class='z-10 grid h-8 w-8 shrink-0 place-items-center rounded-full border border-white/15 bg-[#121a24] font-mono text-xs text-slate-400'>{:02}</span><div class='min-w-0 pt-1'><strong class='block break-all font-mono text-xs text-slate-200'>{}</strong><span class='mt-1 block text-xs text-slate-400'>Planned · simulated only</span></div></li>",i+1,esc(s))).collect::<String>();
    let observability = observability(
        "Mission",
        &format!(
            r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><h2 class='text-sm'>Mission observability</h2><div class='mt-5 space-y-4 text-xs'><div class='flex justify-between'><span class='text-slate-400'>State</span><span class='text-amber-300'>Preview</span></div><div class='flex justify-between'><span class='text-slate-400'>Current step</span><span class='text-slate-300'>Not running</span></div><div class='flex justify-between'><span class='text-slate-400'>Elapsed / tokens / cost</span><span class='text-slate-300'>Not available</span></div><div class='flex justify-between'><span class='text-slate-400'>Tool execution</span><span class='text-slate-300'>None</span></div></div></section><section class='rounded-2xl border border-amber-300/15 bg-amber-300/[0.04] p-5'><h2 class='text-sm'>Preview only</h2><p class='mt-3 text-xs text-slate-400'>No workflow tools were executed, records changed, or emails sent. Live controls and execution telemetry are not available yet.</p></section>"#
        ),
    );
    let body = format!(
        r#"<div class='grid gap-5 xl:grid-cols-[minmax(0,1fr)_290px]'><div class='min-w-0 space-y-5'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='flex flex-wrap items-start justify-between gap-4'><div><p class='text-[10px] font-semibold uppercase tracking-[0.17em] text-cyan-200'>Mission preview / simulated</p><h2 class='mt-3 text-2xl tracking-tight'>{}</h2><p class='mt-2 max-w-2xl text-sm text-slate-400'>{}</p></div><span class='rounded-full border border-amber-300/20 bg-amber-300/5 px-3 py-1.5 text-xs text-amber-300'>Awaiting review</span></div><div class='mt-6 flex flex-wrap gap-6 border-t border-white/10 pt-4 text-xs'><span class='text-slate-400'>OWNER <strong class='ml-2 font-medium text-slate-200'>Sara Ben Salah</strong></span><span class='text-slate-400'>TRIGGER <strong class='ml-2 font-medium text-slate-200'>{}</strong></span><span class='text-slate-400'>CONFIDENCE <strong class='ml-2 font-medium text-slate-200'>Not measured</strong></span></div></section><div class='grid gap-5 lg:grid-cols-2'><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Plan / {} steps</p><h2 class='mt-1 text-base'>Planned sequence</h2><p class='mt-2 text-xs text-slate-400'>Review the steps before recording this dry run.</p><ol class='mt-6'>{steps}</ol></section><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5'><p class='text-[10px] font-semibold uppercase tracking-[0.16em] text-slate-400'>Preview artifact</p><h2 class='mt-1 text-base'>Example response</h2><p class='mt-4 whitespace-pre-wrap text-sm leading-7 text-slate-300'>{}</p><div class='mt-5 rounded-lg border border-white/10 bg-black/20 p-3 text-xs text-slate-400'>This is an example response, not an executed tool result.</div></section></div><div class='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/10 bg-[#101720] p-4'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/workflows'>← Back to workflows</a><form action='/workflows/run' method='post'><input type='hidden' name='id' value='{}'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Record dry run</button></form></div></div>{observability}</div>"#,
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
        r#"<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>✉</span><div><h2>Gmail</h2><p>Connect with Google OAuth. Inbox access and sending need your local token.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300'>Local mode</span></div><div class='grid gap-4 sm:grid-cols-2 lg:grid-cols-3'><form method='post' action='/gmail/connect'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Connect Google account</button></form><form method='post' action='/gmail/inbox'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10'>Read latest inbox</button></form><form method='post' action='/gmail/disconnect'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='password' name='access_token' autocomplete='off' required><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20'>Disconnect locally</button></form></div><p class='my-4 text-xs leading-6 text-slate-400'>Reads up to five inbox messages. Email content is not sent to the AI model. See the README for OAuth setup and permissions.</p><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='/gmail/compose'>Compose email →</a></section>"#
    } else {
        "<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>✉</span><div><h2>Gmail</h2><p>Connect Gmail, read your inbox, and prepare an email for approval.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300'>Disabled</span></div><p class='my-4 text-xs leading-6 text-slate-400'>Real Gmail access is disabled. Configure local-only communications and Google OAuth in the README. The app does not use the Gmail account connected to this Arena conversation.</p></section>"
    };
    let business = if communications::enabled() {
        "<a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/whatsapp/business'>Prepare Business API message →</a>"
    } else {
        "<p class='my-4 text-xs leading-6 text-slate-400'>Optional Business API sending requires local-only setup and explicit approval. See README.</p>"
    };
    let notice = if connected_notice {
        "<div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>Google authorization completed. You can now read your inbox with the local access token.</span></div>"
    } else {
        ""
    };
    let body = format!(
        r#"<div class='space-y-5'>{notice}<div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span><strong>Review before sending.</strong> Gmail and Business API sends require separate approval and must be enabled on the server. Workflows never send messages.</span></div>{gmail}<section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='mb-5 flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>◉</span><div><h2>WhatsApp</h2><p>Try your personal WhatsApp, or use the official Business API.</p></div><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300'>Manual option</span></div><form method='post' action='/whatsapp/personal'><div class='grid gap-4 sm:grid-cols-2 lg:grid-cols-3'><div><label>PHONE NUMBER WITH COUNTRY CODE</label><input aria-label='PHONE NUMBER WITH COUNTRY CODE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='to' inputmode='numeric' placeholder='216...' required maxlength='15'></div><div><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='body' required maxlength='4096' placeholder='Write your message...'></textarea></div></div><p class='my-4 text-xs leading-6 text-slate-400'>We prepare a link; WhatsApp opens separately and you choose whether to send.</p><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Preview WhatsApp link</button></form><div class='my-5 border-t border-white/10'></div>{business}</section><section class='rounded-2xl border border-white/10 bg-white/[0.025] flex flex-wrap items-center gap-4 p-5 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>▤</span><div><div class='flex flex-wrap items-center gap-2'><h2>MySQL / MariaDB</h2><span class='inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300'>Optional</span></div><p>Test a local XAMPP connection and inspect allowlisted schema metadata.</p></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/mysql'>Configure connection</a></section></div>"#
    );
    layout(
        "Integrations",
        "Bring your communication tools together.",
        "/integrations",
        &body,
    )
}
fn token_input() -> &'static str {
    "<label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='password' name='access_token' autocomplete='off' required>"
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
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>{} {}</span></div><form method='post' action='/gmail/preview'>{}<label>TO</label><input aria-label='TO' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='email' name='to' maxlength='254' required placeholder='recipient@example.com' value='{}'><label>SUBJECT</label><input aria-label='SUBJECT' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='subject' maxlength='200' value='{}' required><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='body' maxlength='10000' required>{}</textarea><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/integrations'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Review email →</button></div></form></section>",esc(intro),esc(status),token_input(),esc(&to),esc(&subject),esc(&message));
    layout(
        "Compose email",
        "A human must approve every real send.",
        "/integrations",
        &body,
    )
}
pub fn business_compose() -> String {
    let body = format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>Official WhatsApp Business Cloud API sends free-form text only within the recipient’s customer-service window. Obtain consent. No incoming messages, templates, or delivery status are implemented.</span></div><form method='post' action='/whatsapp/preview'>{}<label>PHONE NUMBER WITH COUNTRY CODE (DIGITS ONLY)</label><input aria-label='PHONE NUMBER WITH COUNTRY CODE (DIGITS ONLY)' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='to' inputmode='numeric' maxlength='15' required><label>MESSAGE</label><textarea aria-label='MESSAGE' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' name='body' maxlength='4096' required></textarea><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/integrations'>Cancel</a><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Review message →</button></div></form><p class='my-4 text-xs leading-6 text-slate-400'>Business API sending is {}. Set server-side credentials and the explicit sending flag; see README.</p></section>", token_input(),if communications::whatsapp_enabled(){"enabled"}else{"disabled"});
    layout(
        "WhatsApp Business",
        "Prepare a business message for approval.",
        "/integrations",
        &body,
    )
}
pub fn oauth_link(url: &str) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><h2>Continue to Google</h2><p>Google will ask for Gmail read and send permissions. Only connect an account you control. The local OAuth token is stored unencrypted on this machine.</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/integrations'>Cancel</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='{}' rel='noreferrer'>Continue to Google →</a></div></section>",esc(url));
    layout(
        "Connect Gmail",
        "Authorize a local Google connection.",
        "/integrations",
        &body,
    )
}
pub fn personal_result(link: &str, to: &str, text: &str) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>Nothing has been sent. The link opens WhatsApp, where you decide whether to send.</span></div><label>TO</label><p>{}</p><label>MESSAGE</label><div class='my-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-300'>{}</div><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/integrations'>Back</a><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100' href='{}' target='_blank' rel='noopener noreferrer'>Open WhatsApp ↗</a></div></section>",esc(to),esc(text),esc(link));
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
    let subj = subject.map(|s| format!("<div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400'>Subject</dt><dd class='mt-2 break-words text-sm text-slate-200'>{}</dd></div>", esc(s))).unwrap_or_default();
    let modify = if subject.is_some() {
        "/gmail/compose"
    } else {
        "/whatsapp/business"
    };
    let content = format!(
        r#"<section class='mx-auto max-w-3xl overflow-hidden rounded-2xl border border-white/10 bg-[#101720]'><header class='border-b border-white/10 p-6 sm:p-8'><p class='text-[10px] font-semibold uppercase tracking-[0.18em] text-amber-300'>Awaiting approval</p><h2 class='mt-3 text-2xl tracking-tight'>Review before sending</h2><p class='mt-2 text-sm text-slate-400'>Nothing has been sent. Confirm the exact action and recipient before continuing.</p></header><div class='space-y-5 p-6 sm:p-8'><div class='rounded-xl border border-amber-300/20 bg-amber-300/5 p-4'><strong class='text-sm text-amber-200'>Real external action</strong><p class='mt-1 text-xs text-slate-300'>Approval sends this message through {}. It cannot be undone by StackPower.</p></div><dl class='grid gap-5 rounded-xl border border-white/10 bg-black/20 p-5 sm:grid-cols-2'><div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400'>Action / affected system</dt><dd class='mt-2 text-sm text-slate-200'>Send via {}</dd></div><div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400'>Recipient</dt><dd class='mt-2 break-all text-sm text-slate-200'>{}</dd></div>{subj}<div><dt class='text-[10px] font-semibold uppercase tracking-wider text-slate-400'>Risk / impact</dt><dd class='mt-2 text-sm text-slate-200'>External message · delivered by provider</dd></div></dl><div><h3 class='text-xs font-semibold uppercase tracking-wider text-slate-400'>Message data</h3><div class='mt-3 whitespace-pre-wrap break-words rounded-xl border border-white/10 bg-black/20 p-4 text-sm leading-6 text-slate-200'>{}</div></div><form action='/communications/approve' method='post'><input type='hidden' name='nonce' value='{}'>{}<p class='my-4 text-sm text-slate-300'><label class='flex items-start gap-3'><input class='mt-0.5 accent-cyan-200' type='checkbox' name='approved' value='yes' required><span>I approve sending this exact message.</span></label></p><div class='flex flex-wrap items-center gap-3 border-t border-white/10 pt-5'><button class='inline-flex min-h-10 items-center justify-center rounded-lg bg-cyan-200 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300'>Approve &amp; send</button><a class='inline-flex min-h-10 items-center rounded-lg border border-white/10 bg-white/5 px-4 text-xs font-semibold text-slate-200 hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='{}'>Modify (start again)</a><a class='inline-flex min-h-10 items-center rounded-lg px-3 text-xs text-slate-300 hover:text-white focus-visible:outline focus-visible:outline-2 focus-visible:outline-cyan-300' href='/integrations'>Cancel</a></div></form><p class='text-xs text-slate-400'>Approval expires after five minutes and can be used once. If delivery is uncertain, check the provider before retrying.</p></div></section>"#,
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
    let items=messages.iter().map(|m|format!("<article class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 [&_h3]:mt-4 [&_pre]:mt-3 [&_pre]:text-sm [&_pre]:text-slate-300'><div class='flex flex-wrap justify-between gap-2 text-xs [&_small]:text-slate-400'><strong>{}</strong><small>{}</small></div><h3>{}</h3><pre>{}</pre></article>",esc(&m.from),esc(&m.date),esc(&m.subject),esc(&m.body))).collect::<String>();
    let empty = if items.is_empty() {
        "<div class='rounded-2xl border border-white/10 bg-white/[0.025] p-8 text-center [&_h3]:mt-3 [&_p]:mt-2 [&_p]:text-sm [&_p]:text-slate-400'><h3>No messages in the inbox.</h3></div>"
    } else {
        ""
    };
    let body=format!("<div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>Latest five inbox messages, with up to 4,000 characters of inline plain text each. Attachments are not opened or downloaded separately. Nothing is sent to the AI model.</span></div><div class='space-y-4'>{items}{empty}</div><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='{}'>← Back</a></div>",if from_agent{"/agent"}else{"/integrations"});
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
    layout("Communications", "Action completed.", "/integrations", &format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span>{}</span></div><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/integrations'>Back to integrations</a></section>",esc(text)))
}

pub fn mysql_setup(enabled: bool, token_configured: bool) -> String {
    let status = if enabled && token_configured {
        badge("Ready to test", "green")
    } else {
        badge("Disabled", "gray")
    };
    let form = if enabled && token_configured {
        "<form action='/mysql/test' method='post'><label>LOCAL ACCESS TOKEN</label><input aria-label='LOCAL ACCESS TOKEN' class='mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50' type='password' name='access_token' minlength='24' maxlength='1024' autocomplete='off' required><div class='mt-5 flex flex-wrap items-center gap-3'><button class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 bg-cyan-200 text-slate-950 hover:bg-cyan-100'>Test connection &amp; inspect schema</button></div></form>"
    } else {
        "<p class='my-4 text-sm text-slate-400'>MySQL is disabled. Configure the server locally and restart it to enable a connection test.</p>"
    };
    let body=format!("<div class='space-y-5'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'>{}<span><strong>First step: schema discovery only.</strong> No company rows are read, no data is changed, and the agent cannot query this connection yet. Only explicitly allowlisted table names are inspected.</span></div><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>{}</span><div><h2>MySQL / MariaDB</h2><p>Compatible connection path for a local XAMPP database.</p></div>{status}</div><div class='my-6 grid gap-3 sm:grid-cols-3 [&>div]:flex [&>div]:gap-3 [&_b]:font-mono [&_b]:text-cyan-200 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400'><div><b>01</b><span><strong>Start XAMPP</strong><small>Use a test database and a non-root, SELECT-only account.</small></span></div><div><b>02</b><span><strong>Configure locally</strong><small>Set the database connection, table allowlist and access token in server environment variables.</small></span></div><div><b>03</b><span><strong>Inspect the schema</strong><small>Use the local token below; credentials never enter this page.</small></span></div></div>{form}<div class='my-4 text-sm text-slate-400'>See the README for setup, TLS and XAMPP instructions. The hosted preview cannot reach XAMPP running on your computer through 127.0.0.1.</div></section></div>",icon("shield"),icon("data"));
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
            let content=if columns.is_empty(){"<div class='rounded-xl border border-dashed border-white/10 p-8 text-center text-sm text-slate-400'>Connected, but no allowed columns were visible. Check the table names and account permissions.</div>".to_string()}else{format!("<div class='w-full overflow-x-auto [&_table]:w-full [&_table]:text-left [&_table]:text-xs [&_th]:whitespace-nowrap [&_th]:border-b [&_th]:border-white/10 [&_th]:px-5 [&_th]:py-3 [&_th]:font-semibold [&_th]:tracking-wider [&_th]:text-slate-400 [&_td]:border-b [&_td]:border-white/5 [&_td]:px-5 [&_td]:py-4 [&_td]:text-slate-300'><table><thead><tr><th>TABLE</th><th>COLUMN</th><th>TYPE</th><th>NULLABLE</th></tr></thead><tbody>{columns}</tbody></table></div>")};
            format!("<div class='space-y-5'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'>{}<span>Connection succeeded. Only schema metadata is shown; no table rows were read.</span></div><section class='rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6'><div class='flex flex-wrap items-center gap-3 [&_div]:flex-1 [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><span class='inline-grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-white/10 bg-cyan-200/5 text-cyan-200'>{}</span><div><h2>Connection successful</h2><p>Database: {} · {} column(s){} </p></div>{}</div>{content}<div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/mysql'>Back to connection</a></div></section></div>",icon("shield"),icon("data"),esc(&meta.database),meta.columns.len(),if meta.truncated{" · first 200 only"}else{""},badge("Connected", "green"))
        },
        Err(message) => format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><div class='mb-5 flex items-start gap-3 rounded-xl border border-cyan-200/15 bg-cyan-200/5 p-4 text-sm text-slate-300'><span><strong>Connection test failed.</strong> {}</span></div><p class='my-4 text-sm text-slate-400'>No credentials or detailed server errors are shown. Check your local configuration and consult the README.</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/mysql'>Back to connection</a></div></div>",esc(message)),
    };
    layout(
        "MySQL connection test",
        "Inspecting allowlisted schema metadata.",
        "/mysql",
        &body,
    )
}

pub fn activity(state: &State) -> String {
    let body=format!("<section class='rounded-2xl border border-white/10 bg-white/[0.025] overflow-hidden [&>div:last-child]:p-5'><div class='flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-5 py-5 [&_h2]:text-base [&_p]:mt-1 [&_p]:text-xs [&_p]:text-slate-400'><div><h2>Workspace activity</h2><p>Actions taken in this demo workspace.</p></div>{}</div>{}</section>",badge(&format!("{} events",state.events.len()),"gray"),timeline(state,usize::MAX));
    layout(
        "Activity Log",
        "A timeline of activity in your workspace.",
        "/activity",
        &body,
    )
}
pub fn settings(client: &ModelClient) -> String {
    let body = format!(
        r#"<div class="grid gap-5 lg:grid-cols-2"><section class="rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 [&_h2]:text-base [&_p]:my-4 [&_p]:text-sm [&_p]:text-slate-400"><h2>Workspace details</h2><p>Information about your demo company.</p><label>WORKSPACE NAME</label><input aria-label='WORKSPACE NAME' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50" value="ESP4328" readonly><label>LOCATION</label><input aria-label='LOCATION' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50" value="Tunis, Tunisia" readonly><label>DEFAULT CURRENCY</label><input aria-label='DEFAULT CURRENCY' class="mt-2 mb-4 block w-full rounded-lg border border-white/10 bg-[#080d14] px-3 py-3 text-sm text-slate-100 placeholder:text-slate-400 focus:border-cyan-200/50 focus:outline focus:outline-2 focus:outline-cyan-200/50" value="TND" readonly></section><section class="rounded-2xl border border-white/10 bg-white/[0.025] p-5 sm:p-6 [&_h2]:text-base [&_p]:my-4 [&_p]:text-sm [&_p]:text-slate-400"><h2>Demo environment</h2><p>The Rust-rendered preview stores workspace changes and the SQLite demo database unencrypted on the server. Database queries are read-only; workflow runs are simulated. Gmail sending is separately opt-in and approval-gated. Do not upload sensitive information.</p><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400"><span><strong>Demo mode</strong><small>Safe simulated actions</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300">Enabled</span></div><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400"><span><strong>AI provider</strong><small>Configured on the server</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300">{}</span></div><div class="flex items-center justify-between gap-3 border-t border-white/10 py-4 [&_strong]:block [&_strong]:text-xs [&_small]:mt-1 [&_small]:block [&_small]:text-xs [&_small]:text-slate-400"><span><strong>Real email sending</strong><small>Separate server opt-in and approval required</small></span><span class="inline-flex items-center rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-[10px] font-semibold text-slate-300">{}</span></div><form action="/settings/reset" method="post"><button class="inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-rose-400/30 bg-rose-400/10 text-rose-200 hover:bg-rose-400/20" onclick="return confirm('Reset workspace data? The SQLite database will not be reset.')">Reset workspace data</button></form></section></div>"#,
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
    layout("Something went wrong","Please review the message below.","",&format!("<div class='rounded-2xl border border-white/10 bg-white/[0.025] mx-auto max-w-3xl p-5 sm:p-7'><p>{}</p><div class='mt-5 flex flex-wrap items-center gap-3'><a class='inline-flex min-h-10 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10' href='/'>Back to dashboard</a></div></div>",esc(message)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mission_control_preserves_core_forms_and_responsive_navigation() {
        let home = dashboard(&State::default());
        assert!(home.contains("action='/agent' method='post'"));
        assert!(home.contains("name='q'"));
        assert!(home.contains(r#"aria-label="Open navigation""#));
        assert!(home.contains("View Workspace observability"));
        assert!(home.contains("Workflow execution"));
        assert!(home.contains("Simulated"));
        assert!(home.contains("Not tracked"));
        let page = workflow_run(&State::default().workflows[0]);
        assert!(page.contains("action='/workflows/run' method='post'"));
        assert!(page.contains("name='id'"));
        assert!(page.contains("No workflow tools were executed"));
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

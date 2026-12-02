use crate::{
    communications::{self, Approvals, Pending},
    database::Database,
    knowledge,
    model::{self, Memory, State, Upload, Workflow},
    model_api::ModelClient,
    mysql, postgres, views, worker,
};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
const MAX_REQUEST: usize = 256 * 1024;
const MAX_WORKER_REQUEST: usize = 10 * 1024 * 1024 + 16 * 1024;
// Single-user guard: reject overlap and enforce spacing, without retries or a queue.
#[derive(Default)]
struct ModelGate(Mutex<(bool, Option<Instant>)>);
struct ModelPermit<'a>(&'a ModelGate);
impl ModelGate {
    fn acquire(&self) -> Option<ModelPermit<'_>> {
        let mut state = self.0.lock().ok()?;
        if state.0
            || state
                .1
                .is_some_and(|start| start.elapsed() < Duration::from_secs(2))
        {
            return None;
        }
        *state = (true, Some(Instant::now()));
        Some(ModelPermit(self))
    }
}
impl Drop for ModelPermit<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0 .0.lock() {
            state.0 = false;
        }
    }
}
const STYLE: &str = include_str!("../static/style.css");
type Params = HashMap<String, Vec<String>>;
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(h) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(n) = u8::from_str_radix(h, 16) {
                    out.push(n);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1
        } else {
            out.push(bytes[i]);
            i += 1
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn parse_params(s: &str) -> Params {
    let mut p = Params::new();
    for pair in s.split('&').filter(|x| !x.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        p.entry(decode(key)).or_default().push(decode(value));
    }
    p
}
fn param<'a>(p: &'a Params, key: &str) -> &'a str {
    p.get(key)
        .and_then(|v| v.first())
        .map(String::as_str)
        .unwrap_or("")
}

fn parse_multipart(body: &[u8], boundary: &str) -> Result<Params, &'static str> {
    if boundary.is_empty()
        || boundary.len() > 70
        || !boundary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"'()+_,-./:=?".contains(&b))
    {
        return Err("Invalid upload boundary.");
    }
    let body = std::str::from_utf8(body).map_err(|_| "Only UTF-8 text files are supported.")?;
    let marker = format!("--{boundary}");
    if !body.starts_with(&marker) || !body.contains(&format!("\r\n{marker}--")) {
        return Err("Invalid multipart upload.");
    }
    let mut params = Params::new();
    for part in body.split(&marker).skip(1) {
        if part.starts_with("--") {
            break;
        }
        let part = part
            .strip_prefix("\r\n")
            .ok_or("Invalid multipart upload.")?;
        let (headers, content) = part
            .split_once("\r\n\r\n")
            .ok_or("Invalid upload headers.")?;
        let content = content
            .strip_suffix("\r\n")
            .ok_or("Invalid multipart upload.")?;
        let disposition = headers
            .lines()
            .find(|line| {
                line.to_ascii_lowercase()
                    .starts_with("content-disposition:")
            })
            .ok_or("Missing upload disposition.")?;
        let mut field = "";
        let mut filename = None;
        for item in disposition.split(';').skip(1).map(str::trim) {
            if let Some(v) = item
                .strip_prefix("name=\"")
                .and_then(|v| v.strip_suffix('"'))
            {
                field = v
            }
            if let Some(v) = item
                .strip_prefix("filename=\"")
                .and_then(|v| v.strip_suffix('"'))
            {
                filename = Some(v)
            }
        }
        if field == "file" {
            let name = filename.ok_or("Missing filename.")?;
            if name.is_empty() {
                return Err("Choose a file to upload.");
            }
            params.insert("name".into(), vec![name.into()]);
            params.insert("content".into(), vec![content.into()]);
        }
    }
    if !params.contains_key("name") {
        return Err("Choose a file to upload.");
    }
    Ok(params)
}

// This endpoint accepts one binary file part, preserving bytes exactly.
fn parse_worker_upload<'a>(
    body: &'a [u8],
    boundary: &str,
) -> Result<(String, &'a [u8]), &'static str> {
    if boundary.is_empty()
        || boundary.len() > 70
        || !boundary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"'()+_,-./:=?".contains(&b))
    {
        return Err("Invalid upload boundary.");
    }
    let prefix = format!("--{boundary}\r\n");
    let suffix = format!("\r\n--{boundary}--\r\n");
    let part = body
        .strip_prefix(prefix.as_bytes())
        .and_then(|b| b.strip_suffix(suffix.as_bytes()))
        .ok_or("Expected one file in a valid multipart upload.")?;
    let extra_boundary = format!("\r\n--{boundary}\r\n");
    if part
        .windows(extra_boundary.len())
        .any(|w| w == extra_boundary.as_bytes())
    {
        return Err("Only one file is permitted per upload.");
    }
    let end = part
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Invalid upload headers.")?;
    if end > 8192 {
        return Err("Upload headers too large.");
    }
    let headers = std::str::from_utf8(&part[..end]).map_err(|_| "Invalid upload headers.")?;
    let disposition = headers
        .lines()
        .find(|line| {
            line.to_ascii_lowercase()
                .starts_with("content-disposition:")
        })
        .ok_or("Missing upload disposition.")?;
    let mut name = None;
    let mut field = None;
    for item in disposition.split(';').skip(1).map(str::trim) {
        if let Some(v) = item
            .strip_prefix("name=\"")
            .and_then(|v| v.strip_suffix('\"'))
        {
            field = Some(v);
        }
        if let Some(v) = item
            .strip_prefix("filename=\"")
            .and_then(|v| v.strip_suffix('\"'))
        {
            name = Some(v);
        }
    }
    if field != Some("file") {
        return Err("Choose a file to upload.");
    }
    let name = name
        .filter(|n| !n.is_empty())
        .ok_or("Choose a file to upload.")?;
    Ok((name.to_owned(), &part[end + 4..]))
}

fn number(p: &Params) -> u64 {
    param(p, "id").parse().unwrap_or(0)
}
struct Response {
    status: &'static str,
    content_type: &'static str,
    body: String,
    location: Option<String>,
}
fn html(body: String) -> Response {
    Response {
        status: "200 OK",
        content_type: "text/html; charset=utf-8",
        body,
        location: None,
    }
}
fn redirect(path: &str) -> Response {
    Response {
        status: "303 See Other",
        content_type: "text/plain; charset=utf-8",
        body: String::new(),
        location: Some(path.into()),
    }
}
fn fail(status: &'static str, message: &str) -> Response {
    Response {
        status,
        content_type: "text/html; charset=utf-8",
        body: views::error_page(message),
        location: None,
    }
}
fn get(path: &str, p: &Params, s: &State, db: &Database, client: &ModelClient) -> Response {
    let q = param(p, "q");
    match path {
        "/" => html(views::dashboard(s, client)),
        "/memory" => html(views::memory_list(s, q)),
        "/memory/new" => html(views::memory_form(None)),
        "/memory/edit" => match s.memory.iter().find(|m| m.id == number(p)) {
            Some(m) => html(views::memory_form(Some(m))),
            None => fail("404 Not Found", "Memory item not found."),
        },
        "/data" => html(views::data_list(s, q)),
        "/data/add" => html(views::data_add()),
        "/data/source" => match views::source_detail(s, param(p, "name")) {
            Some(v) => html(v),
            None => fail("404 Not Found", "Data source not found."),
        },
        "/database" => match views::database(db) {
            Ok(page) => html(page),
            Err(error) => {
                eprintln!("SQLite demo page failed: {error}");
                fail("503 Service Unavailable", "The demo database could not be read. Please check the server logs and database file.")
            }
        },
        "/agent" => html(views::agent(q, db, client, false)),
        "/knowledge" => html(views::knowledge_form(s, client)),
        "/forge" => html(views::forge(q)),
        "/workflows" => html(views::workflow_list(s, q)),
        "/workflows/run" => match s.workflows.iter().find(|w| w.id == number(p)) {
            Some(w) => html(views::workflow_run(w)),
            None => fail("404 Not Found", "Workflow not found."),
        },
        "/integrations" => html(views::integrations(s, param(p, "gmail") == "connected")),
        "/gmail/compose" => html(views::email_compose(None)),
        "/whatsapp/business" => html(views::business_compose()),
        "/databases" => html(views::database_catalog()),
        "/postgres" => html(views::postgres_setup(postgres::enabled())),
        "/mysql" => html(views::mysql_setup(
            mysql::enabled(),
            mysql::access_configured(),
        )),
        "/activity" => html(views::activity(s)),
        "/settings" => html(views::settings(client)),
        "/style.css" => Response {
            status: "200 OK",
            content_type: "text/css; charset=utf-8",
            body: STYLE.into(),
            location: None,
        },
        _ => fail("404 Not Found", "Page not found."),
    }
}
fn update(path: &str, p: &Params, s: &mut State) -> Result<Response, &'static str> {
    match path {
        "/memory/save" => {
            let id = number(p);
            let title = param(p, "title").trim();
            let content = param(p, "content").trim();
            let kind = param(p, "kind");
            let importance = param(p, "importance");
            if title.is_empty()
                || content.is_empty()
                || title.len() > 160
                || content.len() > 4000
                || ![
                    "company",
                    "person",
                    "decision",
                    "note",
                    "event",
                    "preference",
                    "relationship",
                ]
                .contains(&kind)
                || !["low", "medium", "high"].contains(&importance)
            {
                return Err("Invalid memory fields.");
            };
            let id = if id == 0 {
                s.id()
            } else if s.memory.iter().any(|m| m.id == id) {
                id
            } else {
                return Err("Memory item not found.");
            };
            let m = Memory {
                id,
                kind: kind.into(),
                title: title.into(),
                content: content.into(),
                tags: param(p, "tags").into(),
                importance: importance.into(),
            };
            s.memory.retain(|x| x.id != id);
            s.memory.insert(0, m);
            s.event("Memory saved", title);
            Ok(redirect("/memory"))
        }
        "/memory/delete" => {
            let id = number(p);
            let Some(m) = s.memory.iter().find(|m| m.id == id).cloned() else {
                return Err("Memory item not found.");
            };
            s.memory.retain(|m| m.id != id);
            s.event("Memory deleted", &m.title);
            Ok(redirect("/memory"))
        }
        "/data/add" => {
            let name = param(p, "name").trim();
            let content = param(p, "content");
            if name.is_empty()
                || name.len() > 100
                || name.contains(['/', '\\'])
                || ![".txt", ".md", ".csv"]
                    .iter()
                    .any(|e| name.to_lowercase().ends_with(e))
                || content.trim().is_empty()
                || content.len() > 100_000
            {
                return Err(
                    "Use a valid .txt, .md or .csv file name and non-empty content (up to 100 KB).",
                );
            };
            if model::dataset(name).is_some()
                || model::DOCS.iter().any(|(n, _, _)| *n == name)
                || s.uploads.iter().any(|u| u.name == name)
            {
                return Err("A source with that name already exists.");
            };
            let id = s.id();
            s.uploads.insert(
                0,
                Upload {
                    id,
                    name: name.into(),
                    content: content.into(),
                },
            );
            s.event("Data source added", name);
            Ok(redirect("/data"))
        }
        "/data/delete" => {
            let id = number(p);
            let Some(u) = s.uploads.iter().find(|u| u.id == id).cloned() else {
                return Err("Data source not found.");
            };
            s.uploads.retain(|u| u.id != id);
            s.event("Data source deleted", &u.name);
            Ok(redirect("/data"))
        }
        "/workflows/save" => {
            let name = param(p, "name").trim();
            let description = param(p, "description").trim();
            let trigger = param(p, "trigger");
            let steps = p.get("step").cloned().unwrap_or_default();
            let allowed = [
                "memory.search",
                "data.search_sources",
                "data.read_excel",
                "data.read_document",
                "data.calculate",
                "report.create_markdown",
                "report.create_csv",
                "email.draft",
                "human.approve",
            ];
            if name.is_empty()
                || name.len() > 200
                || description.len() > 4000
                || !["Manual", "Schedule (not enabled)", "Webhook (not enabled)"].contains(&trigger)
                || steps.is_empty()
                || steps.iter().any(|step| !allowed.contains(&step.as_str()))
            {
                return Err("Invalid workflow name, trigger or steps.");
            };
            if steps.iter().any(|x| x == "email.draft")
                && !steps.iter().any(|x| x == "human.approve")
            {
                return Err("Keep the approval step when preparing an email draft.");
            };
            let id = s.id();
            s.workflows.insert(
                0,
                Workflow {
                    id,
                    name: name.into(),
                    description: description.into(),
                    trigger: trigger.into(),
                    steps,
                    status: "Draft".into(),
                    last_run: "Never".into(),
                },
            );
            s.event("Workflow saved", name);
            Ok(redirect("/workflows"))
        }
        "/workflows/duplicate" => {
            let Some(mut w) = s.workflows.iter().find(|w| w.id == number(p)).cloned() else {
                return Err("Workflow not found.");
            };
            w.id = s.id();
            w.name.push_str(" (copy)");
            w.status = "Draft".into();
            w.last_run = "Never".into();
            s.event("Workflow duplicated", &w.name);
            s.workflows.insert(0, w);
            Ok(redirect("/workflows"))
        }
        "/workflows/archive" => {
            let Some(w) = s.workflows.iter_mut().find(|w| w.id == number(p)) else {
                return Err("Workflow not found.");
            };
            w.status = if w.status == "Archived" {
                "Draft"
            } else {
                "Archived"
            }
            .into();
            let name = w.name.clone();
            s.event("Workflow status changed", &name);
            Ok(redirect("/workflows"))
        }
        "/workflows/run" => {
            let Some(w) = s.workflows.iter_mut().find(|w| w.id == number(p)) else {
                return Err("Workflow not found.");
            };
            w.last_run = "Just now".into();
            let name = w.name.clone();
            s.event("Workflow dry run recorded", &name);
            Ok(redirect("/workflows"))
        }
        "/settings/reset" => {
            *s = State::default();
            Ok(redirect("/"))
        }
        _ => Err("Action not found."),
    }
}
fn handle(
    mut stream: TcpStream,
    state: Arc<Mutex<State>>,
    path: Arc<PathBuf>,
    database: Arc<Database>,
    client: Arc<ModelClient>,
    approvals: Arc<Approvals>,
    model_gate: Arc<ModelGate>,
    port: u16,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut data = Vec::new();
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        data.extend_from_slice(&buffer[..n]);
        if data.len() > MAX_REQUEST {
            return write_response(
                &mut stream,
                fail("413 Payload Too Large", "Request too large."),
            );
        }
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let Ok(header) = std::str::from_utf8(&data[..header_end]) else {
        return write_response(&mut stream, fail("400 Bad Request", "Invalid request."));
    };
    let mut lines = header.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("").to_owned();
    let mut content_len = 0usize;
    let mut content_type = String::new();
    let mut request_host = String::new();
    let mut origin = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(usize::MAX)
            }
            if k.eq_ignore_ascii_case("content-type") {
                content_type = v.trim().to_owned()
            }
            if k.eq_ignore_ascii_case("host") {
                request_host = v.trim().to_owned();
            }
            if k.eq_ignore_ascii_case("origin") {
                origin = Some(v.trim().to_owned());
            }
        }
    }
    let (route, query) = target.split_once('?').unwrap_or((&target, ""));
    let max_request = if route == "/processing/upload" && method == "POST" {
        MAX_WORKER_REQUEST
    } else {
        MAX_REQUEST
    };
    if content_len
        .checked_add(header_end)
        .map_or(true, |n| n > max_request)
    {
        return write_response(
            &mut stream,
            fail("413 Payload Too Large", "Request too large."),
        );
    }
    while data.len() < header_end + content_len {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        data.extend_from_slice(&buffer[..n]);
    }
    if (mysql::enabled()
        || communications::enabled()
        || postgres::enabled()
        || knowledge::enabled())
        && !local_request_allowed(&request_host, origin.as_deref(), &method, port)
    {
        return write_response(
            &mut stream,
            fail(
                "403 Forbidden",
                "Local integration mode only permits requests from the local browser origin.",
            ),
        );
    }
    // Local knowledge mode rejects missing or cross-site Origin on every form POST.
    if knowledge::enabled()
        && method == "POST"
        && origin
            .as_deref()
            .map(|v| v.eq_ignore_ascii_case(&format!("http://{request_host}")))
            != Some(true)
    {
        return write_response(
            &mut stream,
            fail(
                "403 Forbidden",
                "A same-origin browser request is required in local knowledge mode.",
            ),
        );
    }
    if route == "/gmail/callback" && method == "GET" {
        if !communications::enabled() {
            return write_response(
                &mut stream,
                fail("403 Forbidden", "Communications are disabled."),
            );
        }
        let params = parse_params(query);
        let outcome =
            communications::callback(port, param(&params, "state"), param(&params, "code"));
        return write_response(
            &mut stream,
            match outcome {
                Ok(()) => redirect("/integrations?gmail=connected"),
                Err(error) => fail("400 Bad Request", error),
            },
        );
    }
    if route == "/whatsapp/personal" && method == "POST" {
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let params = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        let to = param(&params, "to").trim();
        let body = param(&params, "body");
        return write_response(
            &mut stream,
            match communications::personal_link(to, body) {
                Ok(link) => html(views::personal_result(&link, to, body)),
                Err(error) => fail("400 Bad Request", error),
            },
        );
    }
    if [
        "/gmail/connect",
        "/gmail/inbox",
        "/gmail/disconnect",
        "/gmail/preview",
        "/whatsapp/preview",
        "/communications/approve",
    ]
    .contains(&route)
        && method == "POST"
    {
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let params = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        if !communications::authorized(param(&params, "access_token")) {
            return write_response(
                &mut stream,
                fail(
                    "403 Forbidden",
                    "Invalid local communications token or communications are disabled.",
                ),
            );
        }
        let response = match route {
            "/gmail/connect" => match communications::start(port) { Ok(url) => html(views::oauth_link(&url)), Err(e) => fail("503 Service Unavailable", e) },
            "/gmail/inbox" => match communications::inbox(port) { Ok(mail) => html(views::inbox_page(&mail, false)), Err(e) => fail("503 Service Unavailable", e) },
            "/gmail/disconnect" => match communications::disconnect(port) { Ok(()) => html(views::communication_result("Local Gmail credentials removed. Revoke access in your Google account if desired.")), Err(e) => fail("503 Service Unavailable", e) },
            "/gmail/preview" | "/whatsapp/preview" => {
                let pending = if route == "/gmail/preview" { Pending::Email{to:param(&params,"to").trim().into(),subject:param(&params,"subject").trim().into(),body:param(&params,"body").into()} } else { Pending::WhatsApp{to:param(&params,"to").trim().into(),body:param(&params,"body").into()} };
                match approvals.create(pending.clone(), port) { Ok(nonce) => html(views::approval(&pending, &nonce)), Err(e) => fail("400 Bad Request", e) }
            }
            "/communications/approve" => {
                if param(&params, "approved") != "yes" {
                    fail("400 Bad Request", "Explicit approval is required.")
                } else {
                    match approvals.take(param(&params, "nonce")) {
                        Ok(pending) => {
                            let message = match &pending {
                                Pending::Email { .. } => "Gmail accepted the email. Check Gmail for its status.",
                                Pending::WhatsApp { .. } => "WhatsApp accepted the request. Delivery is not tracked; check WhatsApp for final status.",
                            };
                            match pending.send(port) {
                                Ok(()) => html(views::communication_result(message)),
                                Err(e) => fail("503 Service Unavailable", e),
                            }
                        }
                        Err(e) => fail("400 Bad Request", e),
                    }
                }
            }
            _ => unreachable!(),
        };
        return write_response(&mut stream, response);
    }
    if route == "/mysql/test" && method == "POST" {
        if !mysql::enabled() {
            return write_response(&mut stream, fail("403 Forbidden", "MySQL is disabled."));
        }
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let form = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        if !mysql::authorized(param(&form, "access_token")) {
            return write_response(
                &mut stream,
                fail("403 Forbidden", "Invalid local access token."),
            );
        }
        let response = html(views::mysql_result(mysql::probe()));
        return write_response(&mut stream, response);
    }
    // Explicit source selection and consent; never hold the workspace lock during model calls.
    if (route == "/knowledge/search" || route == "/knowledge/answer") && method == "POST" {
        if !knowledge::enabled() {
            return write_response(
                &mut stream,
                fail("403 Forbidden", "Knowledge agent is disabled."),
            );
        }
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let form = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        let decoded_question = if route == "/knowledge/answer" {
            match knowledge::decode_question(param(&form, "qhex")) {
                Some(question) => question,
                None => {
                    return write_response(
                        &mut stream,
                        fail("400 Bad Request", "Invalid reviewed question."),
                    )
                }
            }
        } else {
            param(&form, "q").to_owned()
        };
        let question = decoded_question.as_str();
        let ids = match form.get("source").map(|v| {
            v.iter()
                .map(|s| s.parse::<u64>())
                .collect::<Result<Vec<_>, _>>()
        }) {
            Some(Ok(ids)) => ids,
            _ => {
                return write_response(
                    &mut stream,
                    fail("400 Bad Request", "Select uploaded documents."),
                )
            }
        };
        let excerpts = match state.lock() {
            Ok(state) => knowledge::search(question, &ids, &state.uploads),
            Err(_) => {
                return write_response(
                    &mut stream,
                    fail("500 Internal Server Error", "Workspace unavailable."),
                )
            }
        };
        let excerpts = match excerpts {
            Ok(e) => e,
            Err(error) => return write_response(&mut stream, fail("400 Bad Request", error)),
        };
        if route == "/knowledge/search" {
            return write_response(
                &mut stream,
                html(views::knowledge_result(
                    question, &ids, &excerpts, &client, None,
                )),
            );
        }
        if param(&form, "consent") != "yes" || excerpts.is_empty() {
            return write_response(
                &mut stream,
                fail(
                    "400 Bad Request",
                    "Review excerpts and explicitly approve sending them to the model.",
                ),
            );
        }
        let prompt = knowledge::prompt(question, &excerpts);
        if param(&form, "reviewed") != knowledge::fingerprint(&prompt) {
            return write_response(
                &mut stream,
                fail(
                    "409 Conflict",
                    "Sources or question changed since review. Search and review again.",
                ),
            );
        }
        if client.is_offline() {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "No model is configured."),
            );
        }
        let _permit = match model_gate.acquire() {
            Some(permit) => permit,
            None => return write_response(&mut stream, fail("429 Too Many Requests", "An AI request is already running or was sent less than two seconds ago. Please wait before trying again.")),
        };
        return write_response(
            &mut stream,
            match client.answer_grounded(&prompt) {
                Ok(answer) => html(views::knowledge_result(
                    question,
                    &ids,
                    &excerpts,
                    &client,
                    Some(&answer),
                )),
                Err(error) => fail("503 Service Unavailable", error),
            },
        );
    }
    // PostgreSQL network operations never hold the workspace lock.
    if (route == "/postgres/test" || route == "/postgres/read") && method == "POST" {
        if !postgres::enabled() {
            return write_response(
                &mut stream,
                fail("403 Forbidden", "PostgreSQL is disabled."),
            );
        }
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let form = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        if !postgres::authorized(param(&form, "access_token")) {
            return write_response(
                &mut stream,
                fail("403 Forbidden", "Invalid local PostgreSQL access token."),
            );
        }
        let target = if route == "/postgres/read" {
            Some(param(&form, "table").trim())
        } else {
            None
        };
        let response = match postgres::run(target) {
            Ok(result) => html(views::postgres_result(&result)),
            Err(error) => fail("400 Bad Request", error),
        };
        return write_response(&mut stream, response);
    }
    // Worker requests use a separate process and never hold the workspace lock.
    if route == "/processing" && method == "GET" {
        return write_response(&mut stream, html(views::processing(worker::snapshot())));
    }
    if route == "/processing/logs" && method == "GET" {
        let id = number(&parse_params(query));
        return write_response(
            &mut stream,
            match worker::logs(id) {
                Ok((name, logs)) => html(views::processing_logs(&name, &logs)),
                Err(error) => fail("503 Service Unavailable", error),
            },
        );
    }
    if route == "/processing/result" && method == "GET" {
        let params = parse_params(query);
        let id = number(&params);
        let index = param(&params, "unit").parse::<u32>().unwrap_or(0);
        return write_response(
            &mut stream,
            match worker::unit(id, index) {
                Ok((label, text, has_next)) => {
                    html(views::processing_unit(id, index, &label, &text, has_next))
                }
                Err(error) => fail("404 Not Found", error),
            },
        );
    }
    if route == "/processing/upload" && method == "POST" {
        let boundary = content_type
            .split(';')
            .skip(1)
            .map(str::trim)
            .find_map(|x| x.strip_prefix("boundary="))
            .unwrap_or("")
            .trim_matches('"');
        if !content_type
            .to_ascii_lowercase()
            .starts_with("multipart/form-data;")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a file upload."),
            );
        }
        let result = parse_worker_upload(&data[header_end..header_end + content_len], boundary)
            .and_then(|(name, file)| worker::enqueue(&name, file));
        return write_response(
            &mut stream,
            match result {
                Ok(()) => redirect("/processing"),
                Err(e) => fail("400 Bad Request", e),
            },
        );
    }
    if route == "/processing/control" && method == "POST" {
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let form = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        let result = worker::control(number(&form), param(&form, "action"));
        return write_response(
            &mut stream,
            match result {
                Ok(()) => redirect("/processing"),
                Err(e) => fail("400 Bad Request", e),
            },
        );
    }
    // Agent requests may take time over the network; never hold the workspace lock.
    if route == "/agent" && method == "POST" {
        if !content_type
            .to_ascii_lowercase()
            .starts_with("application/x-www-form-urlencoded")
        {
            return write_response(
                &mut stream,
                fail("400 Bad Request", "Expected a form submission."),
            );
        }
        let form = parse_params(&String::from_utf8_lossy(
            &data[header_end..header_end + content_len],
        ));
        let question = param(&form, "q");
        if question.trim().is_empty() || question.len() > 4000 {
            return write_response(
                &mut stream,
                fail(
                    "400 Bad Request",
                    "Enter a question of at most 4,000 bytes.",
                ),
            );
        }
        // PostgreSQL commands are handled locally; questions and rows never go to the model.
        if let Some(action) = postgres::agent_action(question) {
            if matches!(action, postgres::AgentAction::Help) {
                return write_response(
                    &mut stream,
                    html(views::postgres_setup(postgres::enabled())),
                );
            }
            if !postgres::enabled() || !postgres::authorized(param(&form, "access_token")) {
                return write_response(
                    &mut stream,
                    fail(
                        "403 Forbidden",
                        "Enable PostgreSQL locally and enter its local access token in Agent Chat.",
                    ),
                );
            }
            let response = match action {
                postgres::AgentAction::Tables => match postgres::allowed_tables() {
                    Ok(tables) => html(views::postgres_tables(&tables)),
                    Err(error) => fail("400 Bad Request", error),
                },
                postgres::AgentAction::Test => match postgres::run(None) {
                    Ok(result) => html(views::postgres_result(&result)),
                    Err(error) => fail("400 Bad Request", error),
                },
                postgres::AgentAction::Read(table) => match postgres::run(Some(table)) {
                    Ok(result) => html(views::postgres_result(&result)),
                    Err(error) => fail("400 Bad Request", error),
                },
                postgres::AgentAction::Help => unreachable!(),
            };
            return write_response(&mut stream, response);
        }
        // Gmail requests are intercepted locally, never sent to the model.
        if communications::inbox_intent(question) {
            if !communications::authorized(param(&form, "access_token")) {
                return write_response(&mut stream, fail("403 Forbidden", "Enter the local communications token in Agent Chat and connect Gmail in Integrations."));
            }
            return write_response(
                &mut stream,
                match communications::inbox(port) {
                    Ok(mail) => html(views::inbox_page(&mail, true)),
                    Err(error) => fail("503 Service Unavailable", error),
                },
            );
        }
        if communications::compose_intent(question) {
            return write_response(&mut stream, html(views::email_compose(Some(question))));
        }
        let _permit = if !client.is_offline() && !crate::database::is_database_question(question) {
            match model_gate.acquire() {
                Some(permit) => Some(permit),
                None => return write_response(&mut stream, fail("429 Too Many Requests", "An AI request is already running or was sent less than two seconds ago. Please wait before trying again.")),
            }
        } else {
            None
        };
        return write_response(
            &mut stream,
            html(views::agent(question, &database, &client, true)),
        );
    }
    let response = match state.lock() {
        Ok(mut s) => match method.as_str() {
            "GET" => get(route, &parse_params(query), &s, &database, &client),
            "POST" => {
                let body = &data[header_end..header_end + content_len];
                let form = if content_type
                    .to_ascii_lowercase()
                    .starts_with("application/x-www-form-urlencoded")
                {
                    Ok(parse_params(&String::from_utf8_lossy(body)))
                } else if route == "/data/add"
                    && content_type
                        .to_ascii_lowercase()
                        .starts_with("multipart/form-data;")
                {
                    let boundary = content_type
                        .split(';')
                        .skip(1)
                        .map(str::trim)
                        .find_map(|x| x.strip_prefix("boundary="))
                        .unwrap_or("")
                        .trim_matches('"');
                    parse_multipart(body, boundary)
                } else {
                    Err("Expected a supported form submission.")
                };
                match form {
                    Ok(form) => {
                        let mut next = s.clone();
                        match update(route, &form, &mut next) {
                            Ok(response) => match next.save(&path) {
                                Ok(()) => {
                                    *s = next;
                                    response
                                }
                                Err(_) => fail(
                                    "500 Internal Server Error",
                                    "Could not save the demo data. No changes were applied.",
                                ),
                            },
                            Err(message) => fail("400 Bad Request", message),
                        }
                    }
                    Err(message) => fail("400 Bad Request", message),
                }
            }
            _ => fail("405 Method Not Allowed", "Method not allowed."),
        },
        Err(_) => fail("500 Internal Server Error", "Workspace unavailable."),
    };
    write_response(&mut stream, response)
}
fn local_request_allowed(host: &str, origin: Option<&str>, method: &str, port: u16) -> bool {
    let valid_host = ["127.0.0.1", "localhost"].iter().any(|name| {
        host.eq_ignore_ascii_case(&format!("{name}:{port}"))
            || (port == 80 && host.eq_ignore_ascii_case(name))
    });
    valid_host
        && (method != "POST"
            || origin
                .map(|value| value.eq_ignore_ascii_case(&format!("http://{host}")))
                .unwrap_or(true))
}
fn write_response(stream: &mut TcpStream, response: Response) -> std::io::Result<()> {
    let location = response
        .location
        .map(|x| format!("Location: {x}\r\n"))
        .unwrap_or_default();
    let frame_ancestors = if mysql::enabled()
        || communications::enabled()
        || postgres::enabled()
        || knowledge::enabled()
    {
        "'none'"
    } else {
        "*"
    };
    write!(stream,"HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nReferrer-Policy: same-origin\r\nContent-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'unsafe-inline'; form-action 'self'; frame-ancestors {}\r\n{}Connection: close\r\n\r\n{}",response.status,response.content_type,response.body.len(),frame_ancestors,location,response.body)?;
    stream.flush()
}
pub fn run() -> std::io::Result<()> {
    let port = std::env::var("WEB_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(5173);
    let path = Arc::new(PathBuf::from(
        std::env::var("STACKPOWER_DATA").unwrap_or_else(|_| "../data/stackpower-web.state".into()),
    ));
    let state = Arc::new(Mutex::new(State::load(&path)));
    let db_path = PathBuf::from(
        std::env::var("STACKPOWER_DEMO_DB").unwrap_or_else(|_| "../data/esp4328-demo.db".into()),
    );
    let database =
        Arc::new(Database::initialize(db_path).map_err(|e| {
            std::io::Error::other(format!("Demo SQLite initialization failed: {e}"))
        })?);
    let bind = std::env::var("WEB_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let bind_ip = bind
        .parse::<std::net::IpAddr>()
        .map_err(|_| std::io::Error::other("WEB_BIND must be an IP address"))?;
    if knowledge::enabled() && bind_ip != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST) {
        return Err(std::io::Error::other(
            "Knowledge mode requires WEB_BIND=127.0.0.1",
        ));
    }
    if mysql::enabled()
        && (bind_ip != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
            || !mysql::access_configured())
    {
        return Err(std::io::Error::other("MySQL mode requires WEB_BIND=127.0.0.1 and a local access token of at least 24 characters"));
    }
    if postgres::enabled()
        && (bind_ip != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
            || !postgres::access_configured())
    {
        return Err(std::io::Error::other("PostgreSQL mode requires WEB_BIND=127.0.0.1 and a local access token of 24–1024 characters"));
    }
    if communications::enabled()
        && (bind_ip != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
            || !communications::access_configured())
    {
        return Err(std::io::Error::other("Communications mode requires WEB_BIND=127.0.0.1 and a local access token of 24–1024 characters"));
    }
    let approvals = Arc::new(Approvals::default());
    let model_gate = Arc::new(ModelGate::default());
    let client = Arc::new(ModelClient::from_env().map_err(std::io::Error::other)?);
    let listener = TcpListener::bind((bind_ip, port))?;
    let port = listener.local_addr()?.port();
    println!("StackPower Rust web demo listening on http://{bind}:{port}");
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                let path = Arc::clone(&path);
                let database = Arc::clone(&database);
                let client = Arc::clone(&client);
                let approvals = Arc::clone(&approvals);
                let model_gate = Arc::clone(&model_gate);
                thread::spawn(move || {
                    if let Err(e) = handle(
                        stream, state, path, database, client, approvals, model_gate, port,
                    ) {
                        eprintln!("Request failed: {e}")
                    }
                });
            }
            Err(e) => eprintln!("Connection failed: {e}"),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_gate_rejects_overlap_and_rapid_repeat() {
        let gate = ModelGate::default();
        let permit = gate.acquire().unwrap();
        assert!(gate.acquire().is_none());
        drop(permit);
        assert!(gate.acquire().is_none());
        gate.0.lock().unwrap().1 = Some(Instant::now() - Duration::from_secs(3));
        assert!(gate.acquire().is_some());
    }
    #[test]
    fn form_decode_handles_unicode_and_repeated_steps() {
        let p = parse_params("q=Salut+%C3%A9t%C3%A9&step=a&step=b");
        assert_eq!(param(&p, "q"), "Salut été");
        assert_eq!(p["step"], vec!["a", "b"])
    }
    #[test]
    fn workflows_are_restricted_and_email_requires_approval() {
        let mut s = State::default();
        let p = parse_params("name=x&description=x&trigger=Manual&step=email.draft");
        assert!(update("/workflows/save", &p, &mut s).is_err());
        let p = parse_params("name=x&description=x&trigger=Manual&step=evil.shell");
        assert!(update("/workflows/save", &p, &mut s).is_err());
    }
    #[test]
    fn accepts_text_multipart_and_rejects_binary() {
        let form=parse_multipart(b"--BOUND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"demo.txt\"\r\nContent-Type: text/plain\r\n\r\nHello\r\n--BOUND--\r\n","BOUND").unwrap();
        assert_eq!(param(&form, "name"), "demo.txt");
        assert_eq!(param(&form, "content"), "Hello");
        assert!(parse_multipart(b"\xff", "BOUND").is_err());
    }
    #[test]
    fn binary_worker_upload_is_byte_preserving_and_single_part() {
        let body = b"--BOUND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"scan.png\"\r\nContent-Type: image/png\r\n\r\n\x89PNG\x00\xff\r\n--BOUND--\r\n";
        let (name, bytes) = parse_worker_upload(body, "BOUND").unwrap();
        assert_eq!(name, "scan.png");
        assert_eq!(bytes, b"\x89PNG\x00\xff");
        assert!(parse_worker_upload(body, "bad\r\n").is_err());
        assert!(parse_worker_upload(&body[..body.len() - 4], "BOUND").is_err());
    }
    #[test]
    fn mysql_mode_restricts_host_and_origin() {
        assert!(local_request_allowed(
            "127.0.0.1:5173",
            Some("http://127.0.0.1:5173"),
            "POST",
            5173
        ));
        assert!(local_request_allowed("localhost:5173", None, "GET", 5173));
        assert!(!local_request_allowed(
            "attacker.example:5173",
            None,
            "GET",
            5173
        ));
        assert!(!local_request_allowed(
            "localhost:5173",
            Some("https://evil.example"),
            "POST",
            5173
        ));
    }
    #[test]
    fn memory_rejects_unknown_id() {
        let mut s = State::default();
        let p = parse_params("id=999&title=x&content=y&kind=note&importance=medium");
        assert!(update("/memory/save", &p, &mut s).is_err());
    }
}

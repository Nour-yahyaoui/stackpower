//! Opt-in, local-only PostgreSQL connection with bounded reads from approved tables.
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};
const PROBE: &str = include_str!("../postgres_probe.py");
const ENV_KEYS: &[&str] = &[
    "STACKPOWER_POSTGRES_HOST",
    "STACKPOWER_POSTGRES_PORT",
    "STACKPOWER_POSTGRES_USER",
    "STACKPOWER_POSTGRES_PASSWORD",
    "STACKPOWER_POSTGRES_DATABASE",
    "STACKPOWER_POSTGRES_TABLES",
    "STACKPOWER_POSTGRES_CA",
];

pub fn enabled() -> bool {
    env::var("STACKPOWER_POSTGRES_ENABLED").as_deref() == Ok("1")
}
pub fn access_configured() -> bool {
    env::var("STACKPOWER_POSTGRES_ACCESS_TOKEN")
        .map(|s| (24..=1024).contains(&s.len()))
        .unwrap_or(false)
}
pub fn authorized(actual: &str) -> bool {
    let Ok(expected) = env::var("STACKPOWER_POSTGRES_ACCESS_TOKEN") else {
        return false;
    };
    if !(24..=1024).contains(&expected.len()) || actual.len() > 1024 {
        return false;
    }
    let (a, b) = (expected.as_bytes(), actual.as_bytes());
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}
fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 63
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn valid_table(value: &str) -> bool {
    let mut parts = value.split('.');
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if identifier(a) && identifier(b))
}
pub fn allowed_tables() -> Result<Vec<String>, &'static str> {
    let raw = env::var("STACKPOWER_POSTGRES_TABLES").unwrap_or_default();
    let tables: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let unique: std::collections::HashSet<_> = tables.iter().collect();
    if tables.is_empty()
        || tables.len() > 20
        || unique.len() != tables.len()
        || tables.iter().any(|s| !valid_table(s))
    {
        return Err("Configure 1–20 distinct schema.table names in STACKPOWER_POSTGRES_TABLES.");
    }
    Ok(tables)
}
pub enum AgentAction<'a> {
    Tables,
    Test,
    Read(&'a str),
    Help,
}
/// Any mention of PostgreSQL is intercepted locally, never sent to the model.
pub fn agent_action(question: &str) -> Option<AgentAction<'_>> {
    let parts: Vec<_> = question.split_whitespace().collect();
    if !question
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w.eq_ignore_ascii_case("postgres") || w.eq_ignore_ascii_case("postgresql"))
    {
        return None;
    }
    let is_prefix = parts.first().is_some_and(|s| {
        s.eq_ignore_ascii_case("postgres") || s.eq_ignore_ascii_case("postgresql")
    });
    if !is_prefix {
        return Some(AgentAction::Help);
    }
    match parts.as_slice() {
        [_, verb] if verb.eq_ignore_ascii_case("tables") => Some(AgentAction::Tables),
        [_, verb] if verb.eq_ignore_ascii_case("test") => Some(AgentAction::Test),
        [_, verb, table] if verb.eq_ignore_ascii_case("read") && valid_table(table) => {
            Some(AgentAction::Read(table))
        }
        _ => Some(AgentAction::Help),
    }
}
#[derive(Debug)]
pub struct ResultData {
    pub table: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}
fn unhex(s: &str) -> Result<String, &'static str> {
    if s.len() % 2 != 0 || !s.is_ascii() || s.len() > 4096 {
        return Err("Invalid PostgreSQL response.");
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid PostgreSQL response.")?;
    String::from_utf8(bytes).map_err(|_| "Invalid PostgreSQL response.")
}
fn parse(bytes: &[u8], target: Option<&str>) -> Result<ResultData, &'static str> {
    if bytes.len() > 1_100_000 {
        return Err("PostgreSQL response is too large.");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Invalid PostgreSQL response.")?;
    let mut lines = text.lines();
    let header = lines
        .next()
        .ok_or("The PostgreSQL adapter did not respond.")?
        .split('\t')
        .map(unhex)
        .collect::<Result<Vec<_>, _>>()?;
    if header.first().map(String::as_str) == Some("ERROR") {
        return Err(match header.get(1).map(String::as_str) {
            Some("DRIVER_MISSING") => "Psycopg is not installed in the configured Python environment.",
            Some("CONFIG") => "Invalid PostgreSQL configuration. Check the host, non-admin user, password, database and table allowlist.",
            Some("TLS_CONFIG") => "A trusted CA certificate is required for verified PostgreSQL TLS.",
            Some("NOT_ALLOWED") => "This table is not on the approved allowlist.",
            Some("CONNECT") => "PostgreSQL connection failed. Check the server, credentials, network and verified TLS settings.",
            Some("ROLE") => "The connection must be read-only and use a non-superuser role that cannot bypass row-level security.",
            Some("TABLE") => "The approved base table was not found or is not visible to this user.",
            Some("COLUMNS") => "The table has no accessible columns or exceeds the 20-column limit.",
            Some("QUERY") => "PostgreSQL could not complete the read. Check table privileges and server limits.",
            _ => "The PostgreSQL adapter failed.",
        });
    }
    if header.len() != 3 || header[0] != "OK" {
        return Err("Invalid PostgreSQL response.");
    }
    if target.is_none() {
        if header[1] != "connection" || header[2] != "verified-read-only" || lines.next().is_some()
        {
            return Err("Invalid PostgreSQL response.");
        }
        return Ok(ResultData {
            table: String::new(),
            columns: vec![],
            rows: vec![],
            truncated: false,
        });
    }
    if Some(header[1].as_str()) != target
        || !["complete", "truncated"].contains(&header[2].as_str())
    {
        return Err("Invalid PostgreSQL response.");
    }
    let fields = lines
        .next()
        .ok_or("Invalid PostgreSQL response.")?
        .split('\t')
        .map(unhex)
        .collect::<Result<Vec<_>, _>>()?;
    if fields.first().map(String::as_str) != Some("COLUMNS")
        || fields.len() < 2
        || fields.len() > 21
    {
        return Err("Invalid PostgreSQL response.");
    }
    let columns = fields[1..].to_vec();
    let mut rows = Vec::new();
    for line in lines {
        let fields = line.split('\t').map(unhex).collect::<Result<Vec<_>, _>>()?;
        if fields.first().map(String::as_str) != Some("ROW")
            || fields.len() != columns.len() + 1
            || rows.len() >= 20
        {
            return Err("Invalid PostgreSQL response.");
        }
        rows.push(fields[1..].to_vec());
    }
    Ok(ResultData {
        table: header[1].clone(),
        columns,
        rows,
        truncated: header[2] == "truncated",
    })
}
pub fn run(target: Option<&str>) -> Result<ResultData, &'static str> {
    if !enabled() {
        return Err("PostgreSQL is disabled. Configure it locally and restart the app.");
    }
    let tables = allowed_tables()?;
    if let Some(table) = target {
        if !tables.iter().any(|s| s == table) {
            return Err("This table is not on the approved allowlist.");
        }
    }
    let python = env::var("STACKPOWER_POSTGRES_PYTHON").unwrap_or_else(|_| "python3".into());
    let mut command = Command::new(python);
    command
        .args(["-I", "-c", PROBE])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear();
    if let Some(path) = env::var_os("PATH") {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    if let Some(root) = env::var_os("SYSTEMROOT") {
        command.env("SYSTEMROOT", root);
    }
    for key in ENV_KEYS {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Could not start the configured PostgreSQL Python interpreter.")?;
    let input = target
        .map(|s| format!("read {s}\n"))
        .unwrap_or_else(|| "test\n".to_string());
    if child
        .stdin
        .take()
        .ok_or("Could not send the PostgreSQL request.")?
        .write_all(input.as_bytes())
        .is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Could not send the PostgreSQL request.");
    }
    let output = child
        .wait_with_output()
        .map_err(|_| "The PostgreSQL adapter failed.")?;
    let parsed = parse(&output.stdout, target);
    if !output.status.success() && parsed.is_ok() {
        return Err("The PostgreSQL adapter failed.");
    }
    parsed
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> String {
        s.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
    #[test]
    fn postgres_commands_are_explicit_and_never_sql() {
        assert!(matches!(
            agent_action("postgres read public.products"),
            Some(AgentAction::Read("public.products"))
        ));
        assert!(matches!(
            agent_action("postgres read public.products;DROP"),
            Some(AgentAction::Help)
        ));
        assert!(matches!(
            agent_action("what about postgres?"),
            Some(AgentAction::Help)
        ));
        assert!(agent_action("what is postage?").is_none());
        assert!(!valid_table("public.products;drop"));
    }
    #[test]
    fn parse_bounded_results_and_reject_bad_shapes() {
        let text = format!(
            "{}\t{}\t{}\n{}\t{}\n{}\t{}\n",
            hex("OK"),
            hex("public.items"),
            hex("complete"),
            hex("COLUMNS"),
            hex("name"),
            hex("ROW"),
            hex("<unsafe>")
        );
        let r = parse(text.as_bytes(), Some("public.items")).unwrap();
        assert_eq!(r.rows[0][0], "<unsafe>");
        assert!(parse(text.as_bytes(), Some("public.other")).is_err());
    }
}

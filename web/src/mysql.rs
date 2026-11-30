//! Server-side, explicitly enabled MySQL/MariaDB metadata discovery.
//! Database credentials are passed to the optional PyMySQL probe via environment,
//! never interpolated into SQL, supplied in the browser, or written to disk.
use std::{
    env,
    process::{Command, Stdio},
};
const PROBE: &str = include_str!("../mysql_probe.py");
const ENV_KEYS: &[&str] = &[
    "STACKPOWER_MYSQL_HOST",
    "STACKPOWER_MYSQL_PORT",
    "STACKPOWER_MYSQL_USER",
    "STACKPOWER_MYSQL_PASSWORD",
    "STACKPOWER_MYSQL_DATABASE",
    "STACKPOWER_MYSQL_TABLES",
    "STACKPOWER_MYSQL_CHARSET",
    "STACKPOWER_MYSQL_CA",
];

pub fn enabled() -> bool {
    env::var("STACKPOWER_MYSQL_ENABLED").as_deref() == Ok("1")
}
pub fn access_configured() -> bool {
    env::var("STACKPOWER_MYSQL_ACCESS_TOKEN")
        .map(|x| x.len() >= 24)
        .unwrap_or(false)
}
fn equal_constant_time(expected: &str, actual: &str) -> bool {
    let a = expected.as_bytes();
    let b = actual.as_bytes();
    let mut difference = a.len() ^ b.len();
    for index in 0..a.len().max(b.len()) {
        difference |=
            usize::from(a.get(index).copied().unwrap_or(0) ^ b.get(index).copied().unwrap_or(0));
    }
    difference == 0
}
pub fn authorized(token: &str) -> bool {
    match env::var("STACKPOWER_MYSQL_ACCESS_TOKEN") {
        Ok(expected) if expected.len() >= 24 && token.len() <= 1024 => {
            equal_constant_time(&expected, token)
        }
        _ => false,
    }
}
#[derive(Debug)]
pub struct Column {
    pub table: String,
    pub name: String,
    pub kind: String,
    pub nullable: String,
}
#[derive(Debug)]
pub struct Metadata {
    pub database: String,
    pub columns: Vec<Column>,
    pub truncated: bool,
}
fn unhex(s: &str) -> Result<String, &'static str> {
    if s.len() % 2 != 0 || !s.is_ascii() || s.len() > 4096 {
        return Err("Invalid probe response.");
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid probe response.")?;
    String::from_utf8(bytes).map_err(|_| "Invalid probe response.")
}
fn parse_probe(bytes: &[u8]) -> Result<Metadata, &'static str> {
    if bytes.len() > 512_000 {
        return Err("Probe response is too large.");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Invalid probe response.")?;
    let mut rows = text.lines();
    let header = rows
        .next()
        .ok_or("The MySQL probe did not return a response.")?
        .split('\t')
        .map(unhex)
        .collect::<Result<Vec<_>, _>>()?;
    if header.first().map(String::as_str) == Some("ERROR") {
        return Err(match header.get(1).map(String::as_str) {
            Some("DRIVER_MISSING")=>"PyMySQL is not installed in the configured Python environment.",
            Some("CONFIG")=>"Invalid MySQL configuration: check database, non-root user, non-empty password and table allowlist.",
            Some("TLS_REQUIRED")=>"A CA certificate is required for non-loopback MySQL connections.",
            Some("TLS_CONFIG")=>"The configured CA certificate could not be loaded.",
            Some("CONNECT")=>"MySQL connection failed. Check host, port, credentials, server availability and TLS settings.",
            Some("QUERY")=>"MySQL connected, but metadata could not be read with this account.",
            _=>"The MySQL probe failed.",
        });
    }
    if header.len() != 3
        || header[0] != "OK"
        || !["complete", "truncated"].contains(&header[2].as_str())
    {
        return Err("Invalid probe response.");
    }
    let mut columns = Vec::new();
    for line in rows {
        let fields = line.split('\t').map(unhex).collect::<Result<Vec<_>, _>>()?;
        if fields.len() != 5 || fields[0] != "COLUMN" || columns.len() >= 200 {
            return Err("Invalid probe response.");
        }
        columns.push(Column {
            table: fields[1].clone(),
            name: fields[2].clone(),
            kind: fields[3].clone(),
            nullable: fields[4].clone(),
        });
    }
    Ok(Metadata {
        database: header[1].clone(),
        columns,
        truncated: header[2] == "truncated",
    })
}
pub fn probe() -> Result<Metadata, &'static str> {
    if !enabled() {
        return Err("MySQL is disabled. Configure it locally and restart the app.");
    }
    let executable = env::var("STACKPOWER_MYSQL_PYTHON").unwrap_or_else(|_| "python3".into());
    let mut command = Command::new(executable);
    command
        .arg("-I")
        .arg("-c")
        .arg(PROBE)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear();
    // PATH is needed to resolve the configured interpreter; no other app secrets are inherited.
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
    let output = command
        .output()
        .map_err(|_| "Could not start the configured Python interpreter.")?;
    let parsed = parse_probe(&output.stdout);
    if !output.status.success() && parsed.is_ok() {
        return Err("The MySQL probe failed.");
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
    fn parses_metadata_and_escapes_protocol() {
        let body = format!(
            "{}\t{}\t{}\n{}\t{}\t{}\t{}\t{}\n",
            hex("OK"),
            hex("demo"),
            hex("complete"),
            hex("COLUMN"),
            hex("clients"),
            hex("nom"),
            hex("varchar(20)"),
            hex("YES")
        );
        let m = parse_probe(body.as_bytes()).unwrap();
        assert_eq!(m.database, "demo");
        assert_eq!(m.columns[0].name, "nom");
        assert!(!m.truncated);
    }
    #[test]
    fn returns_sanitized_errors() {
        let body = format!("{}\t{}\n", hex("ERROR"), hex("CONNECT"));
        assert!(parse_probe(body.as_bytes())
            .unwrap_err()
            .contains("connection failed"));
        assert!(parse_probe(b"not hex").is_err());
    }
    #[test]
    fn token_comparison_checks_length_and_content() {
        assert!(equal_constant_time("long-secret", "long-secret"));
        assert!(!equal_constant_time("long-secret", "long-secreu"));
        assert!(!equal_constant_time("long-secret", "long-secretx"));
    }
}

//! Opt-in local Gmail/WhatsApp API adapter and one-time approval store.
use std::{
    collections::HashMap,
    env,
    io::Write,
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
const BRIDGE: &str = include_str!("../communications_bridge.py");
const ENV_KEYS: &[&str] = &[
    "GMAIL_CLIENT_ID",
    "GMAIL_CLIENT_SECRET",
    "STACKPOWER_GMAIL_DIR",
    "WHATSAPP_ACCESS_TOKEN",
    "WHATSAPP_PHONE_NUMBER_ID",
    "WHATSAPP_GRAPH_VERSION",
];

pub fn enabled() -> bool {
    env::var("STACKPOWER_COMMUNICATIONS_ENABLED").as_deref() == Ok("1")
}
pub fn email_enabled() -> bool {
    enabled() && env::var("STACKPOWER_ALLOW_EMAIL_SEND").as_deref() == Ok("1")
}
pub fn whatsapp_enabled() -> bool {
    enabled() && env::var("STACKPOWER_ALLOW_WHATSAPP_SEND").as_deref() == Ok("1")
}
pub fn access_configured() -> bool {
    env::var("STACKPOWER_COMMUNICATIONS_TOKEN")
        .map(|x| x.len() >= 24 && x.len() <= 1024)
        .unwrap_or(false)
}
pub fn authorized(actual: &str) -> bool {
    let expected = env::var("STACKPOWER_COMMUNICATIONS_TOKEN").unwrap_or_default();
    if !enabled() || expected.len() < 24 || expected.len() > 1024 || actual.len() > 1024 {
        return false;
    }
    let a = expected.as_bytes();
    let b = actual.as_bytes();
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}
fn hex(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn unhex(value: &str) -> Result<String, &'static str> {
    if value.len() % 2 != 0 || !value.is_ascii() || value.len() > 400_000 {
        return Err("Invalid communications response.");
    }
    let bytes = (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid communications response.")?;
    String::from_utf8(bytes).map_err(|_| "Invalid communications response.")
}
fn call(
    action: &str,
    fields: &[(&str, &str)],
    port: u16,
) -> Result<Vec<Vec<String>>, &'static str> {
    let python = env::var("STACKPOWER_COMMUNICATIONS_PYTHON").unwrap_or_else(|_| "python3".into());
    let mut cmd = Command::new(python);
    cmd.arg("-I")
        .arg("-c")
        .arg(BRIDGE)
        .arg(action)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear();
    if let Some(path) = env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    #[cfg(windows)]
    if let Some(root) = env::var_os("SYSTEMROOT") {
        cmd.env("SYSTEMROOT", root);
    }
    for key in ENV_KEYS {
        if let Some(value) = env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd.env(
        "SP_GMAIL_REDIRECT",
        format!("http://127.0.0.1:{port}/gmail/callback"),
    );
    let mut child = cmd
        .spawn()
        .map_err(|_| "Could not start the communications Python bridge.")?;
    let input = fields
        .iter()
        .map(|(key, value)| format!("{key}\t{}\n", hex(value)))
        .collect::<String>();
    if child
        .stdin
        .take()
        .ok_or("Communications bridge failed.")?
        .write_all(input.as_bytes())
        .is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Communications bridge failed.");
    }
    let output = child
        .wait_with_output()
        .map_err(|_| "Communications bridge failed.")?;
    if !output.status.success() || output.stdout.len() > 1_000_000 {
        return Err("Communications bridge failed.");
    }
    let text =
        std::str::from_utf8(&output.stdout).map_err(|_| "Invalid communications response.")?;
    let rows: Vec<Vec<String>> = text
        .lines()
        .map(|line| line.split('\t').map(unhex).collect())
        .collect::<Result<_, _>>()?;
    let first = rows.first().ok_or("Communications bridge failed.")?;
    match first.first().map(String::as_str) {
        Some("OK") => Ok(rows),
        Some("ERROR") => Err(match first.get(1).map(String::as_str) {
            Some("CONFIG") => "Gmail OAuth is not configured. Check the local client ID and secret.",
            Some("NOT_CONNECTED") => "Gmail is not connected. Connect it in Integrations.",
            Some("STATE") => "Google authorization expired or was invalid. Start the connection again.",
            Some("SCOPE") => "Google did not grant both required permissions or a refresh token. Reconnect and approve both permissions.",
            Some("WA_CONFIG") => "WhatsApp Business is not configured. Check the phone number ID and access token.",
            Some("INPUT") => "Invalid recipient or message.",
            Some("SEND_UNKNOWN") => "Delivery is unknown. Check Gmail Sent or WhatsApp before retrying to avoid duplicates.",
            Some("NETWORK") => "The provider could not be reached or rejected the request. Check the configuration and connection.",
            _ => "The communications request failed.",
        }),
        _ => Err("Invalid communications response."),
    }
}
pub fn start(port: u16) -> Result<String, &'static str> {
    let rows = call("start", &[], port)?;
    let url = rows[0].get(1).ok_or("Invalid communications response.")?;
    if !url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?")
        || url.contains(['\r', '\n'])
    {
        return Err("Invalid authorization URL.");
    }
    Ok(url.clone())
}
pub fn callback(port: u16, state: &str, code: &str) -> Result<(), &'static str> {
    call("callback", &[("state", state), ("code", code)], port).map(|_| ())
}
pub fn disconnect(port: u16) -> Result<(), &'static str> {
    call("disconnect", &[], port).map(|_| ())
}
#[derive(Debug)]
pub struct Mail {
    pub from: String,
    pub subject: String,
    pub date: String,
    pub body: String,
}
pub fn inbox(port: u16) -> Result<Vec<Mail>, &'static str> {
    let rows = call("inbox", &[], port)?;
    let mut mail = Vec::new();
    for row in rows.iter().skip(1) {
        if let [kind, from, subject, date, body] = row.as_slice() {
            if kind != "MAIL" || mail.len() >= 5 {
                return Err("Invalid communications response.");
            }
            mail.push(Mail {
                from: from.clone(),
                subject: subject.clone(),
                date: date.clone(),
                body: body.clone(),
            });
        } else {
            return Err("Invalid communications response.");
        }
    }
    Ok(mail)
}
#[derive(Clone)]
pub enum Pending {
    Email {
        to: String,
        subject: String,
        body: String,
    },
    WhatsApp {
        to: String,
        body: String,
    },
}
impl Pending {
    pub fn valid(&self) -> bool {
        match self {
            Self::Email { to, subject, body } => {
                to.len() <= 254
                    && to.is_ascii()
                    && !to.contains(['\r', '\n', ' ', '<', '>'])
                    && to
                        .split_once('@')
                        .map(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'))
                        .unwrap_or(false)
                    && !subject.trim().is_empty()
                    && subject.len() <= 200
                    && !subject.contains(['\r', '\n'])
                    && !body.trim().is_empty()
                    && body.len() <= 10000
            }
            Self::WhatsApp { to, body } => {
                (8..=15).contains(&to.len())
                    && to.bytes().all(|b| b.is_ascii_digit())
                    && !to.starts_with('0')
                    && !body.trim().is_empty()
                    && body.len() <= 4096
            }
        }
    }
    pub fn allowed(&self) -> bool {
        match self {
            Self::Email { .. } => email_enabled(),
            Self::WhatsApp { .. } => whatsapp_enabled(),
        }
    }
    pub fn send(&self, port: u16) -> Result<(), &'static str> {
        if !self.allowed() || !self.valid() {
            return Err("Real sending is disabled or the message is invalid.");
        }
        match self {
            Self::Email { to, subject, body } => call(
                "email",
                &[("to", to), ("subject", subject), ("body", body)],
                port,
            ),
            Self::WhatsApp { to, body } => call("whatsapp", &[("to", to), ("body", body)], port),
        }
        .map(|_| ())
    }
}
#[derive(Default)]
pub struct Approvals(Mutex<HashMap<String, (Instant, Pending)>>);
impl Approvals {
    pub fn create(&self, pending: Pending, port: u16) -> Result<String, &'static str> {
        if !pending.valid() {
            return Err("Invalid recipient or message.");
        }
        if !pending.allowed() {
            return Err("Real sending is disabled. Enable it in server configuration before preparing a message.");
        }
        let nonce = call("nonce", &[], port)?
            .first()
            .and_then(|r| r.get(1))
            .cloned()
            .ok_or("Could not create approval.")?;
        let mut approvals = self.0.lock().map_err(|_| "Approval service unavailable.")?;
        approvals.retain(|_, (when, _)| when.elapsed() < Duration::from_secs(300));
        if approvals.len() >= 100 {
            return Err("Too many pending approvals.");
        }
        approvals.insert(nonce.clone(), (Instant::now(), pending));
        Ok(nonce)
    }
    pub fn take(&self, nonce: &str) -> Result<Pending, &'static str> {
        let mut approvals = self.0.lock().map_err(|_| "Approval service unavailable.")?;
        let (when, pending) = approvals
            .remove(nonce)
            .ok_or("Approval is invalid, expired, or already used.")?;
        if when.elapsed() >= Duration::from_secs(300) {
            return Err("Approval expired. Prepare the message again.");
        }
        Ok(pending)
    }
}
/// Only intentionally narrow commands are intercepted; no email text goes to an LLM.
pub fn inbox_intent(q: &str) -> bool {
    let q = q.to_lowercase();
    let asks_read = [
        "read",
        "show",
        "check",
        "latest",
        "lire",
        "voir",
        "consulter",
        "derniers",
    ]
    .iter()
    .any(|w| q.contains(w));
    asks_read
        && [
            "inbox",
            "mail",
            "boîte de réception",
            "boite de reception",
            "courriel",
        ]
        .iter()
        .any(|w| q.contains(w))
}
pub fn compose_intent(q: &str) -> bool {
    let q = q.to_lowercase();
    (q.contains("email") || q.contains("e-mail") || q.contains("mail") || q.contains("courriel"))
        && (q.contains("send") || q.contains("envoy"))
}
/// Optional explicit fields; missing or ambiguous values remain blank for review.
pub fn agent_email_fields(q: &str) -> (String, String, String) {
    let lower = q.to_ascii_lowercase();
    let Some(subject_pos) = lower.find("subject:") else {
        return Default::default();
    };
    let Some(relative_message_pos) = lower[subject_pos + 8..].find("message:") else {
        return Default::default();
    };
    let message_pos = subject_pos + 8 + relative_message_pos;
    let before = &q[..subject_pos];
    let before_lower = &lower[..subject_pos];
    let to_pos = before_lower
        .rfind("to:")
        .map(|p| p + 3)
        .or_else(|| before_lower.rfind(" to ").map(|p| p + 4));
    let Some(to_pos) = to_pos else {
        return Default::default();
    };
    (
        before[to_pos..].trim().to_owned(),
        q[subject_pos + 8..message_pos].trim().to_owned(),
        q[message_pos + 8..].trim().to_owned(),
    )
}

pub fn personal_link(to: &str, body: &str) -> Result<String, &'static str> {
    if !(8..=15).contains(&to.len())
        || !to.bytes().all(|b| b.is_ascii_digit())
        || to.starts_with('0')
        || body.trim().is_empty()
        || body.len() > 4096
    {
        return Err(
            "Use 8–15 digits with country code and a non-empty message (up to 4,096 bytes).",
        );
    }
    Ok(format!(
        "https://wa.me/{to}?text={}",
        crate::views::url(body)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whatsapp_links_encode_untrusted_text() {
        let link = personal_link("21612345678", "Hi & <friend>\nمرحبا").unwrap();
        assert!(link.starts_with("https://wa.me/21612345678?text="));
        assert!(link.contains("%26"));
        assert!(!link.contains('<'));
        assert!(personal_link("+21612345678", "hi").is_err());
        assert!(personal_link("21612345678", "").is_err());
    }
    #[test]
    fn agent_email_parsing_is_explicit_and_local() {
        assert!(inbox_intent("Please read my inbox"));
        assert!(inbox_intent("show latest emails"));
        assert!(compose_intent("send an email"));
        assert_eq!(
            agent_email_fields("send email to a@example.com subject: Bonjour message: Salut"),
            ("a@example.com".into(), "Bonjour".into(), "Salut".into())
        );
        assert_eq!(
            agent_email_fields("send email to someone"),
            Default::default()
        );
    }
    #[test]
    fn approval_nonce_is_single_use_and_expires() {
        let approvals = Approvals::default();
        let msg = Pending::Email {
            to: "a@example.com".into(),
            subject: "Hello".into(),
            body: "World".into(),
        };
        assert!(msg.valid());
        approvals
            .0
            .lock()
            .unwrap()
            .insert("once".into(), (Instant::now(), msg.clone()));
        assert!(approvals.take("once").is_ok());
        assert!(approvals.take("once").is_err());
        approvals.0.lock().unwrap().insert(
            "old".into(),
            (Instant::now() - Duration::from_secs(301), msg),
        );
        assert!(approvals.take("old").is_err());
        let injected = Pending::Email {
            to: "a@example.com\r\nBcc:x@example.com".into(),
            subject: "x".into(),
            body: "x".into(),
        };
        assert!(!injected.valid());
    }
}

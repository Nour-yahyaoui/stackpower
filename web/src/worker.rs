//! Small local-only client for the independently running document worker.
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    time::Duration,
};

pub struct Job {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub done: u32,
    pub total: u32,
    pub category: String,
    pub summary: String,
    pub preview: String,
    pub logs: Vec<(String, String)>,
}

fn decode_hex(s: &str) -> Option<String> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    let bytes: Vec<u8> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn request(method: &str, path: &str, body: &[u8]) -> Result<Vec<u8>, &'static str> {
    let token = std::env::var("STACKPOWER_WORKER_TOKEN").unwrap_or_default();
    if token.len() < 24 || !token.bytes().all(|b| (33..=126).contains(&b)) {
        return Err("Worker is not configured. Set STACKPOWER_WORKER_TOKEN in both services and start the worker; see README.");
    }
    let port = std::env::var("STACKPOWER_WORKER_PORT")
        .unwrap_or_else(|_| "8788".into())
        .parse::<u16>()
        .map_err(|_| "Invalid worker port.")?;
    let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let mut stream =
        TcpStream::connect_timeout(&address.into(), Duration::from_secs(2)).map_err(|_| {
            "Worker is offline. Start the standalone worker; Agent Chat remains available."
        })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| "Worker connection failed.")?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| "Worker connection failed.")?;
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Worker-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).map_err(|_| "Worker connection failed.")?;
    stream
        .write_all(body)
        .map_err(|_| "Could not send the request to the worker.")?;
    let mut bytes = Vec::new();
    stream
        .take(2_000_001)
        .read_to_end(&mut bytes)
        .map_err(|_| "Worker did not respond in time.")?;
    if bytes.len() > 8_000_000 {
        return Err("Worker response too large.");
    }
    let end = bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Invalid worker response.")?;
    let header = std::str::from_utf8(&bytes[..end]).map_err(|_| "Invalid worker response.")?;
    let status = header.lines().next().unwrap_or("");
    if !status.starts_with("HTTP/1.1 200 ") && !status.starts_with("HTTP/1.1 201 ") {
        return Err(if status.starts_with("HTTP/1.1 403 ") {
            "Worker rejected the connection. Check the shared token."
        } else if status.starts_with("HTTP/1.1 400 ") {
            "Worker rejected this file or action. Check its type, size, and job status."
        } else {
            "Worker request failed. Check its configuration and logs."
        });
    }
    Ok(bytes[end + 4..].to_vec())
}

pub fn snapshot() -> Result<Vec<Job>, &'static str> {
    let bytes = request("GET", "/snapshot", &[])?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid worker response.")?;
    let mut jobs: Vec<Job> = Vec::new();
    if !text.starts_with("WORKER\t1\n") {
        return Err("Incompatible worker response.");
    }
    for line in text.lines().skip(1) {
        let cols: Vec<_> = line.split('\t').collect();
        match cols.as_slice() {
            ["JOB", id, name, status, done, total, category, summary, preview] => jobs.push(Job {
                id: id.parse().map_err(|_| "Invalid worker response.")?,
                name: decode_hex(name).ok_or("Invalid worker response.")?,
                status: status.to_string(),
                done: done.parse().map_err(|_| "Invalid worker response.")?,
                total: total.parse().map_err(|_| "Invalid worker response.")?,
                category: decode_hex(category).ok_or("Invalid worker response.")?,
                summary: decode_hex(summary).ok_or("Invalid worker response.")?,
                preview: decode_hex(preview).ok_or("Invalid worker response.")?,
                logs: Vec::new(),
            }),
            ["LOG", id, created, message] => {
                let id: u64 = id.parse().map_err(|_| "Invalid worker response.")?;
                if let Some(job) = jobs.iter_mut().find(|j| j.id == id) {
                    job.logs.push((
                        decode_hex(created).ok_or("Invalid worker response.")?,
                        decode_hex(message).ok_or("Invalid worker response.")?,
                    ));
                }
            }
            _ => return Err("Invalid worker response."),
        }
    }
    Ok(jobs)
}
pub fn enqueue(name: &str, body: &[u8]) -> Result<(), &'static str> {
    request(
        "POST",
        &format!("/api/jobs?name={}", crate::views::url(name)),
        body,
    )
    .map(|_| ())
}
pub fn control(id: u64, action: &str) -> Result<(), &'static str> {
    if id == 0 || !["pause", "stop", "resume", "delete"].contains(&action) {
        return Err("Invalid job action.");
    }
    request("POST", &format!("/api/jobs/{id}/{action}"), &[]).map(|_| ())
}

/// Retrieve the latest 500 operation records without returning document text.
pub fn logs(id: u64) -> Result<(String, Vec<(String, String)>), &'static str> {
    let bytes = request("GET", &format!("/logs/{id}"), &[])?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid worker response.")?;
    let mut lines = text.lines();
    let name = lines
        .next()
        .and_then(|l| l.strip_prefix("LOGS\t"))
        .and_then(decode_hex)
        .ok_or("Invalid worker response.")?;
    let mut result = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        if let ["LOG", time, message] = fields.as_slice() {
            result.push((
                decode_hex(time).ok_or("Invalid worker response.")?,
                decode_hex(message).ok_or("Invalid worker response.")?,
            ));
        } else {
            return Err("Invalid worker response.");
        }
    }
    Ok((name, result))
}
pub fn unit(id: u64, index: u32) -> Result<(String, String, bool), &'static str> {
    let bytes = request("GET", &format!("/unit/{id}/{index}"), &[])?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid worker response.")?;
    let fields: Vec<_> = text.trim_end_matches('\n').split('\t').collect();
    if let ["UNIT", label, content, has_next] = fields.as_slice() {
        Ok((
            decode_hex(label).ok_or("Invalid worker response.")?,
            decode_hex(content).ok_or("Invalid worker response.")?,
            *has_next == "1",
        ))
    } else {
        Err("Invalid worker response.")
    }
}

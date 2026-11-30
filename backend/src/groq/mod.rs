use serde_json::{json, Value};
use std::{
    env,
    sync::atomic::{AtomicUsize, Ordering},
};

pub struct GroqClient {
    next: AtomicUsize,
    client: reqwest::Client,
}
impl GroqClient {
    pub fn new() -> Self {
        Self {
            next: AtomicUsize::new(0),
            client: reqwest::Client::new(),
        }
    }
    // Only server-side callers can use this client; API keys are never returned or logged.
    #[allow(dead_code)]
    pub async fn complete(&self, prompt: &str) -> Result<Option<String>, String> {
        let keys: Vec<(usize, String)> = (1..=4)
            .filter_map(|i| {
                env::var(format!("GROQ_API_KEY_{i}"))
                    .ok()
                    .filter(|k| !k.trim().is_empty())
                    .map(|k| (i, k))
            })
            .collect();
        if keys.is_empty() {
            return Ok(None);
        }
        let start = self.next.fetch_add(1, Ordering::Relaxed) % keys.len();
        for attempt in 0..keys.len() {
            let (index, key) = &keys[(start + attempt) % keys.len()];
            let model = env::var(format!("GROQ_MODEL_{index}"))
                .unwrap_or_else(|_| "llama-3.3-70b-versatile".into());
            eprintln!("Groq request using key index {index}");
            let response = self
                .client
                .post("https://api.groq.com/openai/v1/chat/completions")
                .bearer_auth(key)
                .json(&json!({"model":model,"messages":[{"role":"user","content":prompt}]}))
                .send()
                .await
                .map_err(|_| "Groq request failed".to_owned())?;
            if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                || response.status() == reqwest::StatusCode::UNAUTHORIZED
            {
                continue;
            }
            if !response.status().is_success() {
                return Err(format!("Groq returned status {}", response.status()));
            }
            let body: Value = response
                .json()
                .await
                .map_err(|_| "Invalid Groq response".to_owned())?;
            return Ok(body
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .map(str::to_owned));
        }
        Err("All configured Groq keys were rejected or rate limited".into())
    }
}

use std::env;

pub struct Config {
    pub port: u16,
    pub database_path: String,
}
impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("APP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            database_path: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "../data/stackpower.db".into())
                .trim_start_matches("sqlite://")
                .to_owned(),
        }
    }
}

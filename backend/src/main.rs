mod config;
mod db;
mod groq;
mod routes;
mod workflows;
use actix_web::{web, App, HttpServer};
use config::Config;
use db::Store;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env();
    let store = web::Data::new(
        Store::open(&config.database_path).map_err(|e| std::io::Error::other(e.to_string()))?,
    );
    let _groq = groq::GroqClient::new();
    println!(
        "StackPower API listening on http://0.0.0.0:{} (demo mode)",
        config.port
    );
    HttpServer::new(move || {
        App::new()
            .app_data(store.clone())
            .service(web::scope("/api").configure(routes::configure))
    })
    .bind(("0.0.0.0", config.port))?
    .run()
    .await
}

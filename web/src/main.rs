mod database;
mod demo;
mod model;
mod model_api;
mod mysql;
mod server;
mod views;

fn main() -> std::io::Result<()> {
    server::run()
}

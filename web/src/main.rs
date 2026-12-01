mod communications;
mod database;
mod demo;
mod model;
mod model_api;
mod mysql;
mod postgres;
mod server;
mod views;
mod worker;

fn main() -> std::io::Result<()> {
    server::run()
}

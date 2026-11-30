mod database;
mod demo;
mod model;
mod mysql;
mod server;
mod views;

fn main() -> std::io::Result<()> {
    server::run()
}

mod demo;
mod model;
mod server;
mod views;

fn main() -> std::io::Result<()> {
    server::run()
}

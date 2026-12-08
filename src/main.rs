mod acer;
mod app_rules;
mod cli;
mod ddc;
mod edid;
mod energy;
mod hdr;
mod idle;

mod gui;
mod hotkeys;
mod monitor;
mod osd;
mod pattern;
mod server;
mod solar;
mod tray;

fn main() {
    if let Err(err) = cli::run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

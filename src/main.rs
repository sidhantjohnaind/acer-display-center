fn main() {
    if let Err(err) = acer_monitor_cli::cli::run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

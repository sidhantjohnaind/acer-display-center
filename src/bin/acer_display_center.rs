#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn show_error(title: &str, msg: &str) {
    eprintln!("{title}: {msg}");
    #[cfg(windows)]
    unsafe {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let t: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().chain(Some(0)).collect();
        let m: Vec<u16> = std::ffi::OsStr::new(msg).encode_wide().chain(Some(0)).collect();
        MessageBoxW(0 as _, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("gui");

    match cmd {
        "tray" => {
            if let Err(err) = acer_monitor_cli::tray::run_tray() {
                show_error("Acer Display Center Tray Error", &err);
                std::process::exit(1);
            }
        }
        "report" => {
            let title = args.get(1).cloned().unwrap_or_else(|| "Report".to_string());
            let body = if args.get(2).map(|s| s.as_str()) == Some("--file") {
                if let Some(path) = args.get(3) {
                    let content = std::fs::read_to_string(path)
                        .unwrap_or_else(|e| format!("Failed to read report file '{path}': {e}"));
                    let _ = std::fs::remove_file(path);
                    content
                } else {
                    String::new()
                }
            } else {
                args.get(2).cloned().unwrap_or_default()
            };
            if let Err(err) = acer_monitor_cli::gui::run_report_gui(title, body) {
                show_error("Acer Display Center Report Error", &err);
                std::process::exit(1);
            }
        }
        "gui" | "app" | "flyout" => {
            if let Err(err) = acer_monitor_cli::gui::run_gui() {
                show_error("Acer Display Center Error", &err);
                std::process::exit(1);
            }
        }
        "--help" | "-h" | "help" => {
            println!("Acer Display Center\n\nUsage:\n  acer_display_center [gui|tray|report <title> <body>|report <title> --file <path>]");
        }
        other => {
            show_error(
                "Acer Display Center",
                &format!("Unknown subcommand '{other}'. Use 'gui', 'tray', or 'report'."),
            );
            std::process::exit(1);
        }
    }
}

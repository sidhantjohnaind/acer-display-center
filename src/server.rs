#[cfg(unix)]
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::fs::{FileTypeExt, PermissionsExt},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    time::Duration,
};

#[cfg(unix)]
const MAX_CMD_BYTES: u64 = 16 * 1024;

#[cfg(unix)]
pub fn socket_path() -> Result<PathBuf, String> {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(&runtime);
        if !runtime.is_empty() && p.is_absolute() && p.is_dir() {
            return Ok(p.join("acer_monitor.sock"));
        }
    }
    let home = std::env::var("HOME")
        .map(PathBuf::from)
        .map_err(|_| "Neither XDG_RUNTIME_DIR nor HOME is set".to_string())?;
    let dir = home.join(".cache").join("acer_monitor_cli");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create runtime dir '{}': {e}", dir.display()))?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("Failed to secure runtime dir '{}': {e}", dir.display()))?;
    Ok(dir.join("acer_monitor.sock"))
}

#[cfg(unix)]
fn is_allowed_ipc_command(cmd: &str) -> bool {
    matches!(
        cmd,
        "list"
            | "caps"
            | "get"
            | "set"
            | "brightness"
            | "contrast"
            | "volume"
            | "mute"
            | "preset"
            | "unlock"
            | "balance"
            | "diag"
            | "energy"
            | "blackboost"
            | "bb"
            | "input"
            | "info"
            | "scan"
            | "edid"
            | "sync"
            | "power"
            | "keylock"
            | "powerkey"
            | "indicator"
            | "od"
            | "aim"
            | "aimpoint"
            | "refreshnum"
            | "bluelight"
            | "gamma"
            | "colortemp"
            | "displaymode"
            | "colorspace"
            | "getbank"
            | "get-bluelight"
            | "get-gamma"
            | "get-colortemp"
            | "get-od"
            | "get-aim"
            | "get-blackboost"
            | "get-keylock"
            | "get-indicator"
            | "gain"
            | "rgb"
            | "red"
            | "green"
            | "blue"
            | "bias"
            | "hdr"
            | "sdr"
            | "sdr-brightness"
            | "sdr-white-level"
            | "hotkeys"
            | "fade"
    )
}

#[cfg(unix)]
fn read_bounded_line(stream: &mut UnixStream) -> Result<String, String> {
    let mut line = String::new();
    let limited = stream.take(MAX_CMD_BYTES);
    let mut reader = BufReader::new(limited);
    reader
        .read_line(&mut line)
        .map_err(|e| format!("Read error: {e}"))?;
    Ok(line.trim().to_string())
}

#[cfg(unix)]
pub fn run_server() -> Result<(), String> {
    let sock_path = socket_path()?;
    if Path::new(&sock_path).exists() || fs::symlink_metadata(&sock_path).is_ok() {
        let meta = fs::symlink_metadata(&sock_path)
            .map_err(|e| format!("Failed to stat socket '{}': {e}", sock_path.display()))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_socket() {
            return Err(format!(
                "Refusing to remove non-socket path '{}'",
                sock_path.display()
            ));
        }
        // Check if another daemon is already listening before removing stale socket
        if UnixStream::connect(&sock_path).is_ok() {
            return Err(format!(
                "Another daemon is already running on '{}'",
                sock_path.display()
            ));
        }
        let _ = fs::remove_file(&sock_path);
    }

    let listener = UnixListener::bind(&sock_path)
        .map_err(|e| format!("Failed to bind Unix socket at '{}': {e}", sock_path.display()))?;
    fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("Failed to chmod Unix socket '{}': {e}", sock_path.display()))?;

    println!("Acer Monitor Daemon running on Unix socket: {}", sock_path.display());
    println!("Send commands using: acer_monitor_cli send <command>");
    println!("Press Ctrl+C to stop daemon.");

    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

                let raw = match read_bounded_line(&mut stream) {
                    Ok(s) if !s.is_empty() => s,
                    _ => continue,
                };

                let args: Vec<String> = match serde_json::from_str::<Vec<String>>(&raw) {
                    Ok(v) if !v.is_empty() => v,
                    Ok(_) => continue,
                    Err(_) => {
                        let _ = stream.write_all(b"Error: Expected JSON argv array.\n");
                        continue;
                    }
                };

                let cmd_name = args[0].to_ascii_lowercase();
                if cmd_name == "stop" || cmd_name == "quit" {
                    let _ = stream.write_all(b"Daemon stopping.\n");
                    break;
                }

                if !is_allowed_ipc_command(&cmd_name) {
                    let msg = format!("Error: Command '{cmd_name}' is not permitted over IPC.\n");
                    let _ = stream.write_all(msg.as_bytes());
                    continue;
                }

                let output = crate::cli::dispatch_command(args)
                    .unwrap_or_else(|e| format!("Error: {e}"));
                let _ = stream.write_all(output.as_bytes());
            }
            Err(_) => continue,
        }
    }

    let _ = fs::remove_file(&sock_path);
    Ok(())
}

#[cfg(unix)]
pub fn send_command(cmd_args: &[String]) -> Result<String, String> {
    let sock_path = socket_path()?;
    if !sock_path.exists() {
        return Err(format!(
            "Daemon socket '{}' not found. Start the daemon first using 'acer_monitor_cli server'.",
            sock_path.display()
        ));
    }

    let mut stream = UnixStream::connect(&sock_path)
        .map_err(|e| format!("Failed to connect to daemon socket '{}': {e}", sock_path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut payload = serde_json::to_string(cmd_args)
        .map_err(|e| format!("Failed to serialize command: {e}"))?;
    payload.push('\n');
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| format!("Failed to send command to daemon: {e}"))?;
    let _ = stream.shutdown(std::net::Shutdown::Write);

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("Failed to read response from daemon: {e}"))?;

    Ok(response)
}

#[cfg(not(unix))]
pub fn run_server() -> Result<(), String> {
    Err("Daemon socket server mode is currently supported on Unix/Linux systems.".to_string())
}

#[cfg(not(unix))]
pub fn send_command(_cmd_args: &[String]) -> Result<String, String> {
    Err("Daemon socket mode is currently supported on Unix/Linux systems.".to_string())
}

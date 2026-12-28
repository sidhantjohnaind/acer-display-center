#[cfg(unix)]
use std::process::Command;

pub fn show_osd_banner(label: &str, current: u32, max: u32) {
    let max = max.max(1);
    let pct = ((u64::from(current) * 100) / u64::from(max)).min(100) as u32;
    let filled_blocks = ((pct as usize) * 15) / 100;
    let empty_blocks = 15usize.saturating_sub(filled_blocks);

    let bar = format!(
        "[{}{}] {}%",
        "█".repeat(filled_blocks),
        "░".repeat(empty_blocks),
        pct
    );

    let title = format!("Acer Display: {label}");

    #[cfg(unix)]
    {
        let replaced = Command::new("notify-send")
            .arg("-r")
            .arg("99123")
            .arg("-t")
            .arg("1500")
            .arg("-i")
            .arg("display")
            .arg(&title)
            .arg(&bar)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !replaced {
            // Older libnotify (< 0.8.0) does not support -r / --replace-id
            let _ = Command::new("notify-send")
                .arg("-t")
                .arg("1500")
                .arg("-i")
                .arg("display")
                .arg(&title)
                .arg(&bar)
                .status();
        }
    }

    println!("{title}\n{bar}");
}

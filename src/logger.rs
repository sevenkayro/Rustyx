use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init_logger(path: PathBuf) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut guard) = LOG_PATH.lock() {
        *guard = Some(path.clone());
    }
    let _ = OpenOptions::new().create(true).append(true).open(&path);
    log("INFO", "=== Rustyx started ===");

    // Capture any Rust panic verbatim into the log file
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        log("ERROR", &msg);
    }));
}

pub fn log(level: &str, message: &str) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{}][{}] {}\r\n", ts, level, message);

    if let Ok(guard) = LOG_PATH.lock() {
        if let Some(path) = guard.as_ref() {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = file.write_all(line.as_bytes());
            }
        }
    }
}

pub fn log_info(message: &str) {
    log("INFO", message);
}

pub fn log_error(message: &str) {
    log("ERROR", message);
}

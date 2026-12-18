//! A log file and crash report in the app's own folder, because a windowed Windows app has no
//! console: `%APPDATA%\Lorewright\lorewright.log`.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;

pub fn log_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("lorewright.log")
}

struct FileLog(Mutex<std::fs::File>);

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata())
            && let Ok(mut f) = self.0.lock()
        {
            let _ = writeln!(f, "[{}] {}: {}", r.level(), r.target(), r.args());
        }
    }
    fn flush(&self) {
        if let Ok(mut f) = self.0.lock() {
            let _ = f.flush();
        }
    }
}

/// Start logging to the file (fresh each run) and write any panic there before the app dies.
pub fn init() {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(file) = std::fs::File::create(&path) {
        let _ = log::set_boxed_logger(Box::new(FileLog(Mutex::new(file))));
        log::set_max_level(log::LevelFilter::Info);
    }
    log::info!("Lorewright {} starting", env!("CARGO_PKG_VERSION"));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let msg = format!("PANIC: {info}\n{bt}\n");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(log_path())
        {
            let _ = f.write_all(msg.as_bytes());
        }
        default(info);
    }));
}

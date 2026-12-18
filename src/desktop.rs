//! Desktop integration shared by the apps: game path menu entries, the Windows terminal and crash logs.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Number of crash logs kept. Older ones are deleted when a new one is written.
const KEPT_CRASH_LOGS: usize = 3;

/// A menu button with the current path below it in small unwrapped text. Returns true when clicked.
pub fn path_menu_entry(ui: &mut egui::Ui, label: &str, path: Option<&Path>) -> bool {
    let clicked = ui.button(label).clicked();
    let text = path.map_or_else(|| "not set".to_string(), |path| path.display().to_string());
    ui.add(egui::Label::new(egui::RichText::new(text).small().weak()).extend());
    clicked
}

/// Release builds on Windows use the GUI subsystem, so reconnect to the terminal that started the app to keep its output.
/// Does nothing when started by double click or on other systems.
pub fn attach_parent_console() {
    #[cfg(windows)]
    {
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(process_id: u32) -> i32;
        }
        // A failure only means there is no parent terminal to write to.
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Write one crash log into `dir` and delete all but the newest ones.
pub fn write_crash_log(dir: &Path, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = dir.join(format!("crash-{stamp:015}-{}.log", std::process::id()));
    fs::write(&path, text)?;
    let mut logs: Vec<PathBuf> = fs::read_dir(dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("crash-") && name.ends_with(".log"))
        })
        .collect();
    logs.sort();
    for old in logs.iter().rev().skip(KEPT_CRASH_LOGS) {
        fs::remove_file(old)?;
    }
    Ok(path)
}

/// Log every panic to `dir`, then run the previous panic hook.
pub fn install_crash_log(dir: PathBuf, app: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let text = format!("{app}\n{info}\n\n{backtrace}\n");
        if let Err(error) = write_crash_log(&dir, &text) {
            eprintln!("Failed to write the crash log: {error}");
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_crash_logs_are_kept() {
        let dir = std::env::temp_dir().join(format!("sas-ui-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "keep").unwrap();
        let written: Vec<PathBuf> = (0..5)
            .map(|index| {
                std::thread::sleep(std::time::Duration::from_millis(3));
                write_crash_log(&dir, &index.to_string()).unwrap()
            })
            .collect();
        assert_eq!(
            written.iter().map(|path| path.exists()).collect::<Vec<_>>(),
            [false, false, true, true, true]
        );
        assert!(dir.join("notes.txt").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}

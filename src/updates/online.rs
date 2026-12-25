//! Everything of the updates that uses the internet or replaces the program. Builds for Nexus Mods don't contain this file.

use super::{AppInfo, Download, Found, Release, for_build, is_newer, numbers, parse};
use egui::Context;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Tests build with another server in SAS_UPDATE_API.
const API: &str = match option_env!("SAS_UPDATE_API") {
    Some(server) => server,
    None => "https://api.github.com",
};
/// Far above the size of the apps, so a broken answer can't fill the memory.
const MAX_SIZE: u64 = 200 * 1024 * 1024;

/// The program to start after this one has closed.
static RESTART: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The versions in the latest release arrive here. Without internet nothing arrives.
pub fn check(ctx: Context, app: AppInfo) -> Receiver<Found> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        if let Some(found) = latest(app)
            && send.send(found).is_ok()
        {
            ctx.request_repaint();
        }
    });
    receive
}

/// Downloads a version and puts it in the place of this program. The running program is not affected.
/// The answer is the path of the program, to restart it.
pub fn install(ctx: Context, app: AppInfo, download: Download) -> Receiver<Result<PathBuf, String>> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        if send.send(run_install(app, &download)).is_ok() {
            ctx.request_repaint();
        }
    });
    receive
}

fn run_install(app: AppInfo, download: &Download) -> Result<PathBuf, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    if !program.is_file() {
        return Err("the program file was moved or replaced".to_string());
    }
    let package = get(app, &download.url, 600)
        .and_then(|mut answer| answer.body_mut().with_config().limit(MAX_SIZE).read_to_vec())
        .map_err(|error| error.to_string())?;
    let new = unpack(&package, &download.sha256, &program_name(app))?;
    replace(&program, &new).map_err(|error| format!("{}: {error}", program.display()))?;
    Ok(program)
}

fn get(app: AppInfo, url: &str, seconds: u64) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build();
    ureq::Agent::new_with_config(config)
        .get(url)
        .header("User-Agent", app.binary)
        .call()
}

fn latest(app: AppInfo) -> Option<Found> {
    let url = format!("{API}/repos/{}/releases/latest", app.repo);
    let mut answer = get(app, &url, 15).ok()?;
    read_answer(app, &answer.body_mut().read_to_string().ok()?)
}

pub(super) fn read_answer(app: AppInfo, json: &str) -> Option<Found> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = release["tag_name"].as_str()?.trim_start_matches('v');
    numbers(version)?;
    let mut releases = for_build(parse(release["body"].as_str().unwrap_or_default()), true);
    // The release decides what can be downloaded, whatever its text says.
    releases.retain(|release| !is_newer(&release.version, version));
    if releases.first().is_none_or(|release| release.version != version) {
        releases.insert(0, Release { version: version.to_string(), notes: Vec::new() });
    }
    let name = format!("{}-{}-github.zip", app.binary, std::env::consts::OS);
    let download = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|asset| asset["name"] == name.as_str())
        .and_then(|asset| {
            Some(Download {
                version: version.to_string(),
                url: asset["browser_download_url"].as_str()?.to_string(),
                sha256: asset["digest"].as_str()?.strip_prefix("sha256:")?.to_string(),
            })
        });
    Some(Found { releases, download })
}

fn program_name(app: AppInfo) -> String {
    format!("{}{}", app.binary, std::env::consts::EXE_SUFFIX)
}

/// Returns the program in the zip, if the zip is the one GitHub has.
fn unpack(package: &[u8], sha256: &str, name: &str) -> Result<Vec<u8>, String> {
    let found: String = Sha256::digest(package).iter().map(|byte| format!("{byte:02x}")).collect();
    if !found.eq_ignore_ascii_case(sha256) {
        return Err("the download is damaged".to_string());
    }
    let mut program = Vec::new();
    zip::ZipArchive::new(Cursor::new(package))
        .and_then(|mut archive| Ok(archive.by_name(name)?.take(MAX_SIZE).read_to_end(&mut program)?))
        .map_err(|error| error.to_string())?;
    if program.is_empty() {
        return Err("the download is empty".to_string());
    }
    Ok(program)
}

fn beside(program: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(program);
    name.push(ending);
    name.into()
}

/// The new file is complete before it takes the place of the program, so there is always a working one.
fn replace(program: &Path, new: &[u8]) -> std::io::Result<()> {
    let part = beside(program, &format!(".{}.new", std::process::id()));
    let result = write_program(&part, new, program).and_then(|()| swap(program, &part));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn write_program(part: &Path, new: &[u8], program: &Path) -> std::io::Result<()> {
    let mut file = fs::File::create(part)?;
    file.write_all(new)?;
    file.sync_all()?;
    fs::set_permissions(part, fs::metadata(program)?.permissions())
}

fn swap(program: &Path, part: &Path) -> std::io::Result<()> {
    if !cfg!(windows) {
        return fs::rename(part, program);
    }
    // Windows does not let a running program be overwritten, but it can be renamed. The next start deletes it.
    let old = beside(program, ".old");
    if old.exists() {
        fs::remove_file(&old)?;
    }
    fs::rename(program, &old)?;
    fs::rename(part, program).inspect_err(|_| {
        let _ = fs::rename(&old, program);
    })
}

/// Deletes the program that an update on Windows left behind. It can still be closing, so this tries for a while.
pub fn clean_up() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let old = beside(&program, ".old");
    if !cfg!(windows) || !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..20 {
            if fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Closes the window. The app starts again when it calls [`super::restart_if_asked`] after that.
pub fn restart(ctx: &Context, program: &Path) {
    if let Ok(mut restart) = RESTART.lock() {
        *restart = Some(program.to_path_buf());
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

pub fn restart_if_asked() {
    let program = RESTART.lock().ok().and_then(|mut restart| restart.take());
    if let Some(program) = program
        && let Err(error) = std::process::Command::new(&program).spawn()
    {
        eprintln!("Could not start {}: {error}", program.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zipped(name: &str, content: &[u8]) -> (Vec<u8>, String) {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(content).unwrap();
        let package = writer.finish().unwrap().into_inner();
        let sha256 = Sha256::digest(&package).iter().map(|byte| format!("{byte:02x}")).collect();
        (package, sha256)
    }

    #[test]
    fn only_the_right_download_is_unpacked() {
        let (package, sha256) = zipped("test", b"program");
        assert_eq!(unpack(&package, &sha256, "test").unwrap(), b"program");
        assert!(unpack(&package, &sha256, "other").is_err());
        assert!(unpack(&package[1..], &sha256, "test").is_err());
        assert!(unpack(&package, "", "test").is_err());
        let (empty, sha256) = zipped("test", b"");
        assert!(unpack(&empty, &sha256, "test").is_err());
    }

    #[test]
    fn program_is_replaced_and_keeps_its_permissions() {
        let folder = std::env::temp_dir().join(format!("sas-ui-replace-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("program");
        fs::write(&program, "old").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o751)).unwrap();
        }
        let before = fs::metadata(&program).unwrap().permissions();
        replace(&program, b"new").unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"new");
        assert_eq!(fs::metadata(&program).unwrap().permissions(), before);
        if !cfg!(windows) {
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        }
        assert!(replace(&folder.join("missing"), b"new").is_err());
        assert!(!folder.join("missing").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}

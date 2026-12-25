//! The changelog popup, the check for a newer version and installing it, shared by the apps.
//!
//! An app has its `CHANGELOG.md` built in. The GitHub release of a version starts with the same text, so the answer to
//! the one call that looks for a newer version also says what that version changes.
//!
//! Everything about newer versions needs the `updates` feature. Builds for Nexus Mods leave it out, because programs there
//! must not update themselves. They only have the changelog.

use egui::{Context, RichText, Ui};
use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[cfg(not(feature = "updates"))]
#[path = "offline.rs"]
mod online;
#[cfg(feature = "updates")]
mod online;

/// Whether this build can look for newer versions.
pub const UPDATES: bool = cfg!(feature = "updates");
/// Starts the changes that only matter to builds that can look for newer versions. Other builds leave them out.
const ONLINE_ONLY: &str = "GitHub version: ";
/// This many versions start expanded in the popup, the older ones are collapsed.
const OPEN_VERSIONS: usize = 3;
/// Changes listed when hovering the update button. The popup has all of them.
const HOVER_NOTES: usize = 10;

#[derive(Clone, Copy, Debug)]
pub struct AppInfo {
    pub name: &'static str,
    /// Repository on GitHub, as `owner/name`.
    pub repo: &'static str,
    /// File name of the program without `.exe`. The release has it in `<binary>-<linux, windows or macos>-github.zip`.
    pub binary: &'static str,
    pub version: &'static str,
    /// The text of `CHANGELOG.md`: a `## 1.2.3` line for every version, the newest first, with `- ` lines below it.
    pub changelog: &'static str,
    /// Where the user can change the answer about updates, shown below the questions.
    pub setting_hint: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
struct Release {
    version: String,
    notes: Vec<String>,
}

#[cfg_attr(not(feature = "updates"), allow(dead_code))]
struct Download {
    version: String,
    url: String,
    sha256: String,
}

/// What the latest release on GitHub has.
struct Found {
    releases: Vec<Release>,
    download: Option<Download>,
}

enum Install {
    /// Nothing was found, or it was not allowed yet.
    Waiting(Option<Download>),
    Running(String, Receiver<Result<PathBuf, String>>),
    /// The new version is in place and starts the next time. Has the path of the program.
    Done(String, PathBuf),
    Failed(String),
}

/// The settings of an app this needs. The app saves them.
pub struct UpdateSettings<'a> {
    /// Look for a newer version on start. None until the user has answered.
    pub check: &'a mut Option<bool>,
    /// Install a newer version without asking again. None until the user has answered.
    pub install: &'a mut Option<bool>,
    /// The version whose changelog the user has seen.
    pub last_version: &'a mut Option<String>,
}

pub struct Updates {
    app: AppInfo,
    /// The newest first. Versions that can be downloaded are added in front of the built in ones.
    releases: Vec<Release>,
    /// Set once the check was started, so GitHub is asked at most once per start.
    answer: Option<Receiver<Found>>,
    /// How many of the releases are newer than the app.
    newer: usize,
    install: Install,
    popup_open: bool,
    confirm_restart: bool,
}

/// Call this after the window has closed. It starts the new version when the user asked to restart.
pub fn restart_if_asked() {
    online::restart_if_asked();
}

/// Whether [`Updates::show`] still has a question for the user.
pub fn has_update_question(check: Option<bool>, install: Option<bool>) -> bool {
    UPDATES && (check.is_none() || check == Some(true) && install.is_none())
}

impl Updates {
    /// `last_version` is the version whose changelog the user has seen. The popup opens when the app is newer than that.
    pub fn new(app: AppInfo, last_version: Option<&str>) -> Self {
        online::clean_up();
        let releases = for_build(parse(app.changelog), UPDATES);
        Self {
            app,
            releases,
            answer: None,
            newer: 0,
            install: Install::Waiting(None),
            popup_open: last_version.is_some_and(|last| is_newer(app.version, last)),
            confirm_restart: false,
        }
    }

    /// Call this every frame. It asks about updates until there are answers, looks for a newer version, installs it and
    /// shows the changelog. Nothing opens while `busy`, for when the app shows a dialog of its own.
    /// Returns true when one of the settings changed and has to be saved.
    pub fn show(&mut self, ctx: &Context, settings: UpdateSettings, busy: bool) -> bool {
        if UPDATES {
            self.update(ctx, *settings.check == Some(true), *settings.install == Some(true));
        }
        if busy {
            return false;
        }
        if has_update_question(*settings.check, *settings.install) {
            if settings.check.is_none() {
                *settings.check = self.ask_check(ctx);
                return settings.check.is_some();
            }
            *settings.install = self.ask_install(ctx);
            return settings.install.is_some();
        }
        if self.confirm_restart {
            self.ask_restart(ctx);
        } else if self.popup_open && self.popup(ctx) {
            self.popup_open = false;
            let seen = settings
                .last_version
                .as_deref()
                .is_some_and(|last| !is_newer(self.app.version, last));
            if !seen {
                *settings.last_version = Some(self.app.version.to_string());
                return true;
            }
        }
        false
    }

    fn update(&mut self, ctx: &Context, may_check: bool, may_install: bool) {
        if may_check && self.answer.is_none() {
            self.answer = Some(online::check(ctx.clone(), self.app));
        }
        if let Some(found) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            self.add_newer(found);
        }
        match &mut self.install {
            Install::Waiting(download) if may_check && may_install => {
                if let Some(download) = download.take() {
                    let version = download.version.clone();
                    self.install = Install::Running(version, online::install(ctx.clone(), self.app, download));
                }
            }
            Install::Running(version, result) => {
                if let Ok(result) = result.try_recv() {
                    self.install = match result {
                        Ok(program) => Install::Done(std::mem::take(version), program),
                        Err(error) => Install::Failed(error),
                    };
                }
            }
            _ => {}
        }
    }

    /// The button for a newer version, when there is one, and the one that opens the changelog.
    pub fn buttons(&mut self, ui: &mut Ui) {
        if let Some(version) = self.newest() {
            let color = ui.visuals().hyperlink_color;
            let text = match &self.install {
                Install::Running(version, _) => format!("Updating to {version}..."),
                Install::Done(version, _) => format!("Restart to use {version}"),
                _ => format!("Get {} {version}", self.app.name),
            };
            let running = matches!(self.install, Install::Running(..));
            let button = ui
                .add_enabled(!running, egui::Button::new(RichText::new(text).color(color)))
                .on_hover_ui(|ui| self.hover(ui))
                .on_disabled_hover_ui(|ui| self.hover(ui));
            if button.clicked() {
                if matches!(self.install, Install::Done(..)) {
                    self.confirm_restart = true;
                } else {
                    self.open_page(ui.ctx());
                }
            }
        }
        if ui
            .button("Changelog")
            .on_hover_text("Shows what changed in every version")
            .clicked()
        {
            self.popup_open = true;
        }
    }

    /// The settings for updates, or nothing in builds without them. Returns true when one was changed.
    pub fn checkboxes(ui: &mut Ui, check: &mut Option<bool>, install: &mut Option<bool>) -> bool {
        if !UPDATES {
            return false;
        }
        let mut may_check = *check == Some(true);
        let mut may_install = may_check && *install == Some(true);
        let check_changed = ui
            .checkbox(&mut may_check, "Check for updates on start")
            .on_hover_text("Makes 1 call to GitHub per start")
            .changed();
        let install_changed = ui
            .add_enabled(may_check, egui::Checkbox::new(&mut may_install, "Install updates automatically"))
            .on_hover_text("Downloads a newer version from GitHub and replaces this program with it")
            .changed();
        if check_changed {
            *check = Some(may_check);
        }
        if install_changed {
            *install = Some(may_install);
        }
        check_changed || install_changed
    }

    /// The newest version, if it is newer than the app.
    fn newest(&self) -> Option<&str> {
        (self.newer > 0).then(|| self.releases[0].version.as_str())
    }

    fn add_newer(&mut self, found: Found) {
        let mut newer: Vec<_> = found
            .releases
            .into_iter()
            .filter(|release| is_newer(&release.version, self.app.version))
            .collect();
        self.newer = newer.len();
        if self.newer > 0 {
            self.install = Install::Waiting(found.download);
        }
        newer.append(&mut self.releases);
        self.releases = newer;
    }

    fn open_page(&self, ctx: &Context) {
        let page = format!("https://github.com/{}/releases/latest", self.app.repo);
        ctx.open_url(egui::OpenUrl::new_tab(page));
    }

    fn ask_check(&self, ctx: &Context) -> Option<bool> {
        let text = format!(
            "{} can check for a newer version every time it starts. This makes 1 call to GitHub per start.",
            self.app.name
        );
        self.ask(ctx, "Check for updates?", &text, ["Check on start", "Don't check"])
    }

    fn ask_install(&self, ctx: &Context) -> Option<bool> {
        let text = format!(
            "When there is a newer version, {} can download it from GitHub and replace itself with it. It is used after the next start.",
            self.app.name
        );
        self.ask(ctx, "Install updates automatically?", &text, ["Install automatically", "Only tell me"])
    }

    fn ask(&self, ctx: &Context, title: &str, text: &str, [yes, no]: [&str; 2]) -> Option<bool> {
        let mut answer = None;
        egui::Modal::new(egui::Id::new(title)).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(title);
            ui.label(text);
            if let Some(hint) = self.app.setting_hint {
                ui.label(hint);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(yes).clicked() {
                    answer = Some(true);
                }
                if ui.button(no).clicked() {
                    answer = Some(false);
                }
            });
        });
        answer
    }

    fn ask_restart(&mut self, ctx: &Context) {
        let Install::Done(version, program) = &self.install else {
            self.confirm_restart = false;
            return;
        };
        let modal = egui::Modal::new(egui::Id::new("confirm_restart")).show(ctx, |ui| {
            ui.heading(format!("Restart to use {version}?"));
            ui.label("Unsaved changes will be lost.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    return true;
                }
                if ui.button("Restart").clicked() {
                    online::restart(ctx, program);
                    return true;
                }
                false
            })
            .inner
        });
        if modal.inner || modal.should_close() {
            self.confirm_restart = false;
        }
    }

    fn hover(&self, ui: &mut Ui) {
        ui.set_max_width(360.0);
        ui.strong("What changes:");
        let notes: Vec<_> = self.releases[..self.newer]
            .iter()
            .flat_map(|release| &release.notes)
            .collect();
        for text in notes.iter().take(HOVER_NOTES) {
            note(ui, text);
        }
        if notes.is_empty() {
            ui.label("The download page has the details.");
        } else if notes.len() > HOVER_NOTES {
            ui.weak(format!("and {} more, see Changelog", notes.len() - HOVER_NOTES));
        }
        match &self.install {
            Install::Waiting(_) => {
                ui.weak("Click to open the download page.");
            }
            Install::Running(..) => {}
            Install::Done(..) => {
                ui.weak("It is installed and will be used after the next start. Click to restart now.");
            }
            Install::Failed(error) => {
                ui.colored_label(ui.visuals().warn_fg_color, format!("It could not be installed: {error}"));
                ui.weak("Click to open the download page.");
            }
        }
    }

    /// Returns true when it was closed.
    fn popup(&mut self, ctx: &Context) -> bool {
        let screen = ctx.content_rect();
        let mut close = false;
        let mut restart = false;
        let modal = egui::Modal::new(egui::Id::new("changelog")).show(ctx, |ui| {
            ui.set_width(440.0_f32.min(screen.width() - 40.0));
            ui.heading(format!("What's new in {}", self.app.name));
            if let Some(version) = self.newest() {
                let state = match self.install {
                    Install::Done(..) => "installed and will be used after the next start",
                    Install::Running(..) => "being installed",
                    _ => "available",
                };
                ui.label(format!("Version {version} is {state}, you have {}.", self.app.version));
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 160.0).clamp(80.0, 380.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, release) in self.releases.iter().enumerate() {
                        self.release(ui, index, release);
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if let Install::Done(version, _) = &self.install {
                    restart = ui.button(format!("Restart to use {version}")).clicked();
                } else if let Some(version) = self.newest()
                    && !matches!(self.install, Install::Running(..))
                    && ui.button(format!("Download {version}")).clicked()
                {
                    self.open_page(ui.ctx());
                }
                close = ui.button("Close").clicked();
            });
        });
        self.confirm_restart |= restart;
        restart || close || modal.should_close()
    }

    fn release(&self, ui: &mut Ui, index: usize, release: &Release) {
        let mark = if index < self.newer {
            " (new)"
        } else if release.version == self.app.version {
            " (your version)"
        } else {
            ""
        };
        egui::CollapsingHeader::new(RichText::new(format!("{}{mark}", release.version)).strong())
            .id_salt(("changelog", &release.version))
            .default_open(index < OPEN_VERSIONS)
            .show(ui, |ui| {
                for text in &release.notes {
                    note(ui, text);
                }
                if release.notes.is_empty() {
                    ui.weak("The download page has the details.");
                }
            });
    }
}

fn note(ui: &mut Ui, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label("\u{2022}");
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Says what is wrong with the changelog of an app. The apps test this, so no version is released without an entry.
pub fn changelog_problem(app: &AppInfo) -> Option<String> {
    let releases = parse(app.changelog);
    let Some(first) = releases.first() else {
        return Some("the changelog has no versions".to_string());
    };
    if first.version != app.version {
        return Some(format!("the changelog starts with {}, but the version is {}", first.version, app.version));
    }
    if let Some(release) = releases.iter().find(|release| release.notes.is_empty()) {
        return Some(format!("{} has no changes", release.version));
    }
    releases
        .windows(2)
        .find(|pair| !is_newer(&pair[0].version, &pair[1].version))
        .map(|pair| format!("{} is above {}", pair[0].version, pair[1].version))
}

/// Keeps the changes that matter to a build with or without updates.
fn for_build(mut releases: Vec<Release>, updates: bool) -> Vec<Release> {
    for release in &mut releases {
        release.notes.retain(|note| updates || !note.starts_with(ONLINE_ONLY));
        for note in &mut release.notes {
            if let Some(text) = note.strip_prefix(ONLINE_ONLY) {
                *note = text.to_string();
            }
        }
    }
    releases.retain(|release| !release.notes.is_empty());
    releases
}

/// Reads the versions and their changes. Everything else is skipped, such as the text GitHub adds to a release.
fn parse(text: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if let Some(title) = line.strip_prefix("## ") {
            inside = numbers(title).is_some();
            if inside {
                releases.push(Release { version: title.to_string(), notes: Vec::new() });
            }
        } else if inside
            && let Some(note) = line.strip_prefix("- ")
            && let Some(release) = releases.last_mut()
        {
            release.notes.push(note.to_string());
        }
    }
    releases
}

fn is_newer(version: &str, than: &str) -> bool {
    match (numbers(version), numbers(than)) {
        (Some(version), Some(than)) => version.cmp(&than) == Ordering::Greater,
        _ => false,
    }
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, RawInput, Rect, vec2};

    const APP: AppInfo = AppInfo {
        name: "Test",
        repo: "nobody/test",
        binary: "test",
        version: "1.10.0",
        changelog: "# Changelog\n\n## 1.10.0\n- ten\n\n## 1.9.0\n- nine a\n- nine b\n\n## 1.8.0\n- eight\n\n## 1.7.0\n- seven\n",
        setting_hint: None,
    };

    fn versions(releases: &[Release]) -> Vec<&str> {
        releases.iter().map(|release| release.version.as_str()).collect()
    }

    #[cfg(feature = "updates")]
    use online::read_answer;

    /// What the workflow of the apps writes to the release, with the line GitHub adds.
    #[cfg(feature = "updates")]
    fn answer(tag: &str, body: &str) -> String {
        serde_json::json!({ "tag_name": tag, "body": body }).to_string()
    }

    fn texts(updates: &mut Updates, last: &mut Option<String>, events: Vec<Event>) -> (Vec<(String, Pos2)>, bool) {
        let ctx = Context::default();
        let mut saved = false;
        let mut drawn = Vec::new();
        // New popups are invisible in their first frame and headers need time to open.
        for step in 0..12 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                time: Some(f64::from(step)),
                events: if step == 11 { events.clone() } else { Vec::new() },
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                saved |= updates.show(
                    ui.ctx(),
                    UpdateSettings { check: &mut Some(false), install: &mut None, last_version: last },
                    false,
                );
            });
            output.textures_delta.clear();
            if step == 10 {
                drawn = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => Some((text.galley.text().to_string(), text.pos)),
                        _ => None,
                    })
                    .collect();
            }
        }
        (drawn, saved)
    }

    #[test]
    fn popup_opens_once_after_an_update() {
        assert!(!Updates::new(APP, None).popup_open);
        assert!(!Updates::new(APP, Some("1.10.0")).popup_open);
        assert!(!Updates::new(APP, Some("2.0.0")).popup_open);
        assert!(Updates::new(APP, Some("1.9.0")).popup_open);
        // Apps use this for users who come from a version without a changelog.
        assert!(Updates::new(APP, Some("0")).popup_open);

        let mut last = Some("1.9.0".to_string());
        let mut updates = Updates::new(APP, last.as_deref());
        let escape = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let (_, saved) = texts(&mut updates, &mut last, vec![escape]);
        assert!(saved && !updates.popup_open);
        assert_eq!(last.as_deref(), Some("1.10.0"));
    }

    #[test]
    fn popup_collapses_older_versions() {
        let mut last = Some("1.9.0".to_string());
        let (drawn, saved) = texts(&mut Updates::new(APP, last.as_deref()), &mut last, Vec::new());
        let shown = |wanted: &str| drawn.iter().any(|(text, _)| text == wanted);
        for text in ["ten", "nine a", "nine b", "eight", "1.10.0 (your version)", "1.7.0"] {
            assert!(shown(text), "{text} is missing in {drawn:?}");
        }
        assert!(!shown("seven"));
        assert!(!saved);
        assert_eq!(last.as_deref(), Some("1.9.0"));
    }

    #[cfg(feature = "updates")]
    #[test]
    fn newer_versions_come_first() {
        let body = "## 1.12.0\n- twelve\n\n<details>\n<summary>Older versions</summary>\n\n## 1.11.0\r\n- eleven\r\n\n## 1.10.0\n- ten\n\n</details>\n\n## What's Changed\n- a pull request\n\n**Full Changelog**: https://example.com";
        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(APP, &answer("v1.12.0", body)).unwrap());
        assert_eq!(updates.newest(), Some("1.12.0"));
        assert_eq!(versions(&updates.releases), ["1.12.0", "1.11.0", "1.10.0", "1.9.0", "1.8.0", "1.7.0"]);
        assert_eq!(updates.releases[1].notes, ["eleven"]);
        assert_eq!(updates.releases[2].notes, ["ten"]);

        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(APP, &answer("v1.10.0", "## 1.10.0\n- ten")).unwrap());
        assert_eq!(updates.newest(), None);
        assert_eq!(updates.releases.len(), 4);
    }

    #[cfg(feature = "updates")]
    #[test]
    fn releases_without_notes_still_count() {
        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(APP, &answer("v1.11.0", "**Full Changelog**: https://example.com")).unwrap());
        assert_eq!(updates.newest(), Some("1.11.0"));
        assert!(updates.releases[0].notes.is_empty());
        assert!(read_answer(APP, &answer("build-e696b0d", "")).is_none());
        assert!(read_answer(APP, "not json").is_none());
    }

    #[cfg(feature = "updates")]
    #[test]
    fn finds_the_download_for_this_system() {
        let name = format!("test-{}-github.zip", std::env::consts::OS);
        let answer = |name: &str, digest: serde_json::Value| {
            serde_json::json!({ "tag_name": "v1.11.0", "body": "", "assets": [
                { "name": name.replace("github", "nexus"), "browser_download_url": "wrong", "digest": "sha256:00" },
                { "name": name, "browser_download_url": "right", "digest": digest },
            ] })
            .to_string()
        };
        let download = |json: String| read_answer(APP, &json).unwrap().download;
        let found = download(answer(&name, "sha256:ab".into())).unwrap();
        assert_eq!((found.version.as_str(), found.url.as_str(), found.sha256.as_str()), ("1.11.0", "right", "ab"));
        assert!(download(answer("test-other-github.zip", "sha256:ab".into())).is_none());
        assert!(download(answer(&name, serde_json::Value::Null)).is_none(), "nothing is installed without a checksum");
    }

    #[test]
    fn asks_about_installing_after_checking() {
        assert_eq!(has_update_question(None, None), UPDATES);
        assert_eq!(has_update_question(Some(true), None), UPDATES);
        assert!(!has_update_question(Some(false), None));
        assert!(!has_update_question(Some(true), Some(false)));
    }

    #[test]
    fn builds_without_updates_do_not_mention_them() {
        let releases = parse("## 1.3.0\n- GitHub version: a\n- b\n## 1.2.0\n- GitHub version: c\n## 1.1.0\n- d");
        let all = for_build(releases.clone(), true);
        assert_eq!(all[0].notes, ["a", "b"]);
        assert_eq!(all.len(), 3);
        let left = for_build(releases, false);
        assert_eq!(versions(&left), ["1.3.0", "1.1.0"]);
        assert_eq!(left[0].notes, ["b"]);
    }

    #[test]
    fn finds_problems_in_a_changelog() {
        let problem = |changelog| changelog_problem(&AppInfo { changelog, ..APP });
        assert_eq!(changelog_problem(&APP), None);
        assert!(problem("").is_some());
        assert!(problem("## 1.9.0\n- old").is_some());
        assert!(problem("## 1.10.0\n\n## 1.9.0\n- nine").is_some());
        assert!(problem("## 1.10.0\n- ten\n## 1.10.0\n- again").is_some());
    }
}

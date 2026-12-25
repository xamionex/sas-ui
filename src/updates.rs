//! The changelog popup and the check for a newer version, shared by the apps.
//!
//! An app has its `CHANGELOG.md` built in. The GitHub release of a version starts with the same text, so the answer to
//! the one call that looks for a newer version also says what that version changes.

use egui::{Context, RichText, Ui};
use std::cmp::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// This many versions start expanded in the popup, the older ones are collapsed.
const OPEN_VERSIONS: usize = 3;
/// Changes listed when hovering the update button. The popup has all of them.
const HOVER_NOTES: usize = 10;

#[derive(Clone, Copy, Debug)]
pub struct AppInfo {
    pub name: &'static str,
    /// Repository on GitHub, as `owner/name`.
    pub repo: &'static str,
    pub version: &'static str,
    /// The text of `CHANGELOG.md`: a `## 1.2.3` line for every version, the newest first, with `- ` lines below it.
    pub changelog: &'static str,
    /// Where the user can change the answer about updates, shown below the question.
    pub setting_hint: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
struct Release {
    version: String,
    notes: Vec<String>,
}

pub struct Updates {
    app: AppInfo,
    /// The newest first. Versions that can be downloaded are added in front of the built in ones.
    releases: Vec<Release>,
    /// Set once the check was started, so GitHub is asked at most once per start.
    answer: Option<Receiver<Vec<Release>>>,
    /// How many of the releases are newer than the app.
    newer: usize,
    popup_open: bool,
}

impl Updates {
    /// `last_version` is the version whose changelog the user has seen. The popup opens when the app is newer than that.
    pub fn new(app: AppInfo, last_version: Option<&str>) -> Self {
        Self {
            app,
            releases: parse(app.changelog),
            answer: None,
            newer: 0,
            popup_open: last_version.is_some_and(|last| is_newer(app.version, last)),
        }
    }

    /// Call this every frame. It asks about updates until there is an answer, looks for a newer version and shows the popup.
    /// Nothing opens while `busy`, for when the app shows a dialog of its own.
    /// Returns true when one of the settings changed and has to be saved.
    pub fn show(
        &mut self,
        ctx: &Context,
        check_updates: &mut Option<bool>,
        last_version: &mut Option<String>,
        busy: bool,
    ) -> bool {
        if *check_updates == Some(true) && self.answer.is_none() {
            self.answer = Some(check(ctx.clone(), self.app));
        }
        if let Some(found) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            self.add_newer(found);
        }
        if busy {
            return false;
        }
        if check_updates.is_none() {
            *check_updates = self.ask(ctx);
            return check_updates.is_some();
        }
        if self.popup_open && self.popup(ctx) {
            self.popup_open = false;
            let seen = last_version
                .as_deref()
                .is_some_and(|last| !is_newer(self.app.version, last));
            if !seen {
                *last_version = Some(self.app.version.to_string());
                return true;
            }
        }
        false
    }

    /// The button for a newer version, when there is one, and the one that opens the changelog.
    pub fn buttons(&mut self, ui: &mut Ui) {
        if let Some(version) = self.newest() {
            let text = RichText::new(format!("Get {} {version}", self.app.name))
                .color(ui.visuals().hyperlink_color);
            let button = ui.button(text).on_hover_ui(|ui| self.hover(ui));
            if button.clicked() {
                self.open_page(ui.ctx());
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

    /// The setting for the check. Returns true when it was changed.
    pub fn checkbox(ui: &mut Ui, check_updates: &mut Option<bool>) -> bool {
        let mut allowed = *check_updates == Some(true);
        let changed = ui
            .checkbox(&mut allowed, "Check for updates on start")
            .on_hover_text("Makes 1 call to GitHub per start")
            .changed();
        if changed {
            *check_updates = Some(allowed);
        }
        changed
    }

    /// The newest version, if it is newer than the app.
    fn newest(&self) -> Option<&str> {
        (self.newer > 0).then(|| self.releases[0].version.as_str())
    }

    fn add_newer(&mut self, found: Vec<Release>) {
        let mut found: Vec<_> = found
            .into_iter()
            .filter(|release| is_newer(&release.version, self.app.version))
            .collect();
        self.newer = found.len();
        found.append(&mut self.releases);
        self.releases = found;
    }

    fn open_page(&self, ctx: &Context) {
        let page = format!("https://github.com/{}/releases/latest", self.app.repo);
        ctx.open_url(egui::OpenUrl::new_tab(page));
    }

    fn ask(&self, ctx: &Context) -> Option<bool> {
        let mut answer = None;
        egui::Modal::new(egui::Id::new("ask_about_updates")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Check for updates?");
            ui.label(format!(
                "{} can check for a newer version every time it starts. This makes 1 call to GitHub per start.",
                self.app.name
            ));
            if let Some(hint) = self.app.setting_hint {
                ui.label(hint);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Check on start").clicked() {
                    answer = Some(true);
                }
                if ui.button("Don't check").clicked() {
                    answer = Some(false);
                }
            });
        });
        answer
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
        ui.weak("Click to open the download page.");
    }

    /// Returns true when it was closed.
    fn popup(&self, ctx: &Context) -> bool {
        let screen = ctx.content_rect();
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("changelog")).show(ctx, |ui| {
            ui.set_width(440.0_f32.min(screen.width() - 40.0));
            ui.heading(format!("What's new in {}", self.app.name));
            if let Some(version) = self.newest() {
                ui.label(format!("Version {version} is available, you have {}.", self.app.version));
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
                if let Some(version) = self.newest()
                    && ui.button(format!("Download {version}")).clicked()
                {
                    self.open_page(ui.ctx());
                }
                close = ui.button("Close").clicked();
            });
        });
        close || modal.should_close()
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

/// The versions in the latest release arrive here. Without internet nothing arrives.
fn check(ctx: Context, app: AppInfo) -> Receiver<Vec<Release>> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        if let Some(releases) = latest(app)
            && send.send(releases).is_ok()
        {
            ctx.request_repaint();
        }
    });
    receive
}

fn latest(app: AppInfo) -> Option<Vec<Release>> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build();
    let mut answer = ureq::Agent::new_with_config(config)
        .get(format!("https://api.github.com/repos/{}/releases/latest", app.repo))
        .header("User-Agent", app.repo.rsplit('/').next().unwrap_or(app.repo))
        .call()
        .ok()?;
    read_answer(&answer.body_mut().read_to_string().ok()?)
}

fn read_answer(json: &str) -> Option<Vec<Release>> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = release["tag_name"].as_str()?.trim_start_matches('v');
    numbers(version)?;
    let mut releases = parse(release["body"].as_str().unwrap_or_default());
    // The release decides what can be downloaded, whatever its text says.
    releases.retain(|release| !is_newer(&release.version, version));
    if releases.first().is_none_or(|release| release.version != version) {
        releases.insert(0, Release { version: version.to_string(), notes: Vec::new() });
    }
    Some(releases)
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
        version: "1.10.0",
        changelog: "# Changelog\n\n## 1.10.0\n- ten\n\n## 1.9.0\n- nine a\n- nine b\n\n## 1.8.0\n- eight\n\n## 1.7.0\n- seven\n",
        setting_hint: None,
    };

    fn versions(releases: &[Release]) -> Vec<&str> {
        releases.iter().map(|release| release.version.as_str()).collect()
    }

    /// What the workflow of the apps writes to the release, with the line GitHub adds.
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
                saved |= updates.show(ui.ctx(), &mut Some(false), last, false);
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

    #[test]
    fn newer_versions_come_first() {
        let body = "## 1.12.0\n- twelve\n\n<details>\n<summary>Older versions</summary>\n\n## 1.11.0\r\n- eleven\r\n\n## 1.10.0\n- ten\n\n</details>\n\n## What's Changed\n- a pull request\n\n**Full Changelog**: https://example.com";
        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(&answer("v1.12.0", body)).unwrap());
        assert_eq!(updates.newest(), Some("1.12.0"));
        assert_eq!(versions(&updates.releases), ["1.12.0", "1.11.0", "1.10.0", "1.9.0", "1.8.0", "1.7.0"]);
        assert_eq!(updates.releases[1].notes, ["eleven"]);
        assert_eq!(updates.releases[2].notes, ["ten"]);

        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(&answer("v1.10.0", "## 1.10.0\n- ten")).unwrap());
        assert_eq!(updates.newest(), None);
        assert_eq!(updates.releases.len(), 4);
    }

    #[test]
    fn releases_without_notes_still_count() {
        let mut updates = Updates::new(APP, None);
        updates.add_newer(read_answer(&answer("v1.11.0", "**Full Changelog**: https://example.com")).unwrap());
        assert_eq!(updates.newest(), Some("1.11.0"));
        assert!(updates.releases[0].notes.is_empty());
        assert!(read_answer(&answer("build-e696b0d", "")).is_none());
        assert!(read_answer("not json").is_none());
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

//! Takes the place of `online.rs` in builds without updates. Nothing here is called, because [`super::UPDATES`] is false.

use super::{AppInfo, Download, Found};
use egui::Context;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

pub fn check(_: Context, _: AppInfo) -> Receiver<Found> {
    channel().1
}

pub fn install(_: Context, _: AppInfo, _: Download) -> Receiver<Result<PathBuf, String>> {
    channel().1
}

pub fn clean_up() {}

pub fn restart(_: &Context, _: &Path) {}

pub fn restart_if_asked() {}

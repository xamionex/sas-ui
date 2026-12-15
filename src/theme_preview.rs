//! Rich theme preset picker with per-theme cards and an example element showcase.

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Layout, Pos2, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::theme::Theme;
use crate::theme_presets::{
    BUILTIN_PRESET_NAMES, PresetGroup, ThemeEditorState, builtin_preset_group,
    builtin_preset_theme, preset_theme_by_name,
};

/// Draw the preset selector button and, when open, the preview picker popup.
pub(crate) fn preset_picker(
    ui: &mut Ui,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
    changed: &mut bool,
) {
    let selected_label = state
        .selected_preset
        .clone()
        .unwrap_or_else(|| "Custom".to_string());
    let selected_theme = state
        .selected_preset
        .as_ref()
        .and_then(|name| preset_theme_by_name(name, &state.custom_presets))
        .unwrap_or_else(|| theme.clone());
    let mut clicked = false;
    let mut button_rect = Rect::NOTHING;
    ui.horizontal(|ui| {
        ui.label("Presets");
        let response = ui
            .add(egui::Button::new(selected_label).min_size(vec2(190.0, 0.0)))
            .on_hover_text("Open the preset picker with theme previews");
        button_rect = response.rect;
        clicked = response.clicked();
        let (swatch_rect, _) = ui.allocate_exact_size(vec2(78.0, 16.0), Sense::hover());
        paint_mini_swatches(ui.painter_at(swatch_rect), swatch_rect, &selected_theme);
    });
    if clicked {
        state.preset_picker_open = !state.preset_picker_open;
        if state.preset_picker_open {
            state.preset_search.clear();
            state.hovered_preset = state.selected_preset.clone();
        } else {
            state.hovered_preset = None;
        }
    }
    if state.preset_picker_open {
        draw_picker_popup(ui, theme, state, changed, button_rect);
    }
}

fn paint_mini_swatches(painter: egui::Painter, rect: Rect, theme: &Theme) {
    let colors = [
        theme.panel_fill.0,
        theme.selection_bg_fill.0,
        theme.hovered.bg_stroke.0,
        theme.warn_fg_color.0,
    ];
    let size = 15.0;
    let gap = 4.0;
    let mut x = rect.left();
    for color in colors {
        let chip = Rect::from_min_size(pos2(x, rect.center().y - size * 0.5), vec2(size, size));
        painter.rect_filled(chip, 3.0, color);
        painter.rect_stroke(
            chip,
            3.0,
            Stroke::new(1.0, theme.window_stroke.0),
            StrokeKind::Inside,
        );
        x += size + gap;
    }
}

fn draw_picker_popup(
    ui: &mut Ui,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
    changed: &mut bool,
    button_rect: Rect,
) {
    let screen = ui.ctx().content_rect();
    let outer_size = Vec2::new(724.0, 452.0);
    let mut pos = pos2(button_rect.left(), button_rect.bottom() + 4.0);
    if pos.x + outer_size.x > screen.right() - 8.0 {
        pos.x = (screen.right() - 8.0 - outer_size.x).max(screen.left() + 8.0);
    }
    if pos.y + outer_size.y > screen.bottom() - 8.0 {
        pos.y = (button_rect.top() - outer_size.y - 4.0).max(screen.top() + 8.0);
    }
    let mut chosen: Option<(String, Theme)> = None;
    let mut close = false;
    let area = egui::Area::new(egui::Id::new("ui_theme_preset_picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain_to(screen)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(outer_size.x - 16.0);
                ui.set_height(outer_size.y - 16.0);
                ui.horizontal(|ui| {
                    ui.heading("Presets");
                    ui.label("Hover to preview, click to apply.");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.preset_search)
                            .hint_text("filter presets...")
                            .desired_width(240.0),
                    );
                    if ui.button("Clear").clicked() {
                        state.preset_search.clear();
                    }
                });
                ui.separator();
                let content_h = (ui.available_height() - 4.0).max(200.0);
                let left_w = 246.0;
                let gap = 10.0;
                let right_w = (ui.available_width() - left_w - gap).max(260.0);
                let content_top = ui.cursor().top();
                let content_left = ui.cursor().left();
                let left_rect = Rect::from_min_size(
                    pos2(content_left, content_top),
                    Vec2::new(left_w, content_h),
                );
                let right_rect = Rect::from_min_size(
                    pos2(content_left + left_w + gap, content_top),
                    Vec2::new(right_w, content_h),
                );
                ui.allocate_rect(
                    Rect::from_min_size(
                        Pos2::new(content_left, content_top),
                        Vec2::new(left_w + gap + right_w, content_h),
                    ),
                    Sense::hover(),
                );
                let mut left_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("ui_theme_picker_left")
                        .max_rect(left_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                left_ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                let filter = state.preset_search.trim().to_lowercase();
                let selected_name = state.selected_preset.clone();
                let custom_presets = state.custom_presets.clone();
                let mut hovered_now: Option<String> = None;
                ScrollArea::vertical()
                    .id_salt("ui_theme_picker_list")
                    .max_height(content_h)
                    .max_width(left_w)
                    .auto_shrink([false, false])
                    .show(&mut left_ui, |ui| {
                        ui.set_width(left_w - 12.0);
                        let mut any = false;
                        for group in PresetGroup::BUILTIN_ORDER {
                            let entries: Vec<(&str, Theme)> = BUILTIN_PRESET_NAMES
                                .iter()
                                .filter(|name| builtin_preset_group(name) == Some(group))
                                .filter(|name| {
                                    filter.is_empty()
                                        || name.to_lowercase().contains(&filter)
                                        || group.title().to_lowercase().contains(&filter)
                                })
                                .filter_map(|name| {
                                    builtin_preset_theme(name).map(|theme| (*name, theme))
                                })
                                .collect();
                            if entries.is_empty() {
                                continue;
                            }
                            any = true;
                            ui.add_space(2.0);
                            ui.label(RichText::new(group.title()).strong());
                            for (name, preset) in entries {
                                let selected = selected_name.as_deref() == Some(name);
                                let response = preset_card(ui, name, &preset, selected);
                                if response.hovered() {
                                    hovered_now = Some(name.to_string());
                                }
                                if response.clicked() {
                                    chosen = Some((name.to_string(), preset.clone()));
                                }
                            }
                            ui.add_space(4.0);
                        }
                        let custom_entries: Vec<(&String, &Theme)> = custom_presets
                            .iter()
                            .filter(|(name, _)| {
                                filter.is_empty()
                                    || name.to_lowercase().contains(&filter)
                                    || PresetGroup::Custom.title().to_lowercase().contains(&filter)
                            })
                            .collect();
                        if !custom_entries.is_empty() {
                            any = true;
                            ui.add_space(2.0);
                            ui.label(RichText::new(PresetGroup::Custom.title()).strong());
                            for (name, preset) in custom_entries {
                                let selected = selected_name.as_deref() == Some(name.as_str());
                                let response = preset_card(ui, name, preset, selected);
                                if response.hovered() {
                                    hovered_now = Some(name.clone());
                                }
                                if response.clicked() {
                                    chosen = Some((name.clone(), preset.clone()));
                                }
                            }
                        }
                        if !any {
                            ui.label("No presets match.");
                        }
                    });
                if let Some(name) = hovered_now {
                    state.hovered_preset = Some(name);
                }

                let preview_name = state
                    .hovered_preset
                    .clone()
                    .or_else(|| state.selected_preset.clone());
                let preview_theme = preview_name
                    .as_ref()
                    .and_then(|name| preset_theme_by_name(name, &state.custom_presets))
                    .unwrap_or_else(|| theme.clone());
                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("ui_theme_picker_right")
                        .max_rect(right_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                right_ui.set_clip_rect(right_rect.intersect(ui.clip_rect()));
                right_ui.horizontal(|ui| {
                    ui.label(RichText::new("Example showcase").strong());
                    if let Some(name) = &preview_name {
                        ui.label(RichText::new(format!("({})", name)).weak());
                    } else {
                        ui.label(RichText::new("(current colors)").weak());
                    }
                });
                ScrollArea::vertical()
                    .id_salt("ui_theme_picker_showcase")
                    .max_height((content_h - 22.0).max(120.0))
                    .max_width(right_w)
                    .auto_shrink([false, false])
                    .show(&mut right_ui, |ui| {
                        ui.set_width((right_w - 12.0).max(220.0));
                        theme_showcase(ui, &preview_theme);
                    });
            });
        });

    if let Some((name, preset)) = chosen {
        *theme = preset;
        state.selected_preset = Some(name);
        state.status = None;
        state.preset_picker_open = false;
        state.hovered_preset = None;
        state.preset_search.clear();
        *changed = true;
    } else {
        let pointer = ui.ctx().input(|input| input.pointer.hover_pos());
        let clicked_outside = ui.ctx().input(|input| input.pointer.any_click())
            && pointer.is_some_and(|point| {
                !area.response.rect.contains(point) && !button_rect.contains(point)
            });
        if close || clicked_outside || ui.ctx().input(|input| input.key_pressed(egui::Key::Escape))
        {
            state.preset_picker_open = false;
            state.hovered_preset = None;
        }
    }
}

fn preset_card(ui: &mut Ui, name: &str, theme: &Theme, selected: bool) -> Response {
    let width = ui.available_width().clamp(170.0, 244.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 62.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter_at(rect);
    let text = theme
        .override_text_color
        .map(|color| color.0)
        .unwrap_or(theme.noninteractive.fg_stroke.0);
    let weak = theme.weak_text_color.map(|color| color.0).unwrap_or(text);
    let accent = theme.hovered.bg_stroke.0;
    let border = if selected {
        accent
    } else if response.hovered() {
        theme.hyperlink_color.0
    } else {
        theme.window_stroke.0
    };
    painter.rect_filled(rect, 6.0, theme.panel_fill.0);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(if selected { 2.0 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.left() + 10.0, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        text,
    );
    painter.text(
        pos2(rect.right() - 10.0, rect.top() + 16.0),
        Align2::RIGHT_CENTER,
        if theme.dark_mode { "Dark" } else { "Light" },
        FontId::proportional(10.0),
        weak,
    );

    let row_y = rect.bottom() - 27.0;
    let button_rect = Rect::from_min_size(pos2(rect.left() + 10.0, row_y), vec2(60.0, 16.0));
    painter.rect_filled(button_rect, 3.0, theme.inactive.weak_bg_fill.0);
    painter.rect_stroke(
        button_rect,
        3.0,
        Stroke::new(1.0, theme.inactive.bg_stroke.0),
        StrokeKind::Inside,
    );
    painter.text(
        button_rect.center(),
        Align2::CENTER_CENTER,
        "Button",
        FontId::proportional(10.0),
        theme.inactive.fg_stroke.0,
    );
    let selected_rect = Rect::from_min_size(pos2(rect.left() + 76.0, row_y), vec2(60.0, 16.0));
    painter.rect_filled(selected_rect, 3.0, theme.selection_bg_fill.0);
    painter.rect_stroke(
        selected_rect,
        3.0,
        Stroke::new(1.0, theme.selection_stroke.0),
        StrokeKind::Inside,
    );
    painter.text(
        selected_rect.center(),
        Align2::CENTER_CENTER,
        "Selected",
        FontId::proportional(10.0),
        theme.selection_stroke.0,
    );
    let chips = [
        theme.hyperlink_color.0,
        theme.warn_fg_color.0,
        theme.error_fg_color.0,
        accent,
    ];
    let mut x = rect.right() - 10.0 - 4.0 * 13.0 + 3.0;
    for color in chips {
        let chip = Rect::from_min_size(pos2(x, row_y + 2.0), vec2(12.0, 12.0));
        painter.rect_filled(chip, 2.0, color);
        painter.rect_stroke(
            chip,
            2.0,
            Stroke::new(1.0, theme.window_stroke.0),
            StrokeKind::Inside,
        );
        x += 13.0;
    }
    response
}

fn theme_showcase(ui: &mut Ui, theme: &Theme) {
    let mut style = ui.style().as_ref().clone();
    style.visuals = theme.to_visuals();
    style.spacing.slider_width = 150.0;
    ui.scope(|ui| {
        ui.set_style(Arc::new(style));
        egui::Frame::new()
            .fill(theme.window_fill.0)
            .stroke(Stroke::new(1.0, theme.window_stroke.0))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(280.0);
                ui.push_id("theme_showcase_inner", |ui| {
                    ui.heading("Example Showcase");
                    ui.label("Normal text");
                    let weak = theme.weak_text_color.map(|c| c.0).unwrap_or_else(|| {
                        theme
                            .override_text_color
                            .map(|c| c.0)
                            .unwrap_or(theme.noninteractive.fg_stroke.0)
                            .gamma_multiply(0.7)
                    });
                    ui.label(RichText::new("Weak text").color(weak));
                    ui.label(
                        RichText::new("Hyperlink")
                            .color(theme.hyperlink_color.0)
                            .underline(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Warning").color(theme.warn_fg_color.0));
                        ui.label(RichText::new("Error").color(theme.error_fg_color.0));
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        let _ = ui.button("Button");
                        let _ = ui.add_enabled(false, egui::Button::new("Disabled"));
                        let _ = ui.selectable_label(true, "Selected");
                    });
                    ui.horizontal_wrapped(|ui| {
                        let mut text = "Text input".to_string();
                        let _ = ui.add(egui::TextEdit::singleline(&mut text).desired_width(130.0));
                        let mut checked = true;
                        let _ = ui.checkbox(&mut checked, "Checkbox");
                    });
                    ui.horizontal_wrapped(|ui| {
                        let mut slider = 0.6;
                        let _ = ui.add(egui::Slider::new(&mut slider, 0.0..=1.0).show_value(false));
                        let _ = ui.add(
                            egui::ProgressBar::new(0.65)
                                .desired_width(140.0)
                                .show_percentage(),
                        );
                    });
                    ui.separator();
                    ui.label(RichText::new("Key colors").strong());
                    ui.horizontal_wrapped(|ui| {
                        for (label, color) in showcase_swatches(theme) {
                            ui.vertical(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                                ui.painter().rect_filled(rect, 3.0, color);
                                ui.painter().rect_stroke(
                                    rect,
                                    3.0,
                                    Stroke::new(1.0, theme.window_stroke.0),
                                    StrokeKind::Inside,
                                );
                                ui.small(label);
                            });
                        }
                    });
                });
            });
    });
}

fn showcase_swatches(theme: &Theme) -> Vec<(&'static str, Color32)> {
    vec![
        ("Window", theme.window_fill.0),
        ("Panel", theme.panel_fill.0),
        ("Faint", theme.faint_bg_color.0),
        ("Extreme", theme.extreme_bg_color.0),
        ("Selection", theme.selection_bg_fill.0),
        ("Accent", theme.hovered.bg_stroke.0),
        ("Warning", theme.warn_fg_color.0),
        ("Error", theme.error_fg_color.0),
    ]
}

//! Theme types and the "UI Theme" editor window.
//!
//! The theme is a serde-serializable set of color overrides layered over egui's dark or light
//! preset. The editor uses the shared color picker from [`crate::color`].

use egui::{Align, Color32, Context, Layout, Slider, Ui, Visuals, vec2};

use serde::{Deserialize, Serialize};

use crate::color::{ThemeColor, color_swatch, color_swatch_disabled};
use crate::theme_presets::{
    ThemeEditorState, add_custom_preset, is_builtin_preset_name, persist_custom_presets,
};

/// The four colors of one widget interaction state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetColors {
    /// Background of widgets that must have one (slider track, checkbox box, ...).
    pub bg_fill: ThemeColor,
    /// Background of widgets that may be transparent (buttons, ...).
    pub weak_bg_fill: ThemeColor,
    /// Border/stroke color.
    pub bg_stroke: ThemeColor,
    /// Foreground/text color of the interactive part.
    pub fg_stroke: ThemeColor,
}

impl Default for WidgetColors {
    fn default() -> Self {
        Self::from_visuals(&Visuals::dark().widgets.inactive)
    }
}

impl WidgetColors {
    fn from_visuals(w: &egui::style::WidgetVisuals) -> Self {
        Self {
            bg_fill: w.bg_fill.into(),
            weak_bg_fill: w.weak_bg_fill.into(),
            bg_stroke: w.bg_stroke.color.into(),
            fg_stroke: w.fg_stroke.color.into(),
        }
    }

    fn apply(&self, w: &mut egui::style::WidgetVisuals) {
        w.bg_fill = self.bg_fill.0;
        w.weak_bg_fill = self.weak_bg_fill.0;
        w.bg_stroke.color = self.bg_stroke.0;
        w.fg_stroke.color = self.fg_stroke.0;
    }
}

/// A full UI theme.
///
/// Non-color properties (corner radii, shadow geometry, spacing, stroke widths, ...) come from the selected base preset, only the colors below are overridden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Base preset: dark (true) or light (false).
    pub dark_mode: bool,

    // Text
    pub override_text_color: Option<ThemeColor>,
    pub weak_text_color: Option<ThemeColor>,
    pub hyperlink_color: ThemeColor,
    pub warn_fg_color: ThemeColor,
    pub error_fg_color: ThemeColor,

    // Backgrounds
    pub window_fill: ThemeColor,
    pub panel_fill: ThemeColor,
    pub faint_bg_color: ThemeColor,
    pub extreme_bg_color: ThemeColor,
    pub code_bg_color: ThemeColor,
    pub text_edit_bg_color: Option<ThemeColor>,

    // Widgets
    pub noninteractive: WidgetColors,
    pub inactive: WidgetColors,
    pub hovered: WidgetColors,
    pub active: WidgetColors,
    pub open: WidgetColors,

    // Selection
    pub selection_bg_fill: ThemeColor,
    pub selection_stroke: ThemeColor,

    // Window chrome
    pub window_stroke: ThemeColor,
    pub window_shadow: ThemeColor,
    pub popup_shadow: ThemeColor,
    pub text_cursor: ThemeColor,

    // Misc
    pub disabled_alpha: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    pub fn dark() -> Self {
        Self::from_visuals(&Visuals::dark())
    }

    pub fn light() -> Self {
        Self::from_visuals(&Visuals::light())
    }

    /// Capture every themed value from an existing [`Visuals`].
    pub fn from_visuals(v: &Visuals) -> Self {
        Self {
            dark_mode: v.dark_mode,
            override_text_color: v.override_text_color.map(ThemeColor::from),
            weak_text_color: v.weak_text_color.map(ThemeColor::from),
            hyperlink_color: v.hyperlink_color.into(),
            warn_fg_color: v.warn_fg_color.into(),
            error_fg_color: v.error_fg_color.into(),
            window_fill: v.window_fill.into(),
            panel_fill: v.panel_fill.into(),
            faint_bg_color: v.faint_bg_color.into(),
            extreme_bg_color: v.extreme_bg_color.into(),
            code_bg_color: v.code_bg_color.into(),
            text_edit_bg_color: v.text_edit_bg_color.map(ThemeColor::from),
            noninteractive: WidgetColors::from_visuals(&v.widgets.noninteractive),
            inactive: WidgetColors::from_visuals(&v.widgets.inactive),
            hovered: WidgetColors::from_visuals(&v.widgets.hovered),
            active: WidgetColors::from_visuals(&v.widgets.active),
            open: WidgetColors::from_visuals(&v.widgets.open),
            selection_bg_fill: v.selection.bg_fill.into(),
            selection_stroke: v.selection.stroke.color.into(),
            window_stroke: v.window_stroke.color.into(),
            window_shadow: v.window_shadow.color.into(),
            popup_shadow: v.popup_shadow.color.into(),
            text_cursor: v.text_cursor.stroke.color.into(),
            disabled_alpha: v.disabled_alpha,
        }
    }

    /// Build [`Visuals`] from the base preset with this theme's colors applied.
    pub fn to_visuals(&self) -> Visuals {
        let mut v = if self.dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.dark_mode = self.dark_mode;
        v.override_text_color = self.override_text_color.map(|c| c.0);
        v.weak_text_color = self.weak_text_color.map(|c| c.0);
        v.hyperlink_color = self.hyperlink_color.0;
        v.warn_fg_color = self.warn_fg_color.0;
        v.error_fg_color = self.error_fg_color.0;
        v.window_fill = self.window_fill.0;
        v.panel_fill = self.panel_fill.0;
        v.faint_bg_color = self.faint_bg_color.0;
        v.extreme_bg_color = self.extreme_bg_color.0;
        v.code_bg_color = self.code_bg_color.0;
        v.text_edit_bg_color = self.text_edit_bg_color.map(|c| c.0);
        v.window_stroke.color = self.window_stroke.0;
        v.window_shadow.color = self.window_shadow.0;
        v.popup_shadow.color = self.popup_shadow.0;
        v.selection.bg_fill = self.selection_bg_fill.0;
        v.selection.stroke.color = self.selection_stroke.0;
        v.text_cursor.stroke.color = self.text_cursor.0;
        v.disabled_alpha = self.disabled_alpha;
        self.noninteractive.apply(&mut v.widgets.noninteractive);
        self.inactive.apply(&mut v.widgets.inactive);
        self.hovered.apply(&mut v.widgets.hovered);
        self.active.apply(&mut v.widgets.active);
        self.open.apply(&mut v.widgets.open);
        v
    }

    /// Apply this theme to the context, pinning the theme preference so the system theme does not override it.
    pub fn apply(&self, ctx: &Context) {
        let visuals = self.to_visuals();
        let theme = if self.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, visuals);
    }

    /// Restore egui's built-in dark/light visuals and follow the system theme again.
    pub fn reset_context(ctx: &Context) {
        ctx.set_visuals_of(egui::Theme::Dark, Visuals::dark());
        ctx.set_visuals_of(egui::Theme::Light, Visuals::light());
        ctx.set_theme(egui::ThemePreference::System);
    }
}

/// What the theme window did this frame.

#[derive(Clone, Copy, Default)]
pub struct ThemeResponse {
    /// A color or the base preset changed; the theme should be marked customized and saved.
    pub changed: bool,
    /// The user asked to stop overriding colors and follow the system theme again.
    pub reset_default: bool,
}

/// A second theme edited in its own tab of the theme window. `None` means it follows the UI theme.
pub struct ExtraTheme<'a> {
    pub label: &'a str,
    pub theme: &'a mut Option<Theme>,
    pub state: &'a mut ThemeEditorState,
}

/// Show the "UI Theme" editor window.
/// `open` is the window's visibility flag.
pub fn show_theme_window(
    ctx: &Context,
    open: &mut bool,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
) -> ThemeResponse {
    theme_window(ctx, open, theme, state, None).0
}

/// The theme window with an extra tab. The second value is true when the extra theme changed.
pub fn show_theme_window_with_extra(
    ctx: &Context,
    open: &mut bool,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
    extra: ExtraTheme<'_>,
) -> (ThemeResponse, bool) {
    theme_window(ctx, open, theme, state, Some(extra))
}

fn theme_window(
    ctx: &Context,
    open: &mut bool,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
    mut extra: Option<ExtraTheme<'_>>,
) -> (ThemeResponse, bool) {
    let mut response = ThemeResponse::default();
    let mut extra_changed = false;
    if !*open {
        state.window_active = false;
        if let Some(extra) = extra {
            extra.state.window_active = false;
        }
        return (response, extra_changed);
    }

    egui::Window::new("UI Theme")
        .open(open)
        .default_width(460.0)
        .collapsible(false)
        .resizable(true)
        .show(ctx, |ui| {
            if let Some(extra) = &extra {
                let was_extra = state.extra_tab;
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut state.extra_tab, false, "Interface");
                    ui.selectable_value(&mut state.extra_tab, true, extra.label);
                });
                ui.separator();
                // Reload the saved presets so both tabs see the same list.
                if was_extra != state.extra_tab {
                    state.window_active = false;
                }
            }
            match &mut extra {
                Some(extra) if state.extra_tab => {
                    if !state.window_active {
                        state.window_active = true;
                        extra.state.window_active = false;
                    }
                    extra_changed = extra_theme_ui(ui, theme, extra);
                }
                _ => {
                    if !state.window_active {
                        state.begin_open(theme);
                    }
                    response = theme_ui(ui, theme, state);
                }
            }
        });

    if !*open {
        for state in std::iter::once(state).chain(extra.map(|extra| extra.state)) {
            state.window_active = false;
            state.preset_picker_open = false;
            state.hovered_preset = None;
        }
    }
    (response, extra_changed)
}

fn extra_theme_ui(ui: &mut Ui, base: &Theme, extra: &mut ExtraTheme<'_>) -> bool {
    let mut changed = false;
    let mut follow = extra.theme.is_none();
    if ui.checkbox(&mut follow, "Follow UI theme").changed() {
        *extra.theme = (!follow).then(|| base.clone());
        changed = true;
    }
    if let Some(theme) = extra.theme.as_mut() {
        if !extra.state.window_active {
            extra.state.begin_open(theme);
        }
        let response = theme_ui(ui, theme, extra.state);
        changed |= response.changed;
        if response.reset_default {
            *extra.theme = None;
            changed = true;
        }
    }
    changed
}

fn theme_presets_ui(
    ui: &mut Ui,
    theme: &mut Theme,
    state: &mut ThemeEditorState,
    changed: &mut bool,
) {
    crate::theme_preview::preset_picker(ui, theme, state, changed);

    let selected_custom = state.selected_custom_name();
    ui.horizontal(|ui| {
        ui.label("Custom");
        let save_selected = ui
            .add_enabled(selected_custom.is_some(), egui::Button::new("Save"))
            .on_hover_text("Overwrite the selected custom preset with the current colors")
            .clicked();
        if save_selected && let Some(name) = selected_custom.clone() {
            state.custom_presets.insert(name.clone(), theme.clone());
            state.status = Some(match persist_custom_presets(&state.custom_presets) {
                Ok(()) => format!("Saved '{}'", name),
                Err(error) => format!("Saved in memory only: {}", error),
            });
        }
        let delete_selected = ui
            .add_enabled(selected_custom.is_some(), egui::Button::new("Delete"))
            .on_hover_text("Delete the selected custom preset")
            .clicked();
        if delete_selected && let Some(name) = selected_custom.clone() {
            state.custom_presets.remove(&name);
            state.selected_preset = None;
            state.status = Some(match persist_custom_presets(&state.custom_presets) {
                Ok(()) => format!("Deleted '{}'", name),
                Err(error) => format!("Deleted in memory only: {}", error),
            });
        }
        if let Some(name) = &selected_custom {
            ui.small(format!("selected: {}", name));
        }
    });

    let trimmed = state.new_preset_name.trim().to_string();
    let reserved = !trimmed.is_empty() && is_builtin_preset_name(&trimmed);
    let can_save = !trimmed.is_empty() && !reserved;
    let mut save_named = false;
    ui.horizontal(|ui| {
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.new_preset_name)
                .hint_text("new preset name")
                .desired_width(240.0),
        );
        if ui
            .add_enabled(can_save, egui::Button::new("Save"))
            .on_hover_text("Save the current colors as a custom preset")
            .clicked()
        {
            save_named = true;
        }
        if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            if can_save {
                save_named = true;
            } else if reserved {
                state.status = Some("Built-in preset names are reserved".to_string());
            }
        }
    });
    if save_named {
        let name = state.new_preset_name.clone();
        match add_custom_preset(&mut state.custom_presets, &name, theme.clone()) {
            Ok(key) => {
                state.new_preset_name.clear();
                state.selected_preset = Some(key.clone());
                state.status = Some(match persist_custom_presets(&state.custom_presets) {
                    Ok(()) => format!("Saved '{}'", key),
                    Err(error) => format!("Saved in memory only: {}", error),
                });
            }
            Err(error) => state.status = Some(error),
        }
    } else if reserved {
        ui.small("Built-in preset names are reserved.");
    }
    if let Some(status) = &state.status {
        ui.small(status);
    }
}

fn theme_ui(ui: &mut Ui, theme: &mut Theme, state: &mut ThemeEditorState) -> ThemeResponse {
    let mut changed = false;
    let mut reset_default = false;

    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);

    theme_presets_ui(ui, theme, state, &mut changed);
    ui.separator();

    ui.horizontal_wrapped(|ui| {
        ui.label("Base theme:");
        if ui.selectable_label(theme.dark_mode, "Dark").clicked() && !theme.dark_mode {
            *theme = Theme::dark();
            changed = true;
        }
        if ui.selectable_label(!theme.dark_mode, "Light").clicked() && theme.dark_mode {
            *theme = Theme::light();
            changed = true;
        }
        if ui
            .button("Reset colors")
            .on_hover_text("Reset every color to the base theme")
            .clicked()
        {
            *theme = if theme.dark_mode {
                Theme::dark()
            } else {
                Theme::light()
            };
            changed = true;
        }
        if ui
            .button("Use system default")
            .on_hover_text("Stop overriding colors and follow the system light/dark theme")
            .clicked()
        {
            reset_default = true;
        }
    });

    let base = if theme.dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let defaults = Theme::from_visuals(&base);

    ui.separator();

    // Use non-floating scroll bars so the swatches are not drawn underneath the scroll handle.
    ui.style_mut().spacing.scroll.floating = false;

    egui::ScrollArea::vertical()
        .max_height(560.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::CollapsingHeader::new("Text")
                .default_open(true)
                .show(ui, |ui| {
                    optional_color_row(
                        ui,
                        "Text color",
                        "override_text_color",
                        &mut theme.override_text_color,
                        defaults.noninteractive.fg_stroke.0,
                        &mut changed,
                    );
                    optional_color_row(
                        ui,
                        "Weak text color",
                        "weak_text_color",
                        &mut theme.weak_text_color,
                        defaults
                            .weak_text_color
                            .map(|c| c.0)
                            .unwrap_or(defaults.noninteractive.fg_stroke.0),
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Hyperlink",
                        "hyperlink_color",
                        &mut theme.hyperlink_color,
                        defaults.hyperlink_color.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Warning text",
                        "warn_fg_color",
                        &mut theme.warn_fg_color,
                        defaults.warn_fg_color.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Error text",
                        "error_fg_color",
                        &mut theme.error_fg_color,
                        defaults.error_fg_color.0,
                        &mut changed,
                    );
                });

            egui::CollapsingHeader::new("Backgrounds")
                .default_open(true)
                .show(ui, |ui| {
                    color_row(
                        ui,
                        "Window",
                        "window_fill",
                        &mut theme.window_fill,
                        defaults.window_fill.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Panel",
                        "panel_fill",
                        &mut theme.panel_fill,
                        defaults.panel_fill.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Faint background",
                        "faint_bg_color",
                        &mut theme.faint_bg_color,
                        defaults.faint_bg_color.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Extreme background",
                        "extreme_bg_color",
                        &mut theme.extreme_bg_color,
                        defaults.extreme_bg_color.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Code background",
                        "code_bg_color",
                        &mut theme.code_bg_color,
                        defaults.code_bg_color.0,
                        &mut changed,
                    );
                    optional_color_row(
                        ui,
                        "Text edit background",
                        "text_edit_bg_color",
                        &mut theme.text_edit_bg_color,
                        defaults.extreme_bg_color.0,
                        &mut changed,
                    );
                });

            egui::CollapsingHeader::new("Selection")
                .default_open(true)
                .show(ui, |ui| {
                    color_row(
                        ui,
                        "Background",
                        "selection_bg_fill",
                        &mut theme.selection_bg_fill,
                        defaults.selection_bg_fill.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Text",
                        "selection_stroke",
                        &mut theme.selection_stroke,
                        defaults.selection_stroke.0,
                        &mut changed,
                    );
                });

            egui::CollapsingHeader::new("Window")
                .default_open(false)
                .show(ui, |ui| {
                    color_row(
                        ui,
                        "Border",
                        "window_stroke",
                        &mut theme.window_stroke,
                        defaults.window_stroke.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Shadow",
                        "window_shadow",
                        &mut theme.window_shadow,
                        defaults.window_shadow.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Popup shadow",
                        "popup_shadow",
                        &mut theme.popup_shadow,
                        defaults.popup_shadow.0,
                        &mut changed,
                    );
                    color_row(
                        ui,
                        "Text cursor",
                        "text_cursor",
                        &mut theme.text_cursor,
                        defaults.text_cursor.0,
                        &mut changed,
                    );
                });

            egui::CollapsingHeader::new("Widgets")
                .default_open(false)
                .show(ui, |ui| {
                    widget_colors_ui(
                        ui,
                        "Non-interactive (labels, panels)",
                        "noninteractive",
                        &mut theme.noninteractive,
                        &defaults.noninteractive,
                        &mut changed,
                    );
                    widget_colors_ui(
                        ui,
                        "Inactive (buttons at rest)",
                        "inactive",
                        &mut theme.inactive,
                        &defaults.inactive,
                        &mut changed,
                    );
                    widget_colors_ui(
                        ui,
                        "Hovered",
                        "hovered",
                        &mut theme.hovered,
                        &defaults.hovered,
                        &mut changed,
                    );
                    widget_colors_ui(
                        ui,
                        "Active (pressed)",
                        "active",
                        &mut theme.active,
                        &defaults.active,
                        &mut changed,
                    );
                    widget_colors_ui(
                        ui,
                        "Open (open menus)",
                        "open",
                        &mut theme.open,
                        &defaults.open,
                        &mut changed,
                    );
                });

            egui::CollapsingHeader::new("Misc")
                .default_open(false)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Disabled alpha");
                        let mut alpha = theme.disabled_alpha;
                        if ui
                            .add(Slider::new(&mut alpha, 0.0..=1.0).fixed_decimals(2))
                            .changed()
                        {
                            theme.disabled_alpha = alpha;
                            changed = true;
                        }
                        if ui.button("Reset").clicked() {
                            theme.disabled_alpha = defaults.disabled_alpha;
                            changed = true;
                        }
                    });
                });
        });

    ThemeResponse {
        changed,
        reset_default,
    }
}

fn widget_colors_ui(
    ui: &mut Ui,
    title: &str,
    key: &str,
    colors: &mut WidgetColors,
    defaults: &WidgetColors,
    changed: &mut bool,
) {
    egui::CollapsingHeader::new(title)
        .default_open(false)
        .id_salt(key)
        .show(ui, |ui| {
            color_row(
                ui,
                "Background",
                &format!("{key}_bg"),
                &mut colors.bg_fill,
                defaults.bg_fill.0,
                changed,
            );
            color_row(
                ui,
                "Weak background",
                &format!("{key}_weak_bg"),
                &mut colors.weak_bg_fill,
                defaults.weak_bg_fill.0,
                changed,
            );
            color_row(
                ui,
                "Border",
                &format!("{key}_border"),
                &mut colors.bg_stroke,
                defaults.bg_stroke.0,
                changed,
            );
            color_row(
                ui,
                "Foreground/text",
                &format!("{key}_fg"),
                &mut colors.fg_stroke,
                defaults.fg_stroke.0,
                changed,
            );
        });
}

/// A label plus a right-aligned color swatch and a per-color Reset button.
fn color_row(
    ui: &mut Ui,
    label: &str,
    key: &str,
    color: &mut ThemeColor,
    default: Color32,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if color_swatch(ui, key, &mut color.0) {
                *changed = true;
            }
            if ui
                .small_button("Reset")
                .on_hover_text("Reset this color to the base theme value")
                .clicked()
            {
                *color = ThemeColor(default);
                *changed = true;
            }
        });
    });
}

/// A checkbox label plus a right-aligned swatch, for colors that can be left unset (egui falls back to a derived value when the override is `None`).
fn optional_color_row(
    ui: &mut Ui,
    label: &str,
    key: &str,
    color: &mut Option<ThemeColor>,
    default: Color32,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        let mut enabled = color.is_some();
        if ui.checkbox(&mut enabled, label).changed() {
            *color = if enabled {
                Some(ThemeColor(default))
            } else {
                None
            };
            *changed = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            match color.as_mut() {
                Some(value) => {
                    if color_swatch(ui, key, &mut value.0) {
                        *changed = true;
                    }
                }
                None => color_swatch_disabled(ui, default),
            }
        });
    });
}

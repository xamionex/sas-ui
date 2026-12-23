//! Shared tile grid, grid selection and scroll helpers.
//!
//! The grid lays out groups of fixed-size tiles in a two-axis scroll area. Every tile in a group
//! reserves the height of the tallest wrapped name, so a long label never shifts its neighbours.
//! Selection supports click, ctrl+click, shift+click and shift+drag box selection.
//!
//! `tile_grid` owns its scroll area. `tile_grid_row` draws one group inside an existing scroll
//! area, so a tab can mix tile rows with other widgets (the cosmetics tab does this).

use egui::{Color32, PointerButton, Rect, RichText, Ui};
use std::collections::HashSet;

/// Movement beyond this distance turns a press into a drag (pan or selection box).
pub const CLICK_DIST: f32 = 6.0;
/// Boxes smaller than this are treated as a plain click.
pub const MIN_BOX_SIZE: f32 = 4.0;

/// Per-grid multi-select interaction state: left-click select, ctrl+click toggle, shift+click
/// range select (shift+ctrl+click adds the range), and a shift+drag selection box.
/// `K` is the item key.
///
/// All rects and positions are in global (screen) points, which is egui's native coordinate space
/// for both widget rects and pointer positions.
pub struct GridSel<K> {
    /// Key of the last clicked item (range-select anchor).
    pub anchor: Option<K>,
    /// Keys in display order, rebuilt every frame.
    pub display_order: Vec<K>,
    /// Screen-space press position while the primary button is held.
    press_pos: Option<egui::Pos2>,
    /// Modifier state captured when the button was pressed.
    press_shift: bool,
    press_ctrl: bool,
    /// True once a shift+drag turned into a selection box.
    pub box_active: bool,
    /// Current selection box in screen space.
    box_rect: Option<Rect>,
    /// Keys hit by the box (from the previous frame, kept for live highlight).
    pub last_target: HashSet<K>,
    /// Visible cells this frame: (screen rect, key).
    cells: Vec<(Rect, K)>,
    /// Optional custom range resolver for shift+click (e.g. path-following on a positioned grid).
    /// `(anchor, target)` -> keys to select.
    pub range_fn: Option<Box<dyn Fn(&K, &K) -> Vec<K>>>,
}

impl<K> Default for GridSel<K> {
    fn default() -> Self {
        Self {
            anchor: None,
            display_order: Vec::new(),
            press_pos: None,
            press_shift: false,
            press_ctrl: false,
            box_active: false,
            box_rect: None,
            last_target: HashSet::new(),
            cells: Vec::new(),
            range_fn: None,
        }
    }
}

impl<K: Clone + Eq + std::hash::Hash> GridSel<K> {
    /// Call once per frame before laying out the grid. Tracks the primary-button gesture.
    pub fn begin(&mut self, ui: &egui::Ui) {
        let (down, pressed, released, latest, shift, ctrl) = ui.input(|i| {
            (
                i.pointer.button_down(PointerButton::Primary),
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
                i.pointer.latest_pos(),
                i.modifiers.shift,
                i.modifiers.ctrl,
            )
        });
        self.display_order.clear();
        self.cells.clear();

        if pressed {
            // Only start the gesture when the press lands on this layer and inside the grid area.
            // Higher layers (modal icon picker, other windows) must not leak clicks into the grid.
            let on_this_layer =
                latest.is_some_and(|p| ui.ctx().layer_id_at(p) == Some(ui.layer_id()));
            if on_this_layer && latest.is_some_and(|p| ui.clip_rect().contains(p)) {
                self.press_pos = latest;
                self.press_shift = shift;
                self.press_ctrl = ctrl;
                self.box_active = false;
                self.box_rect = None;
                self.last_target.clear();
            } else {
                self.press_pos = None;
                self.press_shift = false;
                self.press_ctrl = false;
                self.box_active = false;
                self.box_rect = None;
                self.last_target.clear();
            }
        }
        if down {
            // Shift+drag draws the selection box; without shift the drag pans the view.
            if !self.box_active
                && self.press_shift
                && let (Some(p), Some(l)) = (self.press_pos, latest)
                && (l - p).length() > CLICK_DIST
            {
                self.box_active = true;
            }
            if let (Some(p), Some(l)) = (self.press_pos, latest) {
                self.box_rect = Some(Rect::from_two_pos(p, l));
            }
        }
        if released && self.box_active {
            // Final box rect for the release frame.
            if let (Some(p), Some(l)) = (self.press_pos, latest) {
                self.box_rect = Some(Rect::from_two_pos(p, l));
            }
        }
        if !down && !released {
            // Stale state (e.g. the button was released while on another tab).
            self.box_active = false;
            self.box_rect = None;
            self.press_pos = None;
            self.last_target.clear();
        }
    }

    /// Register one visible cell during layout.
    pub fn cell(&mut self, rect: Rect, key: K) {
        self.cells.push((rect, key));
    }

    /// The current selection box, or None while it is still a point.
    pub fn box_rect(&self) -> Option<Rect> {
        self.box_rect
            .filter(|r| r.width() >= MIN_BOX_SIZE || r.height() >= MIN_BOX_SIZE)
    }

    /// Is `key` inside the current selection box (live highlight during a drag)?
    pub fn is_box_hit(&self, key: &K) -> bool {
        self.box_active && self.last_target.contains(key)
    }

    /// Recompute the box target from the cells registered this frame. Call after the grid.
    pub fn update_target(&mut self) {
        self.last_target.clear();
        if let Some(box_rect) = self.box_rect() {
            for (r, k) in &self.cells {
                if r.intersects(box_rect) {
                    self.last_target.insert(k.clone());
                }
            }
        }
    }

    /// Paint the selection box overlay.
    /// Call inside the scroll content UI so the box is clipped to the grid.
    pub fn paint(&self, ui: &egui::Ui) {
        if !self.box_active {
            return;
        }
        if let Some(rect) = self.box_rect() {
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                2.0,
                Color32::from_rgba_unmultiplied(100, 160, 255, 40),
            );
            painter.rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(100, 160, 255, 200)),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// Call once per frame after the grid.
    /// Applies the click/range/toggle/box on primary-button release and clears the gesture.
    pub fn end(&mut self, ui: &egui::Ui, multi: &mut HashSet<K>, single: &mut Option<K>) {
        let (released, latest) = ui.input(|i| {
            (
                i.pointer.button_released(PointerButton::Primary),
                i.pointer.latest_pos(),
            )
        });
        if released && self.press_pos.is_some() {
            let shift = self.press_shift;
            let ctrl = self.press_ctrl;
            if self.box_active {
                let target = if self
                    .box_rect
                    .is_none_or(|r| r.width().max(r.height()) < MIN_BOX_SIZE)
                {
                    latest
                        .and_then(|p| {
                            self.cells
                                .iter()
                                .find(|(r, _)| r.contains(p))
                                .map(|(_, k)| k.clone())
                        })
                        .into_iter()
                        .collect::<HashSet<_>>()
                } else {
                    std::mem::take(&mut self.last_target)
                };
                *single = target.iter().next().cloned();
                self.anchor = target.iter().next().cloned();
                if shift {
                    if ctrl {
                        // Shift+Ctrl+box: add the covered items to the selection.
                        for k in target {
                            multi.insert(k);
                        }
                    } else {
                        // Shift+box: replace the selection with the covered items.
                        *multi = target;
                    }
                } else {
                    *multi = target;
                }
            } else {
                // A click: press and release within the click distance, on a cell.
                let moved = match (self.press_pos, latest) {
                    (Some(p), Some(l)) => (l - p).length() > CLICK_DIST,
                    _ => true,
                };
                if !moved {
                    let hit = latest.and_then(|p| {
                        self.cells
                            .iter()
                            .find(|(r, _)| r.contains(p))
                            .map(|(_, k)| k.clone())
                    });
                    if let Some(k) = hit {
                        let clicked_idx = self.display_order.iter().position(|x| x == &k);
                        if shift {
                            // Custom range resolver (e.g. skill tree paths) takes
                            // priority over the linear display-order range.
                            let range: Option<Vec<K>> = self
                                .range_fn
                                .as_ref()
                                .and_then(|f| self.anchor.as_ref().map(|a| f(a, &k)));
                            let range = range.or_else(|| {
                                clicked_idx.map(|ci| {
                                    let start = self
                                        .anchor
                                        .as_ref()
                                        .and_then(|a| {
                                            self.display_order.iter().position(|x| x == a)
                                        })
                                        .unwrap_or(ci);
                                    let (lo, hi) = if start <= ci {
                                        (start, ci)
                                    } else {
                                        (ci, start)
                                    };
                                    self.display_order[lo..=hi].to_vec()
                                })
                            });
                            if let Some(range) = range {
                                if ctrl {
                                    // Shift+Ctrl+click: add the range to the selection.
                                    for x in range {
                                        multi.insert(x);
                                    }
                                } else {
                                    // Shift+click: replace the selection with the range.
                                    multi.clear();
                                    for x in range {
                                        multi.insert(x);
                                    }
                                }
                                self.anchor = Some(k.clone());
                                *single = Some(k);
                            }
                        } else if ctrl {
                            if multi.contains(&k) {
                                multi.remove(&k);
                                // The deselected item must not stay highlighted: move the single selection to the last remaining multi item (or none).
                                *single = multi.iter().next().cloned();
                            } else {
                                multi.insert(k.clone());
                                *single = Some(k.clone());
                            }
                            self.anchor = Some(k.clone());
                        } else {
                            multi.clear();
                            multi.insert(k.clone());
                            self.anchor = Some(k.clone());
                            *single = Some(k);
                        }
                    }
                }
            }
            // Gesture complete: clear the state.
            // The stale-state cleanup in `begin` handles the case where the button was released elsewhere.
            self.box_active = false;
            self.box_rect = None;
            self.press_pos = None;
            self.last_target.clear();
        }
    }

    /// Abort any in-flight gesture (e.g. when switching tabs, subtabs or shops).
    pub fn reset_gesture(&mut self) {
        self.press_pos = None;
        self.press_shift = false;
        self.press_ctrl = false;
        self.box_active = false;
        self.box_rect = None;
        self.last_target.clear();
        self.cells.clear();
    }
}

/// Scroll source for grids with a selection box: shift disables drag-panning so the box can be
/// drawn, without shift, holding left click pans the view.
pub fn grid_scroll_source(ui: &egui::Ui) -> egui::containers::scroll_area::ScrollSource {
    if ui.input(|i| i.modifiers.shift) {
        egui::containers::scroll_area::ScrollSource::SCROLL_BAR
            | egui::containers::scroll_area::ScrollSource::MOUSE_WHEEL
    } else {
        egui::containers::scroll_area::ScrollSource::ALL
    }
}

/// Paint a green outline around a selected cell's icon button.
pub fn paint_sel_outline(ui: &egui::Ui, rect: Rect, selected: bool) {
    if selected {
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(2.0_f32, Color32::LIGHT_GREEN),
            egui::StrokeKind::Inside,
        );
    }
}

/// Layout metrics of one grid: icon size, fonts and the paddings the tiles consume.
pub struct GridMetrics {
    pub icon_size: f32,
    pub font_size: f32,
    pub category_font_size: f32,
    pub label_h: f32,
    pub spacing_x: f32,
    pub spacing_y: f32,
    pub pad_x: f32,
    pub pad_y: f32,
}

impl GridMetrics {
    pub fn new(
        ui: &Ui,
        icon_size: f32,
        font_size: f32,
        category_font_size: f32,
        spacing_x: f32,
        spacing_y: f32,
    ) -> Self {
        Self {
            icon_size,
            font_size,
            category_font_size,
            label_h: ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(font_size))),
            spacing_x,
            spacing_y,
            pad_x: 2.0 * ui.spacing().button_padding.x,
            pad_y: 2.0 * ui.spacing().button_padding.y,
        }
    }

    /// Number of lines a name takes when wrapped to the tile width.
    pub fn wrapped_line_count(&self, ui: &Ui, name: &str) -> usize {
        let font = egui::FontId::proportional(self.font_size);
        let width = self.icon_size + self.pad_x;
        ui.fonts_mut(|fonts| {
            fonts
                .layout(name.to_owned(), font, Color32::WHITE, width)
                .rows
                .len()
        })
        .max(1)
    }

    /// Size of one tile. `extra_lines` counts the note lines under the name.
    pub fn tile_size(&self, display_name: &str, extra_lines: usize) -> egui::Vec2 {
        let width = self.icon_size + self.pad_x;
        let height = self.icon_size
            + self.pad_y
            + (display_name.split_whitespace().count().max(1) + extra_lines) as f32
                * (self.label_h + self.spacing_y);
        egui::vec2(width, height)
    }
}

/// A clickable tile with the normal button frame and no image.
/// Missing icons use the same framed size as image buttons, so grid columns stay aligned.
pub fn placeholder_tile(ui: &mut Ui, icon_size: f32) -> egui::Response {
    let pad = ui.spacing().button_padding;
    let size = egui::vec2(icon_size + 2.0 * pad.x, icon_size + 2.0 * pad.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.style().interact(&response);
    let mut stroke = visuals.bg_stroke;
    if stroke.color.a() == 0 {
        // Some themes use a transparent button border. The no-icon tile should still have a visible outline.
        stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    }
    ui.painter().rect(
        rect,
        2.0,
        visuals.weak_bg_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "?",
        egui::FontId::proportional(icon_size * 0.4),
        visuals.text_color(),
    );
    response.on_hover_text("No icon available for this entry.")
}

/// Yellow used by the modified-item indicators in the resalinated editor.
pub const MODIFIED_COLOR: Color32 = Color32::from_rgb(255, 220, 80);

/// Selectable list row that turns yellow when modified.
pub fn modified_selectable_label(
    ui: &mut Ui,
    selected: bool,
    text: impl Into<egui::WidgetText>,
    modified: bool,
) -> egui::Response {
    let text = text.into();
    let text = if modified {
        text.color(MODIFIED_COLOR)
    } else {
        text
    };
    ui.selectable_label(selected, text)
}

/// Name label split one word per line, centered, tinted when selected.
pub fn monster_label_styled(
    ui: &mut Ui,
    title: &str,
    font_size: f32,
    selected: bool,
    modified: bool,
) {
    let color = if modified {
        MODIFIED_COLOR
    } else if selected {
        Color32::LIGHT_GREEN
    } else {
        ui.visuals().text_color()
    };
    for word in title.split_whitespace() {
        ui.add(
            egui::Label::new(RichText::new(word).size(font_size).color(color))
                .wrap_mode(egui::TextWrapMode::Truncate)
                .halign(egui::Align::Center)
                .show_tooltip_when_elided(false),
        );
    }
}

pub fn monster_label(ui: &mut Ui, title: &str, font_size: f32, selected: bool) {
    monster_label_styled(ui, title, font_size, selected, false);
}

/// Name label that wraps at spaces when the line is too long, centered under the icon.
pub fn wrapped_label_styled(
    ui: &mut Ui,
    title: &str,
    font_size: f32,
    selected: bool,
    modified: bool,
) {
    let color = if modified {
        MODIFIED_COLOR
    } else if selected {
        Color32::LIGHT_GREEN
    } else {
        ui.visuals().text_color()
    };
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(RichText::new(title).size(font_size).color(color))
                .wrap_mode(egui::TextWrapMode::Wrap)
                .halign(egui::Align::Center),
        );
    });
}

pub fn wrapped_label(ui: &mut Ui, title: &str, font_size: f32, selected: bool) {
    wrapped_label_styled(ui, title, font_size, selected, false);
}

/// Draws one tile: framed sprite (or a placeholder while the texture loads), the wrapped name
/// and an optional one-line note. Returns the button response so the caller can wire selection
/// or toggling; call it inside a `ui.vertical` so the labels stack under the sprite.
pub fn monster_tile(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    display_name: &str,
    metrics: &GridMetrics,
    selected: bool,
    note: Option<(&str, Color32)>,
) -> egui::Response {
    monster_tile_styled(ui, texture, display_name, metrics, selected, note, false)
}

pub fn monster_tile_styled(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    display_name: &str,
    metrics: &GridMetrics,
    selected: bool,
    note: Option<(&str, Color32)>,
    modified: bool,
) -> egui::Response {
    // Always reserve and draw the same framed tile, so sprites with different transparent
    // margins still line up and keep the same visible outline.
    let pad = ui.spacing().button_padding;
    let size = egui::vec2(
        metrics.icon_size + 2.0 * pad.x,
        metrics.icon_size + 2.0 * pad.y,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.style().interact(&response);
    let mut stroke = visuals.bg_stroke;
    if stroke.color.a() == 0 {
        stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    }
    ui.painter().rect(
        rect,
        2.0,
        visuals.weak_bg_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    if let Some(texture) = texture {
        let inner = rect.shrink2(pad);
        let size = texture.size_vec2();
        let scale = (inner.width() / size.x.max(1.0))
            .min(inner.height() / size.y.max(1.0))
            .min(1.0)
            .max(0.01);
        let fitted = egui::vec2(size.x * scale, size.y * scale);
        let fitted_rect = egui::Rect::from_center_size(inner.center(), fitted);
        egui::Image::from_texture(texture).paint_at(ui, fitted_rect);
    } else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "?",
            egui::FontId::proportional(metrics.icon_size * 0.4),
            visuals.text_color(),
        );
    }
    ui.set_max_width(rect.width());
    wrapped_label_styled(ui, display_name, metrics.font_size, selected, modified);
    if let Some((text, color)) = note {
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .size((metrics.font_size - 1.0).max(6.0))
                    .color(color),
            )
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_tooltip_when_elided(true),
        );
    }
    response
}

/// One tile of a grid. The grid only needs the layout facts, the caller draws the content.
pub struct TileEntry {
    /// Opaque to the grid, handed back through the selection sets.
    pub id: usize,
    pub display_name: String,
    /// Lines the caller draws under the name, so culled tiles keep the exact height.
    pub extra_lines: usize,
}

/// A titled run of tiles, such as one item category or one cosmetics slot.
#[derive(Default)]
pub struct TileGroup {
    pub title: String,
    /// Shown after the title in gray, such as the current cosmetics value. Empty hides it.
    pub title_suffix: String,
    pub entries: Vec<TileEntry>,
    /// Extra height reserved under the icon, for taller previews or swatch bars.
    pub extra_height: f32,
    /// Center the tile content in its cell instead of left-aligning it.
    pub center: bool,
}

/// Selection state of a `tile_grid`, owned by the tab.
pub struct TileSelection<'a> {
    pub gsel: &'a mut GridSel<usize>,
    pub selected: &'a mut Option<usize>,
    /// A plain click also puts the clicked tile here.
    pub selected_many: &'a mut HashSet<usize>,
}

/// One drawn tile of a `tile_grid_row`.
pub struct TileCell {
    pub rect: Rect,
    pub id: usize,
    pub selected: bool,
}

/// Options for one row of a tile grid.
pub struct TileRowOptions<'a> {
    pub icon_size: f32,
    pub font_size: f32,
    pub category_font_size: f32,
    /// Wrap long names instead of splitting them one word per line.
    pub wrap_names: bool,
    /// Only tiles whose x-range intersects this range are drawn. `None` draws every tile.
    pub cull_x: Option<(f32, f32)>,
    pub is_selected: &'a dyn Fn(usize) -> bool,
}

/// Draws one group (header plus a single fixed-height row of tiles) inside the current `Ui`.
/// Returns the drawn cells so the caller can register selection and paint outlines.
pub fn tile_grid_row(
    ui: &mut Ui,
    group: &TileGroup,
    options: TileRowOptions<'_>,
    draw_tile: &mut dyn FnMut(&mut Ui, &TileEntry, &GridMetrics, bool) -> egui::Response,
) -> Vec<TileCell> {
    let mut cells = Vec::new();

    ui.style_mut().interaction.selectable_labels = false;
    if !group.title.is_empty() || !group.title_suffix.is_empty() {
        ui.horizontal(|ui| {
            if !group.title.is_empty() {
                ui.label(
                    RichText::new(&group.title)
                        .strong()
                        .size(options.category_font_size),
                );
            }
            if !group.title_suffix.is_empty() {
                ui.label(
                    RichText::new(&group.title_suffix)
                        .size(options.category_font_size)
                        .color(Color32::GRAY),
                );
            }
        });
    }

    let metrics = GridMetrics::new(
        ui,
        options.icon_size,
        options.font_size,
        options.category_font_size,
        8.0,
        8.0,
    );
    let grid_id = if group.title.is_empty() {
        "tile_grid_ungrouped".to_string()
    } else {
        group.title.clone()
    };
    egui::Grid::new(grid_id)
        .spacing([metrics.spacing_x, metrics.spacing_y])
        .show(ui, |ui| {
            // Every tile in a group takes the height of its tallest one, drawn or not.
            // Otherwise the rows below move as tiles scroll in and out of view.
            let gap = ui.spacing().item_spacing.y;
            let note_h = ui.text_style_height(&egui::TextStyle::Body).max(metrics.label_h);
            let text_height = group
                .entries
                .iter()
                .map(|entry| {
                    let name = if options.wrap_names {
                        let font = egui::FontId::proportional(metrics.font_size);
                        let width = metrics.icon_size + metrics.pad_x;
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout(entry.display_name.clone(), font, Color32::WHITE, width)
                        });
                        gap + galley.size().y
                    } else {
                        entry.display_name.split_whitespace().count().max(1) as f32
                            * (gap + metrics.label_h)
                    };
                    name + entry.extra_lines as f32 * (gap + note_h)
                })
                .fold(0.0, f32::max);
            let tile_height = (metrics.icon_size + metrics.pad_y + group.extra_height + text_height).ceil();
            let tile_size = egui::vec2(metrics.icon_size + metrics.pad_x, tile_height);
            let layout = if group.center {
                egui::Layout::top_down(egui::Align::Center)
            } else {
                egui::Layout::top_down(egui::Align::Min)
            };

            let mut x = 0.0f32;
            for entry in &group.entries {
                let start = x;
                let end = x + tile_size.x;
                x = end + metrics.spacing_x;
                if let Some((vp_min, vp_max)) = options.cull_x
                    && (end < vp_min || start > vp_max)
                {
                    ui.allocate_space(tile_size);
                    continue;
                }

                let is_sel = (options.is_selected)(entry.id);
                let mut response_rect = None;
                ui.allocate_ui_with_layout(tile_size, layout, |ui| {
                    ui.set_max_width(tile_size.x);
                    ui.set_min_height(tile_size.y);
                    let response = draw_tile(ui, entry, &metrics, is_sel);
                    response_rect = Some(response.rect);
                });
                if let Some(rect) = response_rect {
                    cells.push(TileCell {
                        rect,
                        id: entry.id,
                        selected: is_sel,
                    });
                }
            }
        });

    cells
}

/// Grouped grid of tiles with click, ctrl+click, shift+click and shift+drag box selection.
/// Only tiles inside the scroll viewport are drawn; the others still take their exact space so
/// positions and the scrollbar stay right. `draw_tile` draws one tile inside a `ui.vertical` and
/// returns the response of its image button. The grid adds the selection outline.
pub fn tile_grid(
    ui: &mut Ui,
    icon_size: f32,
    font_size: f32,
    category_font_size: f32,
    groups: &[TileGroup],
    wrap_names: bool,
    selection: TileSelection,
    draw_tile: &mut dyn FnMut(&mut Ui, &TileEntry, &GridMetrics, bool) -> egui::Response,
) {
    let TileSelection {
        gsel,
        selected,
        selected_many,
    } = selection;

    gsel.begin(ui);

    // Full display order (every tile, not just visible ones) so shift+click ranges work across
    // scrolled-out entries.
    gsel.display_order.clear();
    for group in groups {
        for entry in &group.entries {
            gsel.display_order.push(entry.id);
        }
    }

    egui::ScrollArea::both()
        .scroll_source(grid_scroll_source(ui))
        .auto_shrink([false; 2])
        .show_viewport(ui, |ui, viewport| {
            let metrics = GridMetrics::new(ui, icon_size, font_size, category_font_size, 8.0, 8.0);
            let overscan = 3.0 * (metrics.icon_size + metrics.pad_x);
            let vp_min = viewport.min.x - overscan;
            let vp_max = viewport.max.x + overscan;

            for group in groups {
                let cells = tile_grid_row(
                    ui,
                    group,
                    TileRowOptions {
                        icon_size,
                        font_size,
                        category_font_size,
                        wrap_names,
                        cull_x: Some((vp_min, vp_max)),
                        is_selected: &|id| {
                            *selected == Some(id)
                                || selected_many.contains(&id)
                                || gsel.is_box_hit(&id)
                        },
                    },
                    draw_tile,
                );
                for cell in cells {
                    gsel.cell(cell.rect, cell.id);
                    paint_sel_outline(ui, cell.rect, cell.selected);
                }
                ui.add_space(8.0);
            }

            gsel.update_target();
            gsel.paint(ui);
            gsel.end(ui, selected_many, selected);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, vec2};

    #[test]
    fn a_group_reserves_the_same_height_for_every_tile() {
        let ctx = egui::Context::default();
        let mut cells = Vec::new();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let group = TileGroup {
                title: "Hair".into(),
                entries: vec![
                    TileEntry {
                        id: 0,
                        display_name: "Short".into(),
                        extra_lines: 0,
                    },
                    TileEntry {
                        id: 1,
                        display_name: "A very long braided hairstyle with many words".into(),
                        extra_lines: 0,
                    },
                ],
                ..Default::default()
            };
            cells = tile_grid_row(
                ui,
                &group,
                TileRowOptions {
                    icon_size: 32.0,
                    font_size: 12.0,
                    category_font_size: 12.0,
                    wrap_names: true,
                    cull_x: None,
                    is_selected: &|_| false,
                },
                &mut |ui, _entry, metrics, _selected| placeholder_tile(ui, metrics.icon_size),
            );
        });
        output.textures_delta.clear();

        assert_eq!(cells.len(), 2);
        assert!((cells[0].rect.height() - cells[1].rect.height()).abs() < 0.01);
        assert!((cells[0].rect.top() - cells[1].rect.top()).abs() < 0.01);
        assert!(cells[0].rect.height() > 32.0);
    }

    #[test]
    fn a_row_keeps_its_height_when_tiles_scroll_out_of_view() {
        let ctx = egui::Context::default();
        let group = TileGroup {
            title: "Spells".into(),
            entries: ["Short", "The Hate-Cursed Matriarch of the Deep", "Two words"]
                .iter()
                .enumerate()
                .map(|(id, name)| TileEntry {
                    id,
                    display_name: name.to_string(),
                    extra_lines: usize::from(id == 0),
                })
                .collect(),
            ..Default::default()
        };
        let height = |cull_x| {
            let mut bottom = 0.0;
            for _ in 0..3 {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let options = TileRowOptions {
                        icon_size: 48.0,
                        font_size: 11.0,
                        category_font_size: 12.0,
                        wrap_names: true,
                        cull_x,
                        is_selected: &|_| false,
                    };
                    tile_grid_row(ui, &group, options, &mut |ui, entry, metrics, selected| {
                        let note = (entry.extra_lines > 0).then_some(("changed", Color32::RED));
                        monster_tile(ui, None, &entry.display_name, metrics, selected, note)
                    });
                    bottom = ui.min_rect().bottom();
                });
                output.textures_delta.clear();
            }
            bottom
        };
        let all_drawn = height(None);
        assert_eq!(all_drawn, height(Some((100.0, 5000.0))));
        assert_eq!(all_drawn, height(Some((-500.0, 10.0))));
        assert_eq!(all_drawn, height(Some((5000.0, 6000.0))));
    }

    #[test]
    fn a_two_word_monster_name_wraps_at_the_space() {
        let ctx = egui::Context::default();
        let mut lines = 0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let metrics = GridMetrics::new(ui, 52.0, 12.0, 13.0, 8.0, 8.0);
            lines = metrics.wrapped_line_count(ui, "Armor Guardian");
        });
        output.textures_delta.clear();
        assert_eq!(lines, 2, "Armor Guardian should wrap at the space");
    }
}

//! Shared UI helpers for the Salt and Sanctuary tools.
//!
//! The crate is split into [`theme`] (the theme model and editor), [`color`] (color parsing and
//! the picker widgets), [`grid`] (the tile grid, selection and scroll helpers), [`history`] (back and forward between tabs),
//! [`script`] (the node graph model, validator and evaluator), [`node_editor`] (the graph editor) and [`updates`] (the changelog
//! popup and the check for a newer version). Theme and color items are also re-exported at the crate root.

pub mod color;
pub mod desktop;
pub mod grid;
pub mod history;
pub mod node_editor;
pub mod script;
pub mod theme;
pub mod theme_presets;
mod theme_preview;
pub mod updates;

pub use color::*;
pub use desktop::*;
pub use history::*;
pub use theme::*;
pub use theme_presets::*;
pub use updates::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_color;
    use egui::Color32;

    #[test]
    fn hex_round_trip() {
        let color = Color32::from_rgb(18, 52, 86);
        assert_eq!(format_hex(color), "#123456");
        assert_eq!(parse_hex("#123456"), Some(color));
        assert_eq!(parse_hex("123456"), Some(color));
    }

    #[test]
    fn hex_alpha_round_trip() {
        let color = Color32::from_rgba_unmultiplied(18, 52, 86, 128);
        assert_eq!(format_hex(color), "#12345680");
        assert_eq!(parse_hex("#12345680"), Some(color));
    }

    #[test]
    fn hex_shorthand() {
        assert_eq!(parse_hex("#abc"), Some(Color32::from_rgb(0xAA, 0xBB, 0xCC)));
        assert_eq!(
            parse_hex("#abc8"),
            Some(Color32::from_rgba_unmultiplied(0xAA, 0xBB, 0xCC, 0x88))
        );
    }

    #[test]
    fn invalid_hex() {
        assert_eq!(parse_hex("nope"), None);
        assert_eq!(parse_hex("#12"), None);
    }

    #[test]
    fn hex_rejects_non_ascii_without_panicking() {
        assert_eq!(parse_hex("a\u{e9}"), None);
        assert_eq!(parse_hex("#ff\u{e9}"), None);
    }

    #[test]
    fn dark_theme_round_trips_through_visuals() {
        let theme = Theme::dark();
        let visuals = theme.to_visuals();
        assert_eq!(theme, Theme::from_visuals(&visuals));
    }

    #[test]
    fn theme_serde_round_trip() {
        let mut theme = Theme::dark();
        theme.hyperlink_color = ThemeColor(Color32::from_rgb(1, 2, 3));
        theme.override_text_color =
            Some(ThemeColor(Color32::from_rgba_unmultiplied(10, 20, 30, 128)));
        theme.window_shadow = ThemeColor(Color32::from_black_alpha(80));
        theme.disabled_alpha = 0.42;
        let json = serde_json::to_string_pretty(&theme).unwrap();
        let back: Theme = serde_json::from_str(&json).unwrap();
        assert_eq!(theme, back);
    }

    #[test]
    fn theme_serde_accepts_partial_and_missing_fields() {
        // Older configs (or hand-edited ones) may omit fields.
        let back: Theme = serde_json::from_str("{\"dark_mode\": false}").unwrap();
        assert!(!back.dark_mode);
        assert_eq!(back.panel_fill, Theme::dark().panel_fill);
    }

    #[test]
    fn contrast_color_is_readable() {
        assert_eq!(contrast_color(Color32::BLACK), Color32::WHITE);
        assert_eq!(contrast_color(Color32::WHITE), Color32::BLACK);
    }

    #[test]
    fn rgba_list_parsing() {
        assert_eq!(
            parse_rgba_list("255, 0, 0"),
            Some(Color32::from_rgb(255, 0, 0))
        );
        assert_eq!(
            parse_rgba_list("18 52 86 128"),
            Some(Color32::from_rgba_unmultiplied(18, 52, 86, 128))
        );
        assert_eq!(parse_rgba_list("300, 0, 0"), None);
        assert_eq!(parse_rgba_list("1, 2"), None);
    }

    #[test]
    fn rgba_format_round_trips_via_list() {
        let color = Color32::from_rgba_unmultiplied(18, 52, 86, 128);
        let text = format_rgba(color);
        assert_eq!(text, "18, 52, 86, 128");
        assert_eq!(parse_rgba_list(&text), Some(color));
    }

    #[test]
    fn rgba_zero_alpha_round_trips_additive() {
        // The RGBA editor and paste must not collapse a zero-alpha additive color to all zeros.
        let additive = Color32::from_rgba_premultiplied(5, 5, 5, 0);
        assert_eq!(format_rgba(additive), "5, 5, 5, 0");
        assert_eq!(parse_rgba_list("5, 5, 5, 0"), Some(additive));
        assert_eq!(parse_clipboard_color("5, 5, 5, 0"), Some(additive));
    }

    #[test]
    fn paste_detects_hex_and_rgba_interchangeably() {
        // A hex string pasted into the RGBA control (and an RGBA string into the hex control) is detected either way, since both route through `parse_clipboard_color`.
        assert_eq!(
            parse_clipboard_color("#FF8800"),
            Some(Color32::from_rgb(0xFF, 0x88, 0x00))
        );
        assert_eq!(
            parse_clipboard_color("255, 136, 0"),
            Some(Color32::from_rgb(0xFF, 0x88, 0x00))
        );
        assert_eq!(
            parse_clipboard_color("rgba(255, 136, 0, 128)"),
            Some(Color32::from_rgba_unmultiplied(255, 136, 0, 128))
        );
    }

    #[test]
    fn clipboard_color_accepts_hex_or_list() {
        assert_eq!(
            parse_clipboard_color("  #123456 "),
            Some(Color32::from_rgb(0x12, 0x34, 0x56))
        );
        assert_eq!(
            parse_clipboard_color("050505"),
            Some(Color32::from_rgb(5, 5, 5))
        );
        assert_eq!(
            parse_clipboard_color("18, 52, 86"),
            Some(Color32::from_rgb(18, 52, 86))
        );
        assert_eq!(parse_clipboard_color("not a color"), None);
    }

    #[test]
    fn hex_zero_alpha_round_trips_additive() {
        // egui's default faint background is the additive color [5, 5, 5, 0].
        let additive = Color32::from_rgba_premultiplied(5, 5, 5, 0);
        assert_eq!(format_hex(additive), "#05050500");
        assert_eq!(parse_hex("#05050500"), Some(additive));
        assert_eq!(parse_hex("05050500"), Some(additive));
    }

    #[test]
    fn rgb_function_form_parsing() {
        assert_eq!(
            parse_rgba_list("RGB(1, 2, 3)"),
            Some(Color32::from_rgb(1, 2, 3))
        );
        assert_eq!(
            parse_rgba_list("rgba(1, 2, 3, 4)"),
            Some(Color32::from_rgba_unmultiplied(1, 2, 3, 4))
        );
        assert_eq!(
            parse_clipboard_color("RGB(255,0,0)"),
            Some(Color32::from_rgb(255, 0, 0))
        );
        assert_eq!(
            parse_clipboard_color("RGBA(0, 0, 0, 128)"),
            Some(Color32::from_rgba_unmultiplied(0, 0, 0, 128))
        );
    }
}

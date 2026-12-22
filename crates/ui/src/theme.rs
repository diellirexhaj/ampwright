//! Colours, type and sizes. Few of each, on purpose.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Vec2};
use std::sync::Arc;

/// The gallery is laid out on this many logical pixels and scaled as a whole.
pub const STAGE: Vec2 = Vec2::new(1200.0, 760.0);
/// Distance of everything from the left and right edge.
pub const MARGIN: f32 = 48.0;

/// The one colour that marks what can be acted on.
pub const ACCENT: Color32 = Color32::from_rgb(0x1b, 0x2f, 0x9e);
pub const INK: Color32 = Color32::from_rgb(0x1a, 0x1b, 0x1d);
pub const QUIET: Color32 = Color32::from_rgb(0x39, 0x3b, 0x3f);
pub const WALL: Color32 = Color32::from_rgb(0xc9, 0xca, 0xcb);
pub const FLOOR: Color32 = Color32::from_rgb(0xa9, 0xaa, 0xab);
pub const PLINTH: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe7);
pub const PLINTH_TOP: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd8);
pub const SHEET: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf3);
pub const SHEET_SUNKEN: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe8);
pub const SHEET_QUIET: Color32 = Color32::from_rgb(0x58, 0x5b, 0x60);
pub const LINE: Color32 = Color32::from_rgb(0xc4, 0xc5, 0xc8);
/// Only for a signal that is damaged, always together with a word.
pub const ALARM: Color32 = Color32::from_rgb(0xa0, 0x1c, 0x13);

/// Names of the fonts that are not the default one.
const MEDIUM: &str = "medium";
const DISPLAY: &str = "display";

pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, file: &str, family: FontFamily| {
        let bytes = crate::assets::file(file);
        if let Some(bytes) = bytes {
            fonts
                .font_data
                .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        }
        let names = fonts.families.entry(family).or_default();
        if bytes.is_some() {
            names.push(name.into());
        }
        // Accents and signs that one weight lacks come from the other one.
        if name != "regular" {
            names.push("regular".into());
        }
    };
    add(
        "regular",
        "fonts/Inter-Regular.ttf",
        FontFamily::Proportional,
    );
    add(
        "medium",
        "fonts/Inter-Medium.ttf",
        FontFamily::Name(MEDIUM.into()),
    );
    add(
        "display",
        "fonts/InterDisplay-Light.ttf",
        FontFamily::Name(DISPLAY.into()),
    );
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["regular".into()]);
    fonts
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, text(12.0)),
            (TextStyle::Body, text(14.0)),
            (TextStyle::Button, text(14.0)),
            (TextStyle::Monospace, text(14.0)),
            (TextStyle::Heading, display(28.0)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.slider_width = 200.0;
        style.animation_time = 0.14;
        let v = &mut style.visuals;
        v.override_text_color = None;
        v.window_fill = SHEET;
        v.panel_fill = SHEET;
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = SHEET_SUNKEN;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = Color32::from_rgb(0xc9, 0xd0, 0xf0);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.window_stroke = Stroke::new(1.0, LINE);
        // A blinking cursor would wake the window twice a second.
        v.text_cursor.blink = false;
        let round = egui::CornerRadius::same(2);
        v.window_corner_radius = round;
        v.menu_corner_radius = round;
        let w = &mut v.widgets;
        for state in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            state.corner_radius = round;
            state.expansion = 0.0;
            state.fg_stroke = Stroke::new(1.0, INK);
            state.bg_stroke = Stroke::new(1.0, LINE);
            state.bg_fill = SHEET_SUNKEN;
            state.weak_bg_fill = SHEET_SUNKEN;
        }
        w.inactive.fg_stroke.color = ACCENT;
        w.hovered.fg_stroke.color = ACCENT;
        w.hovered.bg_stroke.color = ACCENT;
        w.active.fg_stroke.color = ACCENT;
        w.active.bg_stroke = Stroke::new(2.0, ACCENT);
        w.open.fg_stroke.color = ACCENT;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn all_text_is_readable() {
        for (text, ground) in [
            (INK, WALL),
            (QUIET, WALL),
            (ACCENT, WALL),
            (ALARM, WALL),
            (INK, FLOOR),
            (QUIET, FLOOR),
            (ACCENT, FLOOR),
            (INK, SHEET),
            (SHEET_QUIET, SHEET),
            (SHEET_QUIET, SHEET_SUNKEN),
            (ACCENT, SHEET_SUNKEN),
            (ALARM, SHEET),
        ] {
            let c = contrast(text, ground);
            assert!(c >= 4.5, "{text:?} on {ground:?}: {c:.2}");
        }
    }

    /// The light in the pictures falls off towards the corners, where most of the words are.
    #[test]
    fn the_pictures_are_bright_enough_behind_the_words() {
        // Left, top, right and bottom on the stage.
        let room = [[48, 24, 1152, 50], [48, 85, 400, 300], [48, 712, 1152, 750]];
        let close = [
            [48, 24, 1152, 50],
            [48, 484, 1152, 690],
            [48, 712, 1152, 750],
        ];
        for (name, areas) in [("ui/room.webp", room), ("ui/close.webp", close)] {
            let Some(bytes) = crate::assets::file(name) else {
                continue;
            };
            let picture = image::load_from_memory(bytes).unwrap().into_rgb8();
            let scale = picture.width() as f32 / crate::STAGE.x;
            for [left, top, right, bottom] in areas {
                let mut darkest = Color32::WHITE;
                for y in (top..bottom).step_by(2) {
                    for x in (left..right).step_by(2) {
                        let at = |v: i32| (v as f32 * scale) as u32;
                        let [r, g, b] = picture.get_pixel(at(x), at(y)).0;
                        let c = Color32::from_rgb(r, g, b);
                        // The line between wall and floor is dark on purpose.
                        if luminance(c) < luminance(darkest) && !(640..=650).contains(&y) {
                            darkest = c;
                        }
                    }
                }
                for text in [QUIET, ACCENT] {
                    let c = contrast(text, darkest);
                    assert!(c >= 4.5, "{name} at {left}, {top}: {darkest:?}, {c:.2}");
                }
            }
        }
    }

    #[test]
    fn the_fonts_come_with_their_licence() {
        assert!(crate::assets::file("fonts/OFL.txt").is_some());
        let fonts = fonts();
        assert!(fonts.font_data.contains_key("regular"));
    }
}

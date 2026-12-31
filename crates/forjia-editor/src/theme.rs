//! Colours, fonts and sizes. Everything the window draws takes them from here.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{
    Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    FontTweak, Margin, RichText, Stroke, Style, TextStyle, Theme, Vec2,
};

/// The colours of a theme: neutral greys, and one gold for what is under way.
pub struct Colors {
    /// Text and what is proven.
    pub ink: Color32,
    /// Secondary text. Contrast over 4.5 on every surface.
    pub soft_ink: Color32,
    /// What an agent works on now, and the main action.
    pub gold: Color32,
    /// The same gold for marks and thin lines.
    pub gold_mark: Color32,
    /// The same gold where it has to be read as text.
    pub gold_text: Color32,
    /// What waits for a review.
    pub blue: Color32,
    /// What failed.
    pub red: Color32,
    /// Bars and panels.
    pub panel: Color32,
    /// Cards, fields and menus, over the panels and the board.
    pub surface: Color32,
    /// The row under the pointer.
    pub hover: Color32,
    /// The row or the tool that is chosen.
    pub chosen: Color32,
    /// Lines between panels.
    pub line: Color32,
    /// The edge of cards, fields and buttons.
    pub edge: Color32,
    /// The board.
    pub board: Color32,
    /// The dots of the board.
    pub grid: Color32,
}

/// Text over gold, in both themes.
pub const ON_GOLD: Color32 = Color32::from_rgb(0x1c, 0x16, 0x05);

static LIGHT: Colors = Colors {
    ink: Color32::from_rgb(0x17, 0x17, 0x17),
    soft_ink: Color32::from_rgb(0x66, 0x66, 0x66),
    gold: Color32::from_rgb(0xf2, 0xb1, 0x2c),
    gold_mark: Color32::from_rgb(0xc4, 0x83, 0x00),
    gold_text: Color32::from_rgb(0x8a, 0x5c, 0x00),
    blue: Color32::from_rgb(0x35, 0x63, 0xe9),
    red: Color32::from_rgb(0xb3, 0x26, 0x1e),
    panel: Color32::from_rgb(0xfc, 0xfc, 0xfc),
    surface: Color32::WHITE,
    hover: Color32::from_rgb(0xf4, 0xf4, 0xf4),
    chosen: Color32::from_rgb(0xec, 0xec, 0xec),
    line: Color32::from_rgb(0xe6, 0xe6, 0xe6),
    edge: Color32::from_rgb(0xd6, 0xd6, 0xd6),
    board: Color32::from_rgb(0xf7, 0xf7, 0xf7),
    grid: Color32::from_rgb(0xdd, 0xdd, 0xdd),
};

static DARK: Colors = Colors {
    ink: Color32::from_rgb(0xfa, 0xfa, 0xfa),
    soft_ink: Color32::from_rgb(0xa0, 0xa0, 0xa0),
    gold: Color32::from_rgb(0xf5, 0xb8, 0x3d),
    gold_mark: Color32::from_rgb(0xf5, 0xb8, 0x3d),
    gold_text: Color32::from_rgb(0xf5, 0xb8, 0x3d),
    blue: Color32::from_rgb(0x82, 0xa8, 0xff),
    red: Color32::from_rgb(0xff, 0x7b, 0x6e),
    panel: Color32::from_rgb(0x17, 0x17, 0x17),
    surface: Color32::from_rgb(0x1f, 0x1f, 0x1f),
    hover: Color32::from_rgb(0x24, 0x24, 0x24),
    chosen: Color32::from_rgb(0x2e, 0x2e, 0x2e),
    line: Color32::from_rgb(0x2e, 0x2e, 0x2e),
    edge: Color32::from_rgb(0x3e, 0x3e, 0x3e),
    board: Color32::from_rgb(0x12, 0x12, 0x12),
    grid: Color32::from_rgb(0x2c, 0x2c, 0x2c),
};

/// The colours of the theme that the window has now.
pub fn colors(context: &Context) -> &'static Colors {
    colors_of(context.theme())
}

fn colors_of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// Corners of cards, buttons and fields.
pub const CORNER: u8 = 6;
/// Size of the text of the window.
pub const TEXT: f32 = 12.0;
/// Size of secondary text.
pub const SMALL_TEXT: f32 = 11.0;
const BUTTON_HEIGHT: f32 = 24.0;

const STRONG: &str = "strong";
const HAND: &str = "hand";

/// Text that stands out.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(STRONG.into()))
}

/// Text of what is not built yet.
pub fn hand(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(HAND.into()))
}

/// Text of the window.
pub fn plain(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Gives a window the look of the editor, in the theme of the system or the one that was chosen.
pub fn apply(context: &Context) {
    context.set_fonts(fonts());
    for theme in [Theme::Light, Theme::Dark] {
        context.style_mut_of(theme, |style| set_style(style, colors_of(theme)));
    }
}

fn set_style(style: &mut Style, colors: &Colors) {
    style.text_styles = [
        (TextStyle::Body, plain(TEXT)),
        (TextStyle::Button, plain(TEXT)),
        (TextStyle::Small, plain(SMALL_TEXT)),
        (TextStyle::Heading, strong(16.0)),
        (TextStyle::Monospace, FontId::monospace(SMALL_TEXT)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(10.0, 3.0);
    style.spacing.interact_size.y = BUTTON_HEIGHT;
    style.spacing.menu_margin = Margin::same(4);
    let visuals = &mut style.visuals;
    visuals.panel_fill = colors.panel;
    visuals.window_fill = colors.surface;
    visuals.window_stroke = Stroke::new(1.0, colors.edge);
    visuals.window_corner_radius = CornerRadius::same(CORNER);
    visuals.menu_corner_radius = CornerRadius::same(CORNER);
    visuals.text_edit_bg_color = Some(colors.surface);
    visuals.weak_text_color = Some(colors.soft_ink);
    visuals.hyperlink_color = colors.gold_text;
    visuals.selection.bg_fill = colors.chosen;
    visuals.selection.stroke = Stroke::new(1.0, colors.ink);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = colors.panel;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.line);
    for (widget, fill, edge) in [
        (&mut widgets.inactive, colors.surface, colors.edge),
        (&mut widgets.hovered, colors.hover, colors.soft_ink),
        (&mut widgets.active, colors.chosen, colors.soft_ink),
        (&mut widgets.open, colors.hover, colors.edge),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, edge);
    }
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.fg_stroke = Stroke::new(1.0, colors.ink);
        widget.corner_radius = CornerRadius::same(CORNER);
        widget.expansion = 0.0;
    }
}

/// The one button of a page that does what the page is for.
pub fn main_button(text: &str) -> Button<'_> {
    let text = RichText::new(text).font(strong(TEXT)).color(ON_GOLD);
    // The same in both themes, so it can be found without looking for it.
    Button::new(text).fill(LIGHT.gold)
}

fn fonts() -> FontDefinitions {
    let inter = include_bytes!("../assets/fonts/Inter.ttf");
    let shantell = include_bytes!("../assets/fonts/ShantellSans.ttf");
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, bytes: &'static [u8], weight: f32| {
        let coords = VariationCoords::new([(b"wght", weight)]);
        let tweak = FontTweak { coords, ..FontTweak::default() };
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes).tweak(tweak)));
    };
    add("inter", inter, 400.0);
    add("inter-strong", inter, 550.0);
    add("shantell", shantell, 400.0);
    // Inter goes after the other two for the letters that they do not have.
    let families = [
        (FontFamily::Proportional, vec!["inter"]),
        (FontFamily::Monospace, vec!["inter"]),
        (FontFamily::Name(STRONG.into()), vec!["inter-strong", "inter"]),
        (FontFamily::Name(HAND.into()), vec!["shantell", "inter"]),
    ];
    for (family, names) in families {
        fonts.families.insert(family, names.into_iter().map(str::to_owned).collect());
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast between two colours, as WCAG 2 measures it.
    fn contrast(one: Color32, other: Color32) -> f32 {
        let light = |color: Color32| {
            let [r, g, b, _] = color.to_array().map(|part| {
                let part = f32::from(part) / 255.0;
                if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (one, other) = (light(one), light(other));
        one.max(other) / one.min(other)
    }

    #[test]
    fn every_text_can_be_read_in_both_themes() {
        for (name, colors) in [("light", &LIGHT), ("dark", &DARK)] {
            for (surface, back) in [
                ("panel", colors.panel),
                ("surface", colors.surface),
                ("board", colors.board),
                ("hover", colors.hover),
            ] {
                for (text, ink) in [
                    ("ink", colors.ink),
                    ("soft", colors.soft_ink),
                    ("gold", colors.gold_text),
                    ("blue", colors.blue),
                    ("red", colors.red),
                ] {
                    let found = contrast(ink, back);
                    assert!(found >= 4.5, "{text} on the {surface} of {name}: {found}");
                }
            }
            assert!(contrast(colors.gold_mark, colors.panel) >= 3.0, "{name}");
            assert!(contrast(ON_GOLD, colors.gold) >= 7.0);
        }
    }
}

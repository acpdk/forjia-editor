//! Colours, fonts and sizes. Everything the window draws takes them from here.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak,
    Margin, Stroke, TextStyle, Theme, Vec2,
};

/// Text and what is proven.
pub const INK: Color32 = Color32::from_rgb(0x1f, 0x23, 0x30);
/// Secondary text. Contrast of 5.9 on white.
pub const SOFT_INK: Color32 = Color32::from_rgb(0x5d, 0x63, 0x73);
/// What an agent works on now, and the main action.
pub const ORANGE: Color32 = Color32::from_rgb(0xf2, 0x7a, 0x2e);
/// What waits for a review, and what is selected.
pub const BLUE: Color32 = Color32::from_rgb(0x35, 0x63, 0xe9);
/// What failed.
pub const RED: Color32 = Color32::from_rgb(0xb3, 0x26, 0x1e);
/// Bars and panels.
pub const PANEL: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf7);
/// Lines between panels.
pub const LINE: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe6);
/// The edge of what is finished.
pub const EDGE: Color32 = Color32::from_rgb(0xb9, 0xbf, 0xcc);
/// The board.
pub const BOARD: Color32 = Color32::from_rgb(0xfb, 0xfb, 0xfc);
/// The dots of the board.
pub const GRID: Color32 = Color32::from_rgb(0xd9, 0xdc, 0xe4);
/// The row or the card under the pointer or chosen.
pub const CHOSEN: Color32 = Color32::from_rgb(0xe4, 0xe7, 0xee);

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

/// Gives a window the look of the editor.
pub fn apply(context: &Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Light);
    context.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, plain(TEXT)),
            (TextStyle::Button, plain(TEXT)),
            (TextStyle::Small, plain(SMALL_TEXT)),
            (TextStyle::Heading, strong(16.0)),
            (TextStyle::Monospace, FontId::monospace(SMALL_TEXT)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(8.0, 3.0);
        style.spacing.interact_size.y = BUTTON_HEIGHT;
        style.spacing.menu_margin = Margin::same(4);
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::WHITE;
        visuals.window_fill = Color32::WHITE;
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.selection.bg_fill = CHOSEN;
        visuals.selection.stroke = Stroke::new(1.0, INK);
        visuals.widgets.noninteractive.fg_stroke.color = INK;
        visuals.widgets.noninteractive.bg_stroke.color = LINE;
        visuals.widgets.inactive.fg_stroke.color = INK;
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(4);
            widget.expansion = 0.0;
        }
    });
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
    add("inter-strong", inter, 600.0);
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

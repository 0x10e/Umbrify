//! A whole scheme from one color.

use super::{mix, readable, Colors, Hex};
use serde::{Deserialize, Serialize};
use umbrify_model::RgbColor;

choices!(
    Shade {
        #[default]
        Dark = "Dark",
        /// For screens that turn black pixels off.
        Black = "Black",
        /// As dark, and full of the color.
        Deep = "Deep",
        Light = "Light",
        Pastel = "Pastel",
    }
);

impl Colors {
    pub fn from_accent(accent: RgbColor, shade: Shade) -> Self {
        let (black, white) = (RgbColor::from_u32(0), RgbColor::from_u32(0xffffff));
        let dark = |part: f32, grey: u32| mix(RgbColor::from_u32(grey), accent, part);
        let (window, panel) = match shade {
            Shade::Dark => (dark(0.03, 0x060606), dark(0.05, 0x101010)),
            Shade::Black => (black, dark(0.02, 0x090909)),
            Shade::Deep => (dark(0.09, 0), dark(0.17, 0)),
            Shade::Light => (mix(RgbColor::from_u32(0xe8e8e8), accent, 0.08), mix(white, accent, 0.02)),
            Shade::Pastel => (mix(white, accent, 0.3), mix(white, accent, 0.14)),
        };
        let light = matches!(shade, Shade::Light | Shade::Pastel);
        let (ink, back) = if light { (black, white) } else { (white, black) };
        let text = mix(ink, accent, if light { 0.1 } else { 0.04 });
        let (raised, hover) = if light {
            (mix(panel, back, 0.6), mix(panel, ink, 0.07))
        } else {
            (mix(panel, ink, 0.06), mix(panel, ink, 0.12))
        };
        Self {
            window: Hex(window),
            panel: Hex(panel),
            raised: Hex(raised),
            hover: Hex(hover),
            text: Hex(text),
            subdued: Hex(mix(text, panel, 0.32)),
            accent: Hex(readable(accent, &[panel, raised], 4.5)),
            sidebar: None,
            sidebar_text: None,
            player: Some(Hex(mix(panel, if light { white } else { ink }, 0.03))),
            line: None,
            error: None,
            glow: None,
            light: (shade == Shade::Black).then_some(0.),
        }
    }
}

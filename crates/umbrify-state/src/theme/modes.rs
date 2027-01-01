//! Interface modes: how the window is laid out, whatever the colors are. One lies over every theme until the user takes it
//! off, and the editor puts it into an own theme.

use super::{Arrangement, Backdrop, Density, Panels, PlayerBar, Sidebar, Style};
use serde::{Deserialize, Serialize};

choices!(
    Mode {
        /// What the theme says.
        #[default]
        Theme = "As in the theme",
        Compact = "Compact",
        Glass = "Liquid Glass",
        Deck = "Deck",
        Efficient = "Efficient",
    }
);

impl Mode {
    pub fn about(self) -> &'static str {
        match self {
            Self::Theme => "Every theme looks as its author made it.",
            Self::Compact => "Low rows and narrow gaps, for as much as possible at once.",
            Self::Glass => "Panels of thick glass that bend the playing cover at their edges.",
            Self::Deck => "Another layout: the player on top, the song on the left, the library on the right.",
            Self::Efficient => {
                "Least work for graphics card, processor and memory: no backdrop, no movement, no Canvas."
            }
        }
    }

    /// The style of a theme with this mode over it. Its font, its picture and its colors stay.
    pub fn dress(self, style: &Style) -> Style {
        let mut s = style.clone();
        let corners = |s: &mut Style, [panel, card, control, cover]: [f32; 4]| {
            (s.panel_radius, s.card_radius, s.control_radius, s.cover_radius) = (panel, card, control, cover);
        };
        let solid = |s: &mut Style| (s.backdrop, s.clear, s.player_clear) = (Backdrop::Plain, 0., None);
        if !matches!(self, Self::Theme | Self::Efficient) {
            s.arrangement = Arrangement::Usual;
        }
        match self {
            Self::Theme => {}
            Self::Compact => {
                corners(&mut s, [4., 4., 3., 3.]);
                (s.panels, s.player, s.sidebar) = (Panels::Plain, PlayerBar::Full, Sidebar::Panel);
                (s.density, s.gap) = (Density::Compact, 4.);
            }
            Self::Glass => {
                corners(&mut s, [24., 16., 12., 12.]);
                (s.panels, s.player, s.sidebar) = (Panels::Liquid, PlayerBar::Rounded, Sidebar::Panel);
                (s.backdrop, s.clear, s.player_clear, s.blur) = (Backdrop::Cover, 0.55, Some(0.65), 0.25);
                s.gap = 12.;
            }
            Self::Deck => {
                corners(&mut s, [14., 10., 8., 8.]);
                (s.panels, s.player, s.sidebar) = (Panels::Plain, PlayerBar::Floating, Sidebar::Panel);
                (s.arrangement, s.density, s.gap) = (Arrangement::Deck, Density::Normal, 8.);
            }
            Self::Efficient => {
                solid(&mut s);
                if s.panels == Panels::Floating {
                    s.panels = Panels::Plain;
                }
            }
        }
        s
    }
}

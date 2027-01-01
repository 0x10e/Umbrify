//! Themes: data, never code. A theme has colors by role in one or more schemes and says how panels, covers and bars look.
//! The interface turns it into what it draws with. The format is described in `docs/themes.md`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::LazyLock;
use umbrify_model::RgbColor;

macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $item:ident = $label:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$note])* $item),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$item),+];
            pub fn label(self) -> &'static str { match self { $(Self::$item => $label),+ } }
        }
    };
}

mod color;
mod import;
mod modes;
mod palette;
pub use color::{contrast, is_dark, mix, readable, Ground, Resolved};
pub use import::{import, Imported};
pub use modes::Mode;
pub use palette::Shade;

pub const VERSION: u32 = 1;
/// The look of the official client. It is drawn with the measured values, not with derived ones.
pub const ORIGINAL: &str = "original";

/// A color as `#rrggbb`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hex(pub RgbColor);

impl Hex {
    pub const fn new(rgb: u32) -> Self {
        Self(RgbColor::from_u32(rgb))
    }
}

impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&format_args!("#{:06x}", self.0.to_u32()))
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let digits = text.trim().trim_start_matches('#');
        if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(serde::de::Error::custom(format!("{text:?} is no color like #1ed760")));
        }
        RgbColor::from_hex(digits).map(Self).ok_or_else(|| serde::de::Error::custom("no color"))
    }
}

/// What a scheme has to say. Everything that is `None` is derived from the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colors {
    /// Behind the panels.
    pub window: Hex,
    /// The page, the library and the right panel.
    pub panel: Hex,
    /// Cards, menus and fields.
    pub raised: Hex,
    /// The same under the pointer.
    pub hover: Hex,
    pub text: Hex,
    pub subdued: Hex,
    pub accent: Hex,
    /// The library, when it has a color of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar_text: Option<Hex>,
    /// The bar of the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Hex>,
    /// Lines between and around things.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Hex>,
    /// The other end of a gradient behind the panels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<Hex>,
    /// How strong the light of the song is, from 0 to 1, for [`Backdrop::Playing`]. All of it without a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scheme {
    pub name: String,
    #[serde(flatten)]
    pub colors: Colors,
}

choices!(
    /// How the three large panels stand in the window.
    Panels {
        #[default]
        Plain = "Plain",
        /// With a shadow, as if they were above the window.
        Floating = "Floating",
        /// A thin line around each.
        Outlined = "Outlined",
        /// Thick glass whose round edges bend what is behind them.
        Liquid = "Liquid Glass",
    }
);
choices!(
    /// Where the parts of the window are.
    Arrangement {
        /// The library on the left, the song on the right, the player below.
        #[default]
        Usual = "Usual",
        /// The library on the right, the song on the left.
        Mirrored = "Mirrored",
        /// The player at the top, and the sides as when they are mirrored.
        Deck = "Player on top",
    }
);
choices!(
    /// The bar of the player at the bottom.
    PlayerBar {
        /// Over the whole width, without a ground of its own.
        #[default]
        Full = "Full width",
        /// On a panel of its own.
        Floating = "Floating",
        /// The same with round ends.
        Rounded = "Rounded",
        /// Three panels, each as wide as the one above it. The line of the song fills the middle one.
        Columns = "Under the panels",
        /// A short one in the middle of the window.
        Island = "Island",
        /// A low one, with the buttons and the line in one row.
        Slim = "Slim",
        /// A high one with a large cover.
        Tall = "Large",
    }
);
choices!(
    /// What can be left out of the player.
    Part {
        #[default]
        Shuffle = "Shuffle",
        Repeat = "Repeat",
        Lyrics = "Lyrics",
        Queue = "Queue",
        Devices = "Devices",
        Volume = "Volume",
        Miniplayer = "Miniplayer",
        FullScreen = "Full screen",
    }
);

/// How the user wants the player, whatever theme is on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerLook {
    /// As the theme says without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<PlayerBar>,
    pub hidden: Vec<Part>,
}

impl PlayerLook {
    pub fn has(&self, part: Part) -> bool {
        !self.hidden.contains(&part)
    }
}
choices!(
    /// The library on the left.
    Sidebar {
        #[default]
        Panel = "Panel",
        /// Without a panel, directly on the window.
        Open = "No panel",
        /// Up to the edge of the window.
        Edge = "To the edge",
    }
);
choices!(
    Density {
        Compact = "Compact",
        #[default]
        Normal = "Normal",
        Roomy = "Roomy",
    }
);
choices!(
    Font {
        /// The font of Spotify where it is installed, otherwise Figtree.
        #[default]
        Spotify = "Spotify",
        System = "System",
        Mono = "Monospace",
        Serif = "Serif",
    }
);
choices!(
    /// What is behind the panels.
    Backdrop {
        #[default]
        Plain = "Plain",
        Gradient = "Gradient",
        /// The cover of the playing song, blurred.
        Cover = "Playing cover",
        /// A picture of the user.
        Picture = "Own picture",
        /// Light from below on the left in the color of the playing cover. Without a song it is dark.
        Playing = "Light of the song",
    }
);
choices!(
    /// The part of the progress line that was played.
    Progress {
        #[default]
        Even = "Even",
        /// As thick as the song was loud.
        Trail = "As loud as the song",
    }
);
choices!(
    /// What moves along a line, and in a switch.
    Handle {
        #[default]
        Ball = "Ball",
        /// An upright bar, as the eyes of Umbra are.
        Eye = "Eye",
    }
);
choices!(
    /// The ground of something that has a cover.
    Tone {
        #[default]
        Plain = "Plain",
        /// Some of the color of its cover.
        Cover = "Color of the cover",
    }
);

choices!(
    /// What a button to play looks like.
    PlayShape {
        #[default]
        Circle = "Circle",
        /// The head of the icon. The bars of pause are his eyes.
        Grave = "Umbra",
    }
);
choices!(
    /// What stands beside the song and the list that play.
    PlayingSign {
        #[default]
        Bars = "Bars",
        /// The icon, nodding.
        Grave = "Umbra",
    }
);
choices!(
    /// How the library shows which page is open.
    OpenMark {
        /// With a lighter ground.
        #[default]
        Ground = "Lighter",
        /// The same, and a line at its left.
        Line = "With a line",
    }
);
choices!(
    /// The button of the menu at the top left.
    MenuButton {
        #[default]
        Dots = "Dots",
        /// The icon beside the dots.
        Logo = "With the logo",
    }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub panels: Panels,
    pub arrangement: Arrangement,
    pub player: PlayerBar,
    pub sidebar: Sidebar,
    pub density: Density,
    pub font: Font,

    // What umbrify has of its own.
    pub play_shape: PlayShape,
    pub playing_sign: PlayingSign,
    pub open_mark: OpenMark,
    pub menu_button: MenuButton,

    pub backdrop: Backdrop,
    /// Path of the picture for [`Backdrop::Picture`]. It stays on this computer and is never exported.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// In points. Between the panels, and around them.
    pub gap: f32,
    pub panel_radius: f32,
    pub card_radius: f32,
    pub control_radius: f32,
    pub cover_radius: f32,
    /// How much of the backdrop is seen through the panels, from 0 to 1.
    pub clear: f32,
    /// How blurred the backdrop is, from 0 to 1.
    pub blur: f32,
    /// How much of a cover's color the header of a page takes, from 0 to 1.
    pub tint: f32,
    /// Things move. Without it changes are immediate.
    pub animated: bool,

    // Line and light. As it was before unless a theme asks for something else.
    pub progress: Progress,
    pub handle: Handle,
    /// The shortcuts at the top of Home.
    pub shortcuts: Tone,
    /// The row of the library whose page is open.
    pub open_row: Tone,
    /// Like `clear`, for the bar of the player. The same as `clear` when it is not given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_clear: Option<f32>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            panels: Panels::Plain,
            arrangement: Arrangement::Usual,
            player: PlayerBar::Full,
            sidebar: Sidebar::Panel,
            density: Density::Normal,
            font: Font::Spotify,
            play_shape: PlayShape::Circle,
            playing_sign: PlayingSign::Bars,
            open_mark: OpenMark::Ground,
            menu_button: MenuButton::Dots,
            backdrop: Backdrop::Plain,
            picture: String::new(),
            gap: 8.0,
            panel_radius: 8.0,
            card_radius: 6.0,
            control_radius: 4.0,
            cover_radius: 4.0,
            clear: 0.0,
            blur: 0.6,
            tint: 1.0,
            animated: true,
            progress: Progress::Even,
            handle: Handle::Ball,
            shortcuts: Tone::Plain,
            open_row: Tone::Plain,
            player_clear: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub version: u32,
    /// Lower case letters, digits and hyphens. Own themes start with `own-`.
    pub id: String,
    pub name: String,
    /// One sentence about the look.
    pub about: String,
    /// Where the colors or the idea come from, with the names of the authors.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub credit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub license: String,
    pub style: Style,
    pub schemes: Vec<Scheme>,
}

/// At most this many schemes of one theme, and own themes.
const MOST: usize = 64;

impl Theme {
    /// Reads a theme file. Values out of range are brought into it, so that no file can break the interface.
    pub fn parse(text: &str) -> Result<Self, String> {
        let theme: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if theme.version > VERSION {
            return Err("It was made for a newer version of umbrify.".into());
        }
        if theme.schemes.is_empty() {
            return Err("It has no colors.".into());
        }
        Ok(theme.tidy())
    }

    pub fn tidy(mut self) -> Self {
        let cut = |s: &mut String, most: usize| {
            *s = s.chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().to_owned();
        };
        for (text, most) in [
            (&mut self.id, 64),
            (&mut self.name, 40),
            (&mut self.about, 200),
            (&mut self.credit, 200),
            (&mut self.source, 200),
            (&mut self.license, 60),
        ] {
            cut(text, most);
        }
        if self.name.is_empty() {
            self.name = "My theme".into();
        }
        self.schemes.truncate(MOST);
        self.schemes.iter_mut().for_each(|s| cut(&mut s.name, 40));
        let s = &mut self.style;
        let fit = |v: &mut f32, most: f32, usual: f32| *v = if v.is_finite() { v.clamp(0., most) } else { usual };
        fit(&mut s.gap, 24., 8.);
        fit(&mut s.panel_radius, 32., 8.);
        fit(&mut s.card_radius, 24., 6.);
        fit(&mut s.control_radius, 16., 4.);
        fit(&mut s.cover_radius, 28., 4.);
        fit(&mut s.clear, 0.9, 0.);
        fit(&mut s.blur, 1., 0.6);
        fit(&mut s.tint, 1., 1.);
        s.player_clear.iter_mut().for_each(|v| fit(v, 0.9, 0.));
        self.schemes.iter_mut().flat_map(|s| &mut s.colors.light).for_each(|v| fit(v, 1., 1.));
        self.version = VERSION;
        self
    }

    /// For a file. The path of a picture says something about this computer, so it is left out.
    pub fn export(&self) -> String {
        let mut theme = self.clone();
        if !std::mem::take(&mut theme.style.picture).is_empty() || theme.style.backdrop == Backdrop::Picture {
            theme.style.backdrop = Backdrop::Plain;
        }
        serde_json::to_string_pretty(&theme).unwrap_or_default()
    }

    pub fn is_own(&self) -> bool {
        self.id.starts_with("own-")
    }

    /// The scheme of this name, or the first one.
    pub fn scheme(&self, name: &str) -> &Scheme {
        self.schemes.iter().find(|s| s.name == name).unwrap_or(&self.schemes[0])
    }
}

macro_rules! files {
    ($($name:literal),+ $(,)?) => { &[$(($name, include_str!(concat!("../../themes/", $name, ".json")))),+] };
}

const FILES: &[(&str, &str)] = files![
    "umbrify",
    "original",
    "ember",
    "paper",
    "haze",
    "catppuccin",
    "rose-pine",
    "tokyo-night",
    "dracula",
    "nord",
    "gruvbox",
    "sleek",
    "dribbblish",
    "comfy",
    "bloom",
    "ziro",
    "text",
    "starry-night",
    "solarized",
    "everforest",
    "kanagawa",
    "neon-dusk",
    "clear-sight",
    "deep-sea",
    "sunset",
    "blossom",
    "espresso",
    "phosphor",
];

/// The themes that come with the program, in the order in which they are shown.
pub fn built_in() -> &'static [Theme] {
    static THEMES: LazyLock<Vec<Theme>> =
        LazyLock::new(|| FILES.iter().filter_map(|(_, text)| Theme::parse(text).ok()).collect());
    &THEMES
}

/// What stands in for a theme that is not there any more, and for colors that a theme leaves out.
pub fn original() -> &'static Theme {
    let themes = built_in();
    themes.iter().find(|t| t.id == ORIGINAL).unwrap_or(&themes[0])
}

/// What the user chose. It is part of the settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    pub scheme: String,
    /// The accent follows the cover of the playing song.
    pub from_cover: bool,
    /// Lies over whichever theme is on.
    pub mode: Mode,
    /// Lies over the mode.
    pub player: PlayerLook,
    /// One theme by day and one by night.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily: Option<Daily>,
    /// Themes the user made or imported.
    pub own: Vec<Theme>,
}

/// A theme and its scheme for each half of the day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    pub day: (String, String),
    pub night: (String, String),
    /// Which of them is on. Not known after a start.
    #[serde(skip)]
    by_day: Option<bool>,
}

/// The hours in which it is day.
pub const DAY: std::ops::Range<i64> = 7..19;

/// Whether it is day `at` these seconds of the calendar on the wall, and how many seconds that lasts.
fn day_at(at: i64) -> (bool, i64) {
    let now = at.rem_euclid(86_400);
    let [dawn, dusk] = [DAY.start * 3600, DAY.end * 3600];
    match now {
        now if now < dawn => (false, dawn - now),
        now if now < dusk => (true, dusk - now),
        now => (false, 86_400 + dawn - now),
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ORIGINAL.into(),
            scheme: String::new(),
            from_cover: false,
            mode: Mode::Theme,
            player: PlayerLook::default(),
            daily: None,
            own: Vec::new(),
        }
    }
}

impl Appearance {
    pub fn find(&self, id: &str) -> Option<&Theme> {
        built_in().iter().chain(&self.own).find(|t| t.id == id)
    }

    /// After loading: files can be changed by hand.
    pub(crate) fn tidy(&mut self) {
        self.own.retain(|t| t.is_own() && !t.schemes.is_empty());
        self.own.truncate(MOST);
        self.own = std::mem::take(&mut self.own).into_iter().map(Theme::tidy).collect();
    }

    fn free_id(&self) -> String {
        let taken = |n: &usize| self.own.iter().any(|t| t.id == format!("own-{n}"));
        format!("own-{}", (1..).find(|n| !taken(n)).unwrap_or(1))
    }
}

/// What the user does on the Themes page.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Choose {
        theme: String,
        scheme: String,
    },
    /// Shows it until the next one, without choosing it.
    Preview(Option<(String, String)>),
    /// Shows it on every page until the user keeps it or ends that.
    Hold(Option<(String, String)>),
    FromCover(bool),
    Mode(Mode),
    Player(PlayerLook),
    /// One theme by day and one by night. What is chosen counts for the half in which that happens.
    Daily(bool),
    /// Opens the editor with a copy of the theme that is on.
    Edit,
    /// The editor changed something. It is seen at once.
    Draft(Box<Theme>),
    /// Keeps what the editor has and turns it on.
    Save,
    Discard,
    Delete(String),
    /// The host read a file: its name and content.
    Import {
        file: String,
        text: String,
    },
    /// The host has a picture for the editor.
    Picture(String),
    /// The host wrote a file, or could not.
    Exported(Result<String, String>),
}

/// What came of the last file.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Imported(Box<Imported>),
    Exported(String),
    Failed(String),
    /// There are as many own themes as fit.
    Full,
}

/// What lasts only until the program ends.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub preview: Option<(String, String)>,
    /// Like `preview`, and it stays when the page changes.
    pub held: Option<(String, String)>,
    pub draft: Option<Box<Theme>>,
    pub notice: Option<Notice>,
    /// The style of the theme that is shown with the mode over it, where that changes something.
    worn: Option<Box<Style>>,
}

impl crate::App {
    /// The theme and the scheme that are shown now.
    pub fn theme(&self) -> (&Theme, &Scheme) {
        let look = &self.settings.appearance;
        let (theme, scheme) = match (&self.look.draft, self.look.preview.as_ref().or(self.look.held.as_ref())) {
            (_, Some((id, scheme))) => (look.find(id), scheme),
            (Some(draft), None) => (Some(&**draft), &look.scheme),
            _ => (look.find(&look.theme), &look.scheme),
        };
        let theme = theme.unwrap_or(original());
        (theme, theme.scheme(scheme))
    }

    /// The style that is shown now: that of the theme, with the mode over it.
    pub fn style(&self) -> &Style {
        self.look.worn.as_deref().unwrap_or(&self.theme().0.style)
    }

    /// Nothing moves: the user wants it so, or saves power.
    pub fn is_calm(&self) -> bool {
        self.settings.reduce_motion || self.saves_power()
    }

    pub fn saves_power(&self) -> bool {
        self.settings.appearance.mode == Mode::Efficient
    }

    /// Whether the panel plays the short videos of songs.
    pub fn plays_canvas(&self) -> bool {
        self.show_canvas && !self.saves_power()
    }

    /// The accent of the playing cover, when the user wants that.
    pub fn cover_accent(&self) -> Option<RgbColor> {
        self.song_color().filter(|_| self.settings.appearance.from_cover)
    }

    /// The color of the playing cover, as far as it is known.
    pub fn song_color(&self) -> Option<RgbColor> {
        let song = self.player.playing.as_ref()?;
        match &song.item {
            umbrify_model::PlaylistItemContent::Track(track) => {
                let known = self.store.now_playing.view(&track.uri).ready().and_then(|n| n.palette);
                known.map(|p| p.background).or(track.color)
            }
            umbrify_model::PlaylistItemContent::Episode(_) => None,
        }
    }

    /// The panels share the window by the room that the theme leaves between them.
    pub(crate) fn use_theme(&mut self) {
        // The editor shows what it has, without anything over it.
        let edits = self.look.draft.is_some() && self.look.preview.is_none() && self.look.held.is_none();
        let mode = if edits { Mode::Theme } else { self.settings.appearance.mode };
        let style = &self.theme().0.style;
        let mut worn = mode.dress(style);
        if let Some(design) = self.settings.appearance.player.design.filter(|_| !edits) {
            worn.player = design;
        }
        self.look.worn = (worn != *style).then(|| Box::new(worn));
        self.panels.set_gap(self.style().gap.round() as i32);
    }

    /// In how many seconds the other half of the day begins, when that changes the theme.
    pub(crate) fn theme_turns(&self) -> Option<f64> {
        self.settings.appearance.daily.as_ref().map(|_| day_at(self.wall_clock()).1 as f64)
    }

    /// Turns the theme of this half of the day on. Not while somebody edits one. Returns whether anything changed.
    pub(crate) fn turn_theme(&mut self) -> bool {
        let by_day = day_at(self.wall_clock()).0;
        let look = &mut self.settings.appearance;
        let Some(daily) = look.daily.as_mut().filter(|d| d.by_day != Some(by_day)) else { return false };
        if self.look.draft.is_some() {
            return false;
        }
        daily.by_day = Some(by_day);
        let to = if by_day { &daily.day } else { &daily.night }.clone();
        if look.find(&to.0).is_none() || to == (look.theme.clone(), look.scheme.clone()) {
            return false;
        }
        (look.theme, look.scheme) = to;
        self.use_theme();
        true
    }

    /// Returns whether the settings have to be written.
    pub(crate) fn change_theme(&mut self, intent: Intent) -> bool {
        let look = &mut self.settings.appearance;
        let before = look.clone();
        match intent {
            Intent::Choose { theme, scheme } => {
                if look.find(&theme).is_some() {
                    (look.theme, look.scheme) = (theme, scheme);
                    (self.look.preview, self.look.held, self.look.draft) = (None, None, None);
                }
            }
            Intent::Preview(what) => self.look.preview = what,
            Intent::Hold(what) => (self.look.preview, self.look.held) = (None, what),
            Intent::FromCover(on) => look.from_cover = on,
            Intent::Mode(mode) => look.mode = mode,
            Intent::Player(player) => look.player = player,
            Intent::Daily(false) => look.daily = None,
            Intent::Daily(true) => {
                let now = (look.theme.clone(), look.scheme.clone());
                let dark = look.find(&now.0).is_none_or(|t| is_dark(t.scheme(&now.1).colors.panel.0));
                let (day, night) = if dark {
                    (("paper".into(), String::new()), now)
                } else {
                    (now, ("umbrify".into(), String::new()))
                };
                look.daily = Some(Daily { day, night, by_day: None });
                self.look = Live::default();
                self.turn_theme();
                self.use_theme();
                return true;
            }
            Intent::Edit => {
                let mut theme = look.find(&look.theme).unwrap_or(original()).clone();
                if !theme.is_own() {
                    if look.own.len() >= MOST {
                        self.look = Live { notice: Some(Notice::Full), ..Live::default() };
                        self.use_theme();
                        return false;
                    }
                    // The editor changes one scheme. A copy with twenty others would be hard to understand.
                    let scheme = theme.scheme(&look.scheme).clone();
                    theme.id = look.free_id();
                    if !theme.credit.is_empty() {
                        theme.credit = format!("Made from {}. {}", theme.name, theme.credit);
                    }
                    theme.name = format!("My {}", theme.name);
                    look.scheme = scheme.name.clone();
                    theme.schemes = vec![scheme];
                }
                // What is seen is what is edited.
                theme.style = look.mode.dress(&theme.style);
                self.look = Live { draft: Some(Box::new(theme)), ..Live::default() };
                self.use_theme();
                return false;
            }
            Intent::Draft(theme) => {
                if self.look.draft.is_some() && !theme.schemes.is_empty() {
                    self.look.draft = Some(Box::new(theme.tidy()));
                }
            }
            Intent::Save => {
                let Some(theme) = self.look.draft.take() else { return false };
                look.theme = theme.id.clone();
                if look.mode != Mode::Efficient {
                    look.mode = Mode::Theme;
                }
                match look.own.iter().position(|t| t.id == theme.id) {
                    Some(at) => look.own[at] = *theme,
                    None => look.own.push(*theme),
                }
            }
            Intent::Discard => self.look.draft = None,
            Intent::Delete(id) => {
                look.own.retain(|t| t.id != id);
                if look.theme == id {
                    (look.theme, look.scheme) = (ORIGINAL.into(), String::new());
                }
                (self.look.draft, self.look.preview, self.look.held) = (None, None, None);
            }
            Intent::Import { .. } if look.own.len() >= MOST => {
                self.look = Live { notice: Some(Notice::Full), ..Live::default() };
            }
            Intent::Import { file, text } => {
                let found = import(&file, &text).map(|mut found| {
                    found.theme.id = look.free_id();
                    found
                });
                if let Ok(found) = &found {
                    look.own.push(found.theme.clone());
                    (look.theme, look.scheme) = (found.theme.id.clone(), String::new());
                }
                let notice = found.map_or_else(Notice::Failed, |found| Notice::Imported(Box::new(found)));
                self.look = Live { notice: Some(notice), ..Live::default() };
            }
            Intent::Exported(result) => self.look.notice = Some(result.map_or_else(Notice::Failed, Notice::Exported)),
            Intent::Picture(path) => {
                if let Some(draft) = &mut self.look.draft {
                    draft.style.picture = path;
                    draft.style.backdrop = Backdrop::Picture;
                    if draft.style.clear < 0.05 {
                        draft.style.clear = 0.3;
                    }
                }
            }
        }
        if let Some(daily) = &mut look.daily {
            let now = (look.theme.clone(), look.scheme.clone());
            match daily.by_day {
                Some(true) => daily.day = now,
                Some(false) => daily.night = now,
                None => {}
            }
        }
        let saved = self.settings.appearance != before;
        self.use_theme();
        saved
    }
}

#[cfg(test)]
mod tests;

//! The window of the installer, and of the removal. It is made like the program: a bar, panels with a gap between them,
//! the same buttons and switches, in the theme and the language of whoever had umbrify before. With room enough the two
//! panels stand side by side, otherwise one above the other.

use crate::motion::{self, transition, Curve};
use crate::shell::{caption, WindowRequest};
use crate::theme::update::{SWAY, SWAY_SPEED};
use crate::theme::{self, enter, radius, Region, Text, ACCENT, DARK, GREEN};
use crate::update_window::grave;
use crate::widgets::{self, Fill, Grave, Size};
use crate::words::{put, t};
use crate::{Interface, Mark, View};
use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use umbrify_state::settings::Settings;
use umbrify_state::App;

pub const SIZE: (f32, f32) = (840., 520.);
pub const LEAST: (f32, f32) = (360., 460.);
const BAR: f32 = 40.;
const GAP: f32 = 8.;
/// From this width on the panels stand side by side.
const WIDE: f32 = 640.;
/// Lines that are longer than this are hard to read.
const COLUMN: f32 = 440.;
/// Between two parts of a page, and between what belongs together.
const SECTION: f32 = 24.;
const NEAR: f32 = 8.;

/// What the window is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// `over` is the version that is installed already. It may be the same one, or a newer one.
    Install {
        over: Option<String>,
        newer: bool,
    },
    /// `part` from 0 to 1.
    Working {
        removing: bool,
        part: f32,
    },
    Ready,
    Failed {
        why: String,
    },
    Remove,
    /// `left` is a folder that could not be deleted.
    Gone {
        kept: bool,
        left: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    pub desktop: bool,
    /// With the program its settings, the sign-in and everything else goes.
    pub forget: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Install,
    Open,
    Remove,
    Close,
    Window(WindowRequest),
}

pub struct SetupWindow {
    shell: Interface,
    pub page: Page,
    pub choices: Choices,
    version: String,
    /// Since when the page is there.
    since: Option<(std::mem::Discriminant<Page>, f64)>,
}

/// A part of a page, from top to bottom.
enum Block<'a> {
    Title(String),
    Text(String),
    /// Small print.
    Note(String),
    Space(f32),
    Switch {
        id: &'static str,
        label: &'static str,
        note: Option<&'static str>,
        on: &'a mut bool,
    },
    Progress(f32),
}

impl SetupWindow {
    /// `settings` are those that are there already, for the theme.
    pub fn new(settings: Settings, page: Page, version: String, choices: Choices) -> Self {
        let mut app = App::new(SIZE.0 as i32, &settings.panels);
        app.restore_settings(settings);
        Self { shell: Interface::new(app), page, choices, version, since: None }
    }

    /// What the system says about the window.
    pub fn about(&mut self, maximized: bool, high_contrast: bool) {
        let window = &mut self.shell.local.shell.window;
        (window.maximized, window.high_contrast) = (maximized, high_contrast);
    }

    /// For tests: the places of everything that has a name.
    pub fn keep_marks(&mut self) {
        self.shell.marks = Some(Vec::new());
    }

    pub fn marks(&self) -> &[Mark] {
        self.shell.marks.as_deref().unwrap_or_default()
    }

    pub fn frame(&mut self, ctx: &mut Context) -> Vec<Wish> {
        theme::write_in(ctx, crate::words::language());
        let working = matches!(self.page, Page::Working { .. });
        let Interface { app, local, pictures, marks, .. } = &mut self.shell;
        ctx.theme.reduce_motion = app.is_calm();
        pictures.begin(ctx);
        local.look.begin(ctx, app, local.extensions.palette(), local.shell.window.high_contrast, pictures);
        local.shell.window.captions_disabled = working;
        let kind = std::mem::discriminant(&self.page);
        let fresh = self.since.is_none_or(|(known, _)| known != kind);
        // The first page is there with the window.
        let since = if self.since.is_none() { f64::NEG_INFINITY } else { ctx.time };
        let since = self.since.filter(|_| !fresh).map_or(since, |(_, since)| since);
        self.since = Some((kind, since));
        let mut view = View {
            app,
            local,
            pictures,
            window: Vec::new(),
            actions: Vec::new(),
            marks: marks.take().map(|mut m| {
                m.clear();
                m
            }),
            scroll: Default::default(),
            arriving: 1.,
            narrow: ctx.screen.width() < WIDE,
        };
        let v = &mut view;
        let mut wish = None;
        {
            let _window = enter(Region::Window);
            ctx.clear_color = *theme::FRAME;
            let (screen, id) = (ctx.screen, Id::new("setup-window"));
            v.local.look.backdrop.window(&mut ctx.background(), screen, *theme::FRAME);
            let layer = ctx.layer(id, Order::Content);
            let ui = &mut Ui::new(ctx, layer, id, screen);
            let w = screen.width();
            caption(ui, v, w, BAR);
            ui.ctx.caption_area(rect(0., 0., w - 135., BAR));
            let inner = Rect { min: vec2(GAP, BAR), max: vec2(w - GAP, screen.height() - GAP) };
            let (left, right) = if v.narrow {
                let high = (inner.height() * 0.26).clamp(104., 168.);
                inner.split_at_y(inner.min.y + high)
            } else {
                inner.split_at_x(inner.min.x + (inner.width() * 0.4).clamp(232., 520.))
            };
            brand(ui, v, left, &self.page, &self.version);
            let _page = enter(Region::Page);
            v.ground(ui, right, *radius::PANEL, 1.);
            v.mark(ui, "setup-page", right);
            let alpha = ((ui.ctx.time - since) as f32 * 1000. / motion::SETUP_PAGE_MS).clamp(0., 1.);
            let alpha = if ui.ctx.theme.reduce_motion { 1. } else { Curve::EASE_OUT.at(alpha) };
            if alpha < 1. {
                ui.ctx.request_repaint();
            }
            ui.opacity *= alpha;
            let (blocks, buttons) = contents(&self.page, &mut self.choices);
            wish = column(ui, v, right, blocks, &buttons, fresh).or(wish);
            if !working && ui.ctx.input.take_key(Key::Escape) {
                wish = Some(Wish::Close);
            }
            crate::touch::settle(ui.ctx);
        }
        let View { window, marks, .. } = view;
        self.shell.marks = marks;
        self.shell.pictures.end(ctx);
        self.shell.local.look.backdrop.finish();
        let mut wishes: Vec<Wish> = wish.into_iter().collect();
        for request in window {
            match request {
                WindowRequest::MaximizeRect(area) => ctx.maximize_rect(area),
                other => wishes.push(Wish::Window(other)),
            }
        }
        wishes
    }
}

trait Split: Sized {
    fn split_at_x(self, x: f32) -> (Self, Self);
    fn split_at_y(self, y: f32) -> (Self, Self);
}

/// Two panels with the gap between them.
impl Split for Rect {
    fn split_at_x(self, x: f32) -> (Self, Self) {
        let x = x.round();
        (Rect { max: vec2(x, self.max.y), ..self }, Rect { min: vec2(x + GAP, self.min.y), ..self })
    }

    fn split_at_y(self, y: f32) -> (Self, Self) {
        let y = y.round();
        (Rect { max: vec2(self.max.x, y), ..self }, Rect { min: vec2(self.min.x, y + GAP), ..self })
    }
}

type Buttons = Vec<(&'static str, &'static str, Fill, Wish)>;

fn contents<'a>(page: &Page, choices: &'a mut Choices) -> (Vec<Block<'a>>, Buttons) {
    use Block::*;
    let own = |text: &'static str| t(text).to_owned();
    let close = |label| ("setup-close", t(label), Fill::Outline, Wish::Close);
    match page {
        Page::Install { over, newer } => {
            let (title, go) = if *newer { ("Update umbrify", "Update") } else { ("Install umbrify", "Install") };
            let about = match over {
                Some(version) => put("Version {0} is installed. Your settings and your sign-in stay.", version),
                None => own("For your Windows user only, without administrator rights."),
            };
            let blocks = vec![
                Title(own(title)),
                Space(NEAR),
                Text(about),
                Space(NEAR),
                Text(put("Everything goes into {0}", r"%LOCALAPPDATA%\Programs\umbrify")),
                Space(SECTION),
                Switch { id: "setup-desktop", label: "Icon on the desktop", note: None, on: &mut choices.desktop },
                Space(SECTION),
                Note(own("umbrify is a hobby project. It is not made by or connected to Spotify.")),
            ];
            (blocks, vec![("setup-install", t(go), Fill::Green, Wish::Install), close("Cancel")])
        }
        Page::Working { removing, part } => {
            let title = if *removing { "Removing umbrify" } else { "Installing umbrify" };
            (vec![Title(own(title)), Space(SECTION), Progress(*part)], Vec::new())
        }
        Page::Ready => {
            let blocks = vec![
                Title(own("umbrify is installed")),
                Space(NEAR),
                Text(own("You find it in the start menu. It keeps itself up to date.")),
            ];
            (blocks, vec![("setup-open", t("Open umbrify"), Fill::Green, Wish::Open), close("Close")])
        }
        Page::Failed { why } => {
            let blocks = vec![Title(own("umbrify could not be installed")), Space(NEAR), Text(why.clone())];
            (blocks, vec![("setup-install", t("Try again"), Fill::Green, Wish::Install), close("Close")])
        }
        Page::Remove => {
            let blocks = vec![
                Title(own("Remove umbrify")),
                Space(NEAR),
                Text(own("This deletes the program and the songs and pictures it has loaded.")),
                Space(SECTION),
                Switch {
                    id: "setup-forget",
                    label: "Delete my data too",
                    note: Some(
                        "Your settings, your sign-in, your extensions and your listening numbers. If you leave this off, \
                         umbrify finds them again when you install it.",
                    ),
                    on: &mut choices.forget,
                },
            ];
            (blocks, vec![("setup-remove", t("Remove"), Fill::Negative, Wish::Remove), close("Cancel")])
        }
        Page::Gone { kept, left } => {
            let mut blocks = vec![Title(own("umbrify is removed"))];
            let about = match left {
                Some(left) => Some(put("Not everything could be deleted. The rest is in {0}", left)),
                None => kept.then(|| own("Your settings and your sign-in are kept for the next time.")),
            };
            if let Some(about) = about {
                blocks.extend([Space(NEAR), Text(about)]);
            }
            (blocks, vec![close("Close")])
        }
    }
}

/// The violet panel with Umbra. He rises out of his lines while umbrify is installed, and sinks into them when it goes.
fn brand(ui: &mut Ui, v: &mut View, area: Rect, page: &Page, version: &str) {
    let _media = enter(Region::Media);
    let id = ui.make_id("brand");
    let (target, working) = match page {
        Page::Working { removing: false, part } => (*part, true),
        Page::Working { removing: true, part } => (1. - part, true),
        Page::Gone { .. } => (0., false),
        _ => (1., false),
    };
    let part = transition(ui.ctx, id, target, motion::SETUP_RISE_MS, Curve::EASE_OUT);
    let moves = !ui.ctx.theme.reduce_motion && (working || part > 0. && part < 1.);
    let sway = if moves { (ui.ctx.time as f32 * SWAY_SPEED).sin() * SWAY * (1. - part) } else { 0. };
    if moves {
        ui.ctx.request_repaint();
    }
    let accent = *GREEN;
    // White has to be read on it, whatever the color of the theme is.
    let light = (5..19).map(|n| accent.lerp(Color::BLACK, n as f32 * 0.05)).find(|c| theme::reads(DARK.text, *c));
    let light = light.unwrap_or(Color::BLACK);
    let corner = *radius::PANEL;
    ui.painter().gradient(area, corner, light, light.lerp(Color::BLACK, 0.5), vec2(0.5, 0.5));
    ui.painter().clip_rounded(area, corner, 0., |p| {
        let unit = area.width().max(area.height()) * 0.3;
        let from = vec2(area.min.x - unit * 0.2, area.max.y + unit * 0.3);
        for (n, alpha) in [(1., 0.2), (2., 0.14), (3., 0.09), (4., 0.05)] {
            let color = accent.alpha(alpha);
            p.arc(from, n * unit, unit * 0.55, 0., std::f32::consts::TAU, color, color);
        }
    });
    v.mark(ui, "setup-brand", area);

    let side = if v.narrow { area.height() * 0.56 } else { (area.width() * 0.4).min(area.height() * 0.32) };
    let side = side.clamp(56., 176.).round();
    let name = v.fit(ui, "umbrify", if v.narrow { Text::TitleLarge } else { Text::TitleMedium }, area.width() - 32.);
    let about = v.fit(ui, &put("Version {0}", version), Text::Small, area.width() - 32.);
    let words = vec2(name.size.x.max(about.size.x), name.size.y + 4. + about.size.y);
    let (icon, at, middle) = if v.narrow {
        let icon = Rect::from_center_size(vec2(area.min.x + SECTION + side / 2., area.center().y), Vec2::splat(side));
        (icon, vec2(icon.max.x + 16., (area.center().y - words.y / 2.).round()), false)
    } else {
        let top = (area.center().y - (side + SECTION + words.y) / 2.).round();
        let icon = Rect::from_min_size(vec2((area.center().x - side / 2.).round(), top), Vec2::splat(side));
        (icon, vec2(area.center().x, icon.max.y + SECTION), true)
    };
    let mut p = ui.painter();
    p.fill(icon, side / 2., accent);
    grave(&mut p, icon, part, sway, Grave::Winks, DARK.press);
    let mut y = at.y;
    for (text, ink) in [(&name, DARK.text), (&about, DARK.text.alpha(0.86))] {
        let x = if middle { (at.x - text.size.x / 2.).round() } else { at.x };
        p.text(vec2(x, y), text, ink);
        y += text.size.y + 4.;
    }
    v.mark(ui, "setup-icon", icon);
}

/// The blocks and below them the buttons, in the middle of the panel. When there is too little room for that, the buttons
/// stay at the lower edge and the rest is scrolled.
fn column(
    ui: &mut Ui,
    v: &mut View,
    panel: Rect,
    mut blocks: Vec<Block>,
    buttons: &Buttons,
    fresh: bool,
) -> Option<Wish> {
    let pad = if v.narrow { 20. } else { 32. };
    let width = (panel.width() - 2. * pad).min(COLUMN);
    let left = (panel.center().x - width / 2.).round();
    let sizes: Vec<f32> =
        buttons.iter().map(|(_, label, fill, _)| widgets::button_size(ui, v, label, *fill, Size::Medium).x).collect();
    let high = Size::Medium.height();
    let beside = sizes.iter().sum::<f32>() + NEAR * buttons.len().saturating_sub(1) as f32 <= width;
    let rows = if buttons.is_empty() {
        0
    } else if beside {
        1
    } else {
        buttons.len()
    };
    let foot = if rows == 0 { 0. } else { SECTION + rows as f32 * (high + NEAR) - NEAR };
    let body: f32 = blocks.iter_mut().map(|b| block(ui, v, b, Vec2::ZERO, width, false)).sum();
    let room = panel.height() - 2. * pad;
    let fits = body + foot <= room;
    let top = if fits { (panel.center().y - (body + foot) / 2.).round() } else { panel.min.y + pad };
    let whole = |ui: &mut Ui, v: &mut View, blocks: &mut Vec<Block>, mut at: Vec2| {
        for b in blocks {
            at.y += block(ui, v, b, at, width, true);
        }
    };
    let mut y = top + body + foot - (foot - SECTION).max(0.);
    if fits {
        whole(ui, v, &mut blocks, vec2(left, top));
    } else {
        y = panel.max.y - pad - (foot - SECTION).max(0.);
        let view = Rect { min: vec2(panel.min.x, top), max: vec2(panel.max.x, y - 12.) };
        ui.in_rect("setup-body", view, |ui| {
            ui.spacing = 0.;
            ScrollArea::new().id("setup-body").fade(0., 16.).show(ui, |ui| {
                let at = vec2(left, ui.next_pos().y);
                whole(ui, v, &mut blocks, at);
                ui.space(body + 12.);
            });
        });
    }
    let (mut wish, mut x) = (None, left);
    for (n, ((id, label, fill, what), size)) in buttons.iter().zip(sizes).enumerate() {
        let area = rect(x, y, if beside { size } else { width }, high);
        let r = widgets::button_in(ui, v, *id, area, label, *fill, Size::Medium);
        v.mark(ui, *id, area);
        // Enter does what most people came for. Nothing is deleted by it.
        let first = if *fill == Fill::Negative { false } else { n == 0 || buttons[0].2 == Fill::Negative };
        if fresh && first {
            ui.ctx.set_focus(Some(r.id));
        }
        // Also before the first Tab, unlike elsewhere: nothing else is asked here.
        if r.clicked || first && ui.ctx.has_focus(r.id) && ui.ctx.input.key(Key::Enter) {
            wish = Some(what.clone());
        }
        if beside {
            x += size + NEAR;
        } else {
            y += high + NEAR;
        }
    }
    wish
}

/// Draws a block at `at`, or only measures it. Returns its height.
fn block(ui: &mut Ui, v: &mut View, b: &mut Block, at: Vec2, width: f32, draw: bool) -> f32 {
    let (text, style, ink) = match b {
        Block::Space(high) => return *high,
        Block::Title(text) => (text, Text::TitleMedium, DARK.text),
        Block::Text(text) => (text, Text::Small, DARK.subdued),
        Block::Note(text) => (text, Text::Marginal, DARK.subdued),
        Block::Progress(part) => {
            let area = rect(at.x, at.y, width, 6.);
            if draw {
                let id = ui.make_id("setup-progress");
                let part = transition(ui.ctx, id, *part, motion::SETUP_RISE_MS, Curve::EASE_OUT).clamp(0., 1.);
                ui.painter().fill(area, 3., DARK.icon_subdued.alpha(0.3));
                let done = Rect { max: vec2(area.min.x + (width * part).max(6.), area.max.y), ..area };
                ui.painter().fill(done, 3., ACCENT.base);
                if let Some(node) = ui.access(id, Role::ProgressIndicator, area) {
                    node.numeric(f64::from(part) * 100., 0., 100., None);
                }
                v.mark(ui, "setup-progress", area);
            }
            return area.height();
        }
        Block::Switch { id, label, note, on } => {
            // Room for the switch at the right edge.
            let room = width - 42. - 16.;
            let label = v.wrapped(ui, t(label), Text::Body, room, 3);
            let note = note.map(|note| v.wrapped(ui, t(note), Text::Small, room, 12));
            let words = label.size.y + note.as_ref().map_or(0., |n| 4. + n.size.y);
            let high = words.max(32.);
            if draw {
                let y = at.y + ((high - words) / 2.).round();
                ui.painter().text(vec2(at.x, y), &label, DARK.text);
                if let Some(note) = &note {
                    ui.painter().text(vec2(at.x, y + label.size.y + 4.), note, DARK.subdued);
                }
                let middle = (y + label.size.y / 2.).round();
                if widgets::switch(ui, v, *id, vec2(at.x + width, middle), **on) {
                    **on = !**on;
                }
                v.mark(ui, *id, rect(at.x + width - 42., middle - 12., 42., 24.));
            }
            return high;
        }
    };
    let text = v.wrapped(ui, text, style, width, 12);
    if draw {
        ui.painter().text(at, &text, ink);
        v.mark(ui, "setup-text", Rect::from_min_size(at, text.size));
    }
    text.size.y
}

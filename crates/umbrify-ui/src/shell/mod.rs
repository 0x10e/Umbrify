//! The frame of the window: navigation bar, the three panels, the player bar and what floats above them.
//! Behavior: `docs/spec/global-shell.md`.

pub(crate) mod boundary;
mod library;
mod menu;
mod nav;
pub(crate) mod player;
mod release;
pub(crate) use player::remote;
pub(crate) mod quality;
mod search;
pub(crate) mod slider;
pub(crate) use search::quick_search;

use crate::Icon;
pub use menu::DesktopCommand;
pub(crate) use nav::{caption, window_title};
pub use nav::{Update, WindowRequest, WindowState};
pub use release::{Progress, Release};

#[derive(Default)]
pub struct Shell {
    pub window: WindowState,
    /// The host can offer ad feedback without changing the playback stream.
    pub ad_feedback: Option<(umbrify_model::Uri, bool)>,
    offline_explained: bool,
    private_explained: bool,
    pub(crate) scroll_home: bool,
    search: search::Search,
    menu: Option<menu::Menu>,
    edit_key: Option<rust_glass::input::Key>,
    before_menu: Option<Id>,
    pub(crate) shortcuts: crate::shortcuts::State,
    quick: Option<search::Search>,
    pub(crate) typing: bool,
    /// This visit of a page leaves the focus on the control that started it.
    pub(crate) keep_focus: bool,
}

impl Shell {
    pub(crate) fn quick_open(&self) -> bool {
        self.quick.is_some()
    }
    pub(crate) fn blocked(&self) -> bool {
        self.quick_open() || self.menu.is_some()
    }
    pub(crate) fn in_search(&self) -> bool {
        self.search.open
    }
    pub(crate) fn open_quick(&mut self, ctx: &mut Context) {
        self.search.open = false;
        self.quick = Some(Default::default());
        ctx.set_focus(None);
        ctx.request_repaint()
    }
    pub(crate) fn focus_search(&mut self) {
        self.search.focus = true;
    }
    pub(crate) fn owns_input(&self) -> bool {
        self.search.open || self.menu.is_some()
    }
}

use crate::theme::{self, enter, radius, Region, DARK, ELEVATED, FRAME};
use crate::view::View;
use crate::{pages, panel};
use rust_glass::prelude::*;
use umbrify_state::theme::{Arrangement, Panels, PlayerBar, Sidebar};
use umbrify_state::App;

pub const NAV: f32 = 64.0;
pub const PLAYER: f32 = 72.0;
/// The most of the window that [`PlayerBar::Island`] takes.
const ISLAND: f32 = 1060.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Areas {
    pub nav: Rect,
    pub library: Rect,
    pub main: Rect,
    /// `None` while the right panel is closed.
    pub right: Option<Rect>,
    pub player: Rect,
    /// Around the player and the bar of other devices, when they have a panel of their own.
    pub player_panel: Option<Rect>,
    /// The three panels of the player, where the theme wants them and the window is wide enough.
    pub player_cards: Option<[Rect; 3]>,
    /// The library is on the right, and the right panel on the left.
    pub mirrored: bool,
    /// The player lies over the lower end of the panels instead of below them.
    pub floats: bool,
}

impl Shell {
    /// Forgets the account. What the host reported about the window stays true.
    pub(crate) fn sign_out(&mut self) {
        let window = WindowState {
            private_session: false,
            unread: false,
            notifications: Default::default(),
            open_menu: false,
            ..std::mem::take(&mut self.window)
        };
        *self = Self { window, ..Self::default() };
    }
}

impl Areas {
    /// Those of this frame. In full screen the player is always below the song.
    pub fn now(window: Vec2, v: &View) -> Self {
        let mut areas = Self::of(window, v.app, !v.local.cinema.fullscreen());
        // A video shows all of itself. It ends above the player.
        if let Some(floor) = areas.floor(v.app).filter(|_| v.local.cinema.is_shown()) {
            areas.library.max.y = floor;
            areas.main.max.y = floor;
        }
        areas
    }

    /// The line that the last row of a panel can be scrolled up to, while the player floats over the panels.
    fn floor(&self, app: &App) -> Option<f32> {
        self.player_panel.filter(|_| self.floats).map(|p| p.min.y - app.panels.gap() as f32)
    }

    fn of(window: Vec2, app: &App, decks: bool) -> Self {
        let gap = app.panels.gap() as f32;
        let style = app.style();
        let nav = rect(0.0, 0.0, window.x, NAV);
        let tall = player::height(style.player);
        let extra = match player::remote(app).is_some() || app.jam.session.is_some() {
            false => 0.,
            true if style.player == PlayerBar::Columns => player::CONNECT + player::APART,
            true => player::CONNECT,
        };
        let deck = decks && style.arrangement == Arrangement::Deck;
        // Glass floats over the panels, as far from their edges as they are from those of the window.
        let bar = !matches!(style.player, PlayerBar::Full | PlayerBar::Columns);
        let floats = decks && !deck && bar && style.panels == Panels::Liquid;
        let edge = if floats { 2. * gap } else { gap };
        let foot_y = if deck { nav.max.y } else { window.y - edge - tall - extra };
        let wide = window.x - 2.0 * edge;
        let short = if style.player == PlayerBar::Island { wide.min(ISLAND) } else { wide };
        let foot = rect(edge + ((wide - short) / 2.).round(), foot_y, short, tall + extra);
        let player_panel = (style.player != PlayerBar::Full).then_some(foot);
        let player = rect(foot.min.x, foot.min.y, foot.width(), tall);
        let top = if deck { foot.max.y + gap } else { nav.max.y };
        let height = (if deck || floats { window.y } else { player.min.y } - gap - top).max(0.0);
        let library = rect(gap, top, app.panels.left_width() as f32, height);
        let right = app.panels.right_panel.open().map(|_| {
            let width = app.panels.right_width() as f32;
            rect(window.x - gap - width, top, width, height)
        });
        // The closed panel reserves 32 px and a gap inside the outer gutter, as in Panels::main_width.
        let end = right.map_or(window.x - 2. * gap - 32.0, |r| r.min.x - gap);
        // Beside the library over the whole window nothing is left of the main view.
        let start = (library.max.x + gap).min(end);
        let main = rect(start, top, (end - start).max(0.0), height);
        let player_cards = (style.player == PlayerBar::Columns)
            .then(|| player::cards(app, player, library.width(), right.map(|r| r.width()), gap))
            .flatten();
        let mirrored = style.arrangement != Arrangement::Usual;
        let side = |r: Rect| if mirrored { rect(window.x - r.max.x, r.min.y, r.width(), r.height()) } else { r };
        let (library, main, right) = (side(library), side(main), right.map(side));
        Self { nav, library, main, right, player, player_panel, player_cards, mirrored, floats }
    }
}

pub fn draw(ctx: &mut Context, v: &mut View) {
    let areas = Areas::now(ctx.screen.size(), v);
    let screen = ctx.screen;
    let gap = v.app.panels.gap() as f32;
    light(ctx);
    ctx.floor = areas.floor(v.app);
    // Else the strip below the player would show cut letters.
    ctx.dissolve =
        ctx.floor.and(areas.player_panel).map(|bar| [bar.min.y + bar.height() * 0.3, bar.max.y - bar.height() * 0.1]);
    v.local.look.backdrop.window(&mut ctx.background(), screen, *FRAME);
    // In full screen the song is behind all that is left of the window, so that has to be drawn above it.
    let fills = v.local.cinema.fills();
    let order = if fills { Order::Window } else { Order::Content };

    if v.app.dialog.is_none() && v.local.shell.menu.is_none() && !v.local.shell.search.open && v.local.menu.is_none() {
        v.local.extensions.shortcuts(ctx);
    }
    let modifiers = ctx.input.modifiers;
    if let Some(key) = v.local.shell.edit_key.take() {
        let ctrl = key != rust_glass::input::Key::Delete;
        ctx.input.modifiers = rust_glass::input::Modifiers { ctrl, command: ctrl, ..Default::default() };
        ctx.input.push_key(key, ctx.input.modifiers);
    }
    // The gap at one side of a panel.
    let beside = |panel: Rect, after: bool| {
        rect(if after { panel.max.x } else { panel.min.x - gap }, panel.min.y, gap, panel.height())
    };
    let keys = menu::keys(ctx, v);
    if !v.local.cinema.fullscreen() {
        let _window = enter(Region::Window);
        region(ctx, "nav", areas.nav, |ui| {
            boundary::skip(ui, v);
            nav::draw(ui, v, areas.nav)
        });
    }
    let edit_expanded = v.app.panels.right_panel.open() == Some(umbrify_state::RightPanel::EditTransition)
        && v.local.edit_transition.expanded
        && !v.local.cinema.covers();
    if !v.local.cinema.covers() {
        {
            let _side = enter(Region::Side);
            let mut ground = areas.library;
            let style = v.app.style().sidebar;
            if style == Sidebar::Edge {
                // Its left corners are outside of the window.
                if areas.mirrored {
                    ground.max.x = screen.max.x + *radius::PANEL;
                } else {
                    ground.min.x = -*radius::PANEL;
                }
            }
            surface(
                ctx,
                v,
                Order::Content,
                "library",
                areas.library,
                (style != Sidebar::Open).then_some(ground),
                *radius::PANEL,
                |ui, v| {
                    v.mark(ui, "left-sidebar", areas.library);
                    library::draw(ui, v);
                },
            );
        }
        if !v.app.panels.library_fullscreen && !edit_expanded && areas.main.is_positive() {
            boundary::divider(ctx, v, handle(beside(areas.library, !areas.mirrored)), true, areas.mirrored);
            surface(ctx, v, Order::Content, "main", areas.main, Some(areas.main), *radius::PANEL, |ui, v| {
                v.mark(ui, "main-view", areas.main);
                if ui.ctx.has_focus(Id::new("main")) {
                    ui.focusable(Id::new("main"));
                    v.mark(ui, "main-focused", areas.main);
                }
                crate::flight::page(ui, v, areas.main, pages::draw);
            });
        }
    }
    if let Some(mut right) = areas.right {
        if v.local.cinema.fullscreen() {
            right.min.y = gap;
        }
        if edit_expanded && areas.main.is_positive() {
            let both = right.union(areas.main);
            right = rect(both.min.x, right.min.y, both.width(), right.height());
        }
        if !v.local.cinema.covers() || v.app.panels.right_panel.open() != Some(umbrify_state::RightPanel::NowPlaying) {
            if !edit_expanded {
                boundary::divider(ctx, v, handle(beside(right, areas.mirrored)), false, areas.mirrored);
            }
            // The queue and the devices fill their column to the corners, unlike the other panels.
            let corner = match v.app.panels.right_panel.open() {
                Some(umbrify_state::RightPanel::Queue | umbrify_state::RightPanel::Devices) if theme::is_original() => {
                    0.
                }
                _ => *radius::PANEL,
            };
            // Beside the song it is as dark as the player.
            let _right = fills.then(|| enter(Region::Media));
            surface(ctx, v, order, "right", right, Some(right), corner, |ui, v| {
                v.mark(ui, "right-sidebar", right);
                if ui.ctx.has_focus(Id::new("right")) {
                    ui.focusable(Id::new("right"));
                    v.mark(ui, "right-focused", right);
                }
                let id = Id::new("right panel");
                crate::touch::swap(ui, id, id, vec2(24., 0.), |ui| panel::draw(ui, v));
            });
        }
    } else if !v.local.cinema.covers() && (v.app.player.playing.is_some() || areas.player_cards.is_some()) {
        let m = areas.main;
        let (from, to) = if areas.mirrored { (0., m.min.x) } else { (m.max.x, screen.max.x) };
        let strip = rect(from, m.min.y, to - from, m.height());
        region(ctx, "npv-strip", strip, |ui| panel::peek(ui, v, strip, areas.mirrored));
    }
    if areas.right.is_none() {
        crate::touch::empty(ctx, Id::new("right panel"));
    }
    (ctx.floor, ctx.dissolve) = (None, None);
    {
        // On the colors of a cover text is white, in a light scheme too. The miniplayer does the same.
        let _player = enter(if fills { Region::Media } else { Region::Player });
        let order = if areas.floats { Order::Dock } else { order };
        let shown = 1. - v.local.cinema.rests;
        region_in(ctx, order, "player", areas.player, |ui| {
            ui.opacity *= shown;
            // In the layer of the player: one of its own could come to lie above it.
            let corner = player::corner(v);
            let one = areas.player_panel.as_ref().map(std::slice::from_ref);
            let grounds = areas.player_cards.as_ref().map(|c| &c[..]).or(one).unwrap_or_default();
            if fills {
                glass(ui, grounds, areas.player, corner, crate::fullscreen::has_room(v));
            } else if areas.floats {
                grounds.iter().for_each(|ground| floating_ground(ui, *ground, corner));
            } else {
                grounds.iter().for_each(|ground| panel_ground(ui, v, *ground, corner));
            }
            v.local.tips_over = Some(areas.player_panel.unwrap_or(areas.player).min.y);
            player::draw(ui, v, areas.player, areas.player_cards);
            if shown > 0. {
                v.mark(ui, "player-shown", areas.player);
            }
            v.local.tips_over = None;
        });
        if shown > 0. {
            player::connect(ctx, v, order, areas.player);
        }
    }
    menu::draw(ctx, v, keys);
    crate::panel::edit_transition::popup(ctx, v);
    let open = menu::updates_open(v);
    if open != v.app.updates.open {
        v.act(umbrify_state::Action::UpdatesOpen(open));
    }
    ctx.input.modifiers = modifiers;
}

/// Without an account there is nothing but the way to sign in.
pub fn signed_out(ctx: &mut Context, v: &mut View) {
    let screen = ctx.screen;
    ctx.background().fill(screen, 0.0, *FRAME);
    region(ctx, "login", screen, |ui| pages::sign_in::draw(ui, v, screen));
    let _window = enter(Region::Window);
    let bar = rect(0.0, 0.0, screen.width(), NAV);
    region(ctx, "nav", bar, |ui| nav::signed_out(ui, v, bar));
}

/// [`region`] at another height.
fn region_in<R>(ctx: &mut Context, order: Order, id: &'static str, area: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    region(ctx, id, area, |ui| {
        ui.ctx.layer(Id::new(("region", Id::new(id).0)), order);
        f(ui)
    })
}

/// Where the pointer takes the edge between two panels. Panels that nearly touch still leave some room for it.
fn handle(gap: Rect) -> Rect {
    gap.expand2(vec2((3. - gap.width() / 2.).max(0.), 0.))
}

/// The ground of a panel, with what the theme puts around it.
fn panel_ground(ui: &mut Ui, v: &View, area: Rect, corner: f32) {
    let clip = ui.clip;
    if theme::panels() == Panels::Floating {
        ui.clip = ui.ctx.screen;
        ui.painter().shadow(area.translate(vec2(0., 3.)), corner.max(8.), 18., *theme::SHADOW);
    }
    if theme::panels() == Panels::Liquid && v.local.look.backdrop.is_on() {
        ui.clip = ui.ctx.screen;
        let clear = v.local.look.backdrop.clear_now(theme::clear());
        let material = Material { tint: Some(DARK.base.alpha(1. - clear)), ..theme::LIQUID };
        // What the cover allows is known, so nothing has to be measured.
        let mut glass = Glass::new(area, Corner::Circular(corner), material);
        glass.darkness = 1.;
        ui.painter().glass(&glass);
        ui.clip = clip;
        return;
    }
    ui.clip = area;
    v.ground(ui, area, corner, 1.);
    ui.clip = clip;
}

/// The player over the panels. What moves below it bends at its edges, and the light in it follows the pointer.
fn floating_ground(ui: &mut Ui, area: Rect, corner: f32) {
    let id = ui.make_id("ground");
    let clip = std::mem::replace(&mut ui.clip, ui.ctx.screen);
    // What lies below gets neither clicks nor the wheel through it.
    ui.interact(id, area, Sense::Hover);
    let over = ui.pointer_in(area);
    let lit = crate::motion::fade(ui.ctx, id, over, crate::motion::GLASS_LIGHT_MS, crate::motion::Curve::EASE);
    let mut at = ui.ctx.get::<Vec2>(id.with("light"));
    if let Some(pointer) = ui.ctx.input.pointer.filter(|_| over) {
        at = pointer;
        ui.ctx.set(id.with("light"), at);
    }
    let mut glass = theme::floating(area, Corner::Circular(corner), ELEVATED.base, theme::LIQUID_BAR);
    glass.glow = (lit > 0.).then_some((at, 0.3 * lit));
    ui.painter().glass(&glass);
    ui.clip = clip;
}

/// Turns the light on the edges of the glass towards the pointer. In few steps, because each of them draws all of the
/// glass again.
fn light(ctx: &mut Context) {
    let turned = match ctx.input.pointer {
        Some(pointer) if theme::is_liquid() && ctx.input.focused => {
            ((pointer.x / ctx.screen.width().max(1.) - 0.5) * 8.).round() / 8.
        }
        _ => 0.,
    };
    ctx.set_tilt(vec2(turned, 0.));
}

/// What the player stands on over the song in full screen. It lets the colors through as far as text stays readable, and
/// a picture less.
fn glass(ui: &mut Ui, panels: &[Rect], bar: Rect, corner: f32, room: bool) {
    let color = DARK.base.alpha(if room { theme::ON_ROOM } else { theme::ON_PICTURE });
    let clip = std::mem::replace(&mut ui.clip, ui.ctx.screen);
    for panel in panels {
        ui.painter().fill(*panel, corner, color);
    }
    if panels.is_empty() {
        // Without a panel it gets darker towards the edge of the window.
        let screen = ui.ctx.screen;
        let above = rect(0., bar.min.y - 40., screen.width(), 40.);
        ui.painter().gradient(above, 0., color.alpha(0.), color, vec2(0., 1.));
        ui.painter().fill(rect(0., bar.min.y, screen.width(), screen.max.y - bar.min.y), 0., color);
    }
    ui.clip = clip;
}

/// One of the round cornered panels. What is drawn in it is cut off at its corners.
#[allow(clippy::too_many_arguments)]
fn surface(
    ctx: &mut Context,
    v: &mut View,
    order: Order,
    id: &'static str,
    area: Rect,
    ground: Option<Rect>,
    corner: f32,
    f: impl FnOnce(&mut Ui, &mut View),
) {
    if !area.is_positive() {
        return;
    }
    region_in(ctx, order, id, area, |ui| {
        if let Some(ground) = ground {
            panel_ground(ui, v, ground, corner);
        }
        let area = ground.unwrap_or(area);
        let corner = Corner::Circular(corner);
        let before = ui.mask;
        ui.mask = ui.painter().add_mask(area, corner, false, Default::default());
        f(ui, v);
        ui.mask = before;
        let line = match theme::panels() {
            Panels::Outlined => Some(DARK.line),
            // The colored top of a page would hide the rim of the glass.
            Panels::Liquid => Some(DARK.text.alpha(0.16)),
            _ => None,
        };
        if let Some(line) = line.filter(|_| ground.is_some()) {
            ui.painter().stroke(area, corner, 1., line);
        }
    });
}

fn grow(ui: &mut Ui, r: &Response) -> f32 {
    crate::touch::give(ui.ctx, r.id, crate::touch::size(r))
}

pub(crate) fn ink(r: &Response, on: bool, enabled: bool) -> Color {
    if !enabled {
        DARK.subdued.alpha(crate::theme::DISABLED)
    } else if on {
        *crate::theme::shell::ACTIVE
    } else if r.held {
        DARK.text.alpha(crate::theme::PRESSED)
    } else if r.hovered {
        DARK.text
    } else {
        DARK.subdued
    }
}

pub(crate) fn hit(ui: &mut Ui, v: &mut View, name: &'static str, area: Rect, enabled: bool, tip: &str) -> Response {
    use rust_glass::context::Cursor;
    let id = ui.make_id(name);
    if enabled {
        ui.focusable(id);
    }
    let mut r = ui.interact(id, area, if enabled { Sense::Click } else { Sense::Hover });
    if let Some(node) = ui.access(id, rust_glass::accessibility::Role::Button, area) {
        node.disabled = !enabled;
    }
    if r.hovered {
        ui.ctx.cursor = if enabled { Cursor::Pointer } else { Cursor::NotAllowed };
    }
    r.clicked &= enabled;
    v.mark(ui, name, area);
    if !tip.is_empty() {
        v.tip(ui, &r, tip);
    }
    if enabled {
        ui.focus_ring(id, area, 4.0);
    }
    r
}

fn panel_button(
    ui: &mut Ui,
    v: &mut View,
    area: Rect,
    name: &'static str,
    icon: Icon,
    tip: &str,
    panel: umbrify_state::RightPanel,
) {
    let right = &v.app.panels.right_panel;
    let enabled = !right.is_locked() && (panel != umbrify_state::RightPanel::FriendActivity || v.app.online);
    let on = right.open() == Some(panel);
    let r = hit(ui, v, name, area, enabled, tip);
    let size = 16.0 * grow(ui, &r);
    ui.painter().icon(area.center(), size, icon, ink(&r, on, enabled));
    if on {
        dot(ui, area);
    }
    if r.clicked {
        v.act(umbrify_state::Action::RightButton { panel, same_subject: true });
        if on && panel == umbrify_state::RightPanel::FriendActivity {
            ui.ctx.focus_with_keys(r.id);
        } else {
            ui.ctx.set_focus(Some(if on { r.id } else { Id::new("right") }));
        }
    }
}

fn dot(ui: &mut Ui, area: Rect) {
    ui.painter().fill(
        rect(area.center().x - 2.0, area.max.y - 4.0, 4.0, 4.0),
        Corner::Circular(2.0),
        *crate::theme::shell::ACTIVE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use umbrify_state::{RightPanel, SavedPanels};

    #[test]
    fn paired_pages_keep_forty_pixels_for_the_collapsed_panel() {
        for (width, height, left, expected) in [(800, 600, 320, 416), (1440, 900, 420, 956), (1920, 1080, 420, 1436)] {
            let saved = SavedPanels { left_default: Some(left), ..Default::default() };
            let app = App::new(width, &saved);
            let a = Areas::of(vec2(width as f32, height as f32), &app, true);
            assert_eq!(a.main.width(), expected as f32);
            assert_eq!(a.main.max.x, width as f32 - 48.);
        }
    }

    #[test]
    fn glass_floats_over_the_panels() {
        let mut app = App::new(1440, &SavedPanels::default());
        let window = vec2(1440., 900.);
        assert_eq!(Areas::of(window, &app, true).floor(&app), None);
        let glass = umbrify_state::theme::Intent::Mode(umbrify_state::theme::Mode::Glass);
        app.act(umbrify_state::Action::Set(umbrify_state::Setting::Theme(glass)), 0.);
        let (a, gap) = (Areas::of(window, &app, true), app.panels.gap() as f32);
        assert!(a.floats);
        assert_eq!(a.main.max.y, window.y - gap);
        assert_eq!(a.player.max.y, window.y - 2. * gap);
        assert_eq!((a.player.min.x, a.player.max.x), (2. * gap, window.x - 2. * gap));
        assert_eq!(a.floor(&app), Some(a.player.min.y - gap));
        // In full screen there is nothing that it could float over.
        assert!(!Areas::of(window, &app, false).floats);
    }

    #[test]
    fn the_panels_fill_the_window() {
        let saved = SavedPanels { left_default: Some(280), right_width: Some(280), ..Default::default() };
        let mut app = App::new(1440, &saved);
        let closed = Areas::of(vec2(1440.0, 900.0), &app, true);
        assert_eq!(closed.library, rect(8.0, 64.0, 280.0, 748.0));
        assert_eq!(closed.main, rect(296.0, 64.0, 1096.0, 748.0));
        assert_eq!(closed.main.width() as i32, app.panels.main_width());
        assert_eq!(closed.player, rect(8.0, 820.0, 1424.0, 72.0));
        app.panels.with_right(|r| r.button(RightPanel::Queue, true));
        let open = Areas::of(vec2(1440.0, 900.0), &app, true);
        assert_eq!(open.right, Some(rect(1152.0, 64.0, 280.0, 748.0)));
        assert_eq!((open.main.max.x, open.main.width() as i32), (1144.0, app.panels.main_width()));
    }
}

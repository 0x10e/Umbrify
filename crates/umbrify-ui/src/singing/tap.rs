//! The lines of a song without times, timed by tapping along. Behavior: `docs/spec/lyrics.md`, "Times of one's own".
use crate::pages::translation;
use crate::theme::{self, Text};
use crate::view::View;
use crate::widgets::{self, Fill, Size};
use crate::words::t;
use rust_glass::prelude::*;
use rust_glass::text::TextAlign;
use umbrify_model::{Lyrics, Track};
use umbrify_state::timing::{Intent, Timing, PROVIDER};
use umbrify_state::Action;

/// How many lines are seen after the one that comes next.
const AFTER: usize = 3;
const GAP: f32 = 16.;

fn act(v: &mut View, intent: Intent) {
    v.act(Action::Timing(intent));
}

/// Offers it in the corner that the translation leaves free.
pub(super) fn offer(ui: &mut Ui, v: &mut View, track: &Track, words: &Lyrics) {
    let free = v.app.player.allowed.seek && v.app.can_time(&track.uri);
    if !free {
        return;
    }
    let area = ui.available();
    let id = ui.make_id("time-lyrics");
    let visible = ui.ctx.input.pointer.is_some_and(|p| area.contains(p)) || ui.ctx.shows_focus(id);
    let (clicked, r, bar) = translation::switch(ui, v, id, t("Time the lines"), None, visible, !words.is_rtl);
    v.mark(&bar, "lyrics-time", r);
    if clicked {
        act(v, Intent::Begin);
    }
}

pub(super) fn draw(ui: &mut Ui, v: &mut View, timing: &Timing, words: &Lyrics, ink: Color) {
    let whole = ui.available();
    v.mark(ui, "lyrics-timing", whole);
    let buttons = Size::Medium.height();
    let area = rect(
        whole.min.x + 32.,
        whole.min.y + 72.,
        (whole.width() - 64.).max(1.),
        (whole.height() - ui.covered(whole) - 72. - 32.).max(1.),
    );
    let next = timing.starts.len();
    let count = format!("{} / {}", next, timing.lines.len());
    let hint = v.wrapped(ui, t("Tap or press Space when the bright line begins."), Text::Body, area.width(), 2);
    ui.painter().text(area.min, &hint, ink.fade(0.8));
    v.write(ui, vec2(area.min.x, area.min.y + hint.size.y + 4.), &count, Text::Small, ink.fade(0.6));

    let size = (area.width() * 0.05).min(area.height() * 0.07).clamp(18., 44.).round();
    let style = theme::verse(size, true).wrap(area.width()).align(TextAlign::Left);
    let mut y = area.min.y + hint.size.y + 56.;
    let end = area.max.y - buttons - 24.;
    for (i, line) in timing.lines.iter().enumerate().skip(next.saturating_sub(1)).take(AFTER + 2) {
        let layout = ui.layout_text(line, &style);
        if y + layout.size.y > end && i > next {
            break;
        }
        let strong = if i == next { 1. } else { 0.35 };
        ui.painter().text(vec2(area.min.x, y), &layout, ink.fade(strong));
        y += layout.size.y + size * 0.6;
    }

    let mut x = area.min.x;
    let y = area.max.y - buttons;
    let mut button = |ui: &mut Ui, v: &mut View, id: &'static str, label: &str, fill: Fill| {
        let hit = widgets::button(ui, v, id, vec2(x, y), label, fill, Size::Medium);
        v.mark(ui, id, hit.rect);
        x = hit.rect.max.x + GAP;
        hit.clicked
    };
    if button(ui, v, "timing-tap", t("Tap"), Fill::Green) {
        act(v, Intent::Tap);
    }
    if next > 0 && button(ui, v, "timing-undo", t("Undo"), Fill::Tinted) {
        act(v, Intent::Undo);
    }
    if words.provider.as_deref() == Some(PROVIDER) && button(ui, v, "timing-remove", t("Remove"), Fill::Tinted) {
        act(v, Intent::Remove);
    }
    if button(ui, v, "timing-cancel", t("Cancel"), Fill::Tinted) {
        act(v, Intent::Cancel);
    }
}

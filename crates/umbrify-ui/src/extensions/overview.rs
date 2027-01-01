//! What a whole playlist, an album or Liked Songs holds. The list is read once, when the dialog is opened.

use super::built_in::{hours, with_all, Work};
use super::manage::line;
use crate::job::{Job, Progress};
use crate::theme::{Text, DARK};
use crate::widgets::{self, Fill, Size};
use crate::words::{count, t, thousands};
use crate::View;
use rust_glass::prelude::*;
use std::sync::Arc;
use umbrify_model::UriKind;
use umbrify_state::builtin::{overview, Overview, Row};
use umbrify_state::{Action, Dialog, Failure, Message, Query, View as State};

const TOP: f32 = 92.;
const ROW: f32 = 32.;
const BUTTONS: f32 = 64.;

/// The lines with a number. What is not in the list has none.
fn lines(found: &Overview) -> Vec<(&'static str, String)> {
    let mut lines = vec![("Total time", hours(found.duration_ms))];
    let numbers = [
        ("Songs", found.songs),
        ("Episodes", found.episodes),
        ("Artists", found.artists),
        ("Albums", found.albums),
        ("Explicit songs", found.explicit),
        ("Cannot be played", found.gone),
    ];
    lines.extend(numbers.into_iter().filter(|(_, n)| *n > 0).map(|(label, n)| (label, thousands(n))));
    lines
}

pub(crate) fn size(found: Option<&Overview>) -> Vec2 {
    let Some(found) = found else { return vec2(460., 200.) };
    let most = if found.most.is_empty() { 0 } else { found.most.len() + 1 };
    vec2(460., TOP + (lines(found).len() + most) as f32 * ROW + BUTTONS)
}

pub(crate) fn draw(ui: &mut Ui, v: &mut View, area: Rect, name: &str, found: Option<&Overview>) {
    v.mark(ui, "list-overview", area);
    let x = area.min.x + 24.;
    let w = area.width() - 48.;
    v.write(ui, vec2(x, area.min.y + 24.), t("List overview"), Text::TitleSmall, DARK.text);
    line(ui, v, rect(x, area.min.y + 58., w - 40., 24.), name, Text::Body, DARK.subdued);
    let Some(found) = found else {
        let text = t("The whole list is read for this.");
        line(ui, v, rect(x, area.min.y + TOP, w, ROW), text, Text::Small, DARK.subdued);
        return;
    };
    let buttons = area.max.y - BUTTONS + 12.;
    let mut y = area.min.y + TOP;
    let mut row = |ui: &mut Ui, v: &mut View, label: &str, value: &str, shade| {
        // A low window has no room for all of them.
        if y + ROW <= buttons {
            line(ui, v, rect(x, y, w * 0.6, ROW), label, Text::Small, shade);
            line(ui, v, rect(x + w * 0.6, y, w * 0.4, ROW), value, Text::SmallBold, DARK.text);
        }
        y += ROW;
    };
    for (label, value) in lines(found) {
        row(ui, v, t(label), &value, DARK.subdued);
    }
    if !found.most.is_empty() {
        row(ui, v, t("Most songs by"), "", DARK.text);
    }
    for (artist, songs) in &found.most {
        row(ui, v, artist, &count("{0} song", "{0} songs", *songs), DARK.subdued);
    }
    let mut at = vec2(x, buttons);
    for (key, label, text) in
        [("copy-csv", t("Copy as table (CSV)"), &found.csv), ("copy-text", t("Copy as text"), &found.text)]
    {
        let r = widgets::button(ui, v, key, at, label, Fill::Outline, Size::Small);
        v.mark(ui, key, r.rect);
        if r.clicked {
            v.act(Action::CopyInfo(text.clone()));
        }
        at.x = r.rect.max.x + 12.;
    }
}

/// While the dialog is open and empty: loads the rest of the list, then counts on another thread.
pub(crate) fn read(ctx: &mut Context, v: &mut View) {
    let Some(Dialog::ListOverview { list, name, found: None }) = &v.app.dialog else {
        v.local.extensions.built_in.reading = None;
        return;
    };
    let (list, name) = (list.clone(), name.clone());
    let store = &v.app.store;
    let failed = || -> Work<Overview> {
        Err(Box::new(Action::RowNotice { message: Message::Failed(Failure::Other), undo: None }))
    };
    let work = if list.is_liked_songs() {
        let query = Query::LikedSongs(0);
        match store.liked.view(&()) {
            State::Ready(l) => {
                with_all(&l.rows, query, |rows| overview(rows.loaded().map(|(_, song)| Row::Song(song)), ""))
            }
            State::Waiting => Err(Box::new(Action::Want(query))),
            State::Failed(_) => failed(),
        }
    } else if list.kind() == UriKind::Album {
        let query = Query::Album(list.clone(), 0);
        let album = name.clone();
        match store.albums.view(&list) {
            State::Ready(l) => {
                with_all(&l.rows, query, move |rows| overview(rows.loaded().map(|(_, song)| Row::Song(song)), &album))
            }
            State::Waiting => Err(Box::new(Action::Want(query))),
            State::Failed(_) => failed(),
        }
    } else {
        let query = Query::Playlist(list.clone(), 0);
        match store.playlists.view(&list) {
            State::Ready(l) => {
                with_all(&l.rows, query, |rows| overview(rows.loaded().map(|(_, item)| Row::from(&item.content)), ""))
            }
            State::Waiting => Err(Box::new(Action::Want(query))),
            State::Failed(_) => failed(),
        }
    };
    let work = match work {
        Ok(work) => work,
        Err(ask) => {
            if matches!(*ask, Action::RowNotice { .. }) {
                v.act(Action::ShowDialog(None));
            }
            return v.act(*ask);
        }
    };
    let reading = &mut v.local.extensions.built_in.reading;
    if reading.as_ref().is_none_or(|(of, _)| *of != list) {
        *reading = Some((list.clone(), Job::start(move || Some(Arc::new(work())))));
    }
    let Some((_, job)) = reading else { return };
    match job.poll() {
        Progress::Done(found) => {
            v.act(Action::ShowDialog(Some(Dialog::ListOverview { list, name, found: Some(found) })));
        }
        _ => ctx.request_repaint(),
    }
}

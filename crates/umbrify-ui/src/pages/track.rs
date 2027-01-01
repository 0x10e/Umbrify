//! docs/spec/track.md
use crate::view::View;
use crate::widgets;
use rust_glass::prelude::*;
use umbrify_model::Uri;
use umbrify_state::Query;

/// A song has no page of its own. This asks for it, and the state goes on to its album when it is there.
pub fn draw(ui: &mut Ui, v: &mut View, uri: &Uri) {
    widgets::view(ui, v, Query::Track(uri.clone()), v.app.store.tracks.view(uri), |_, _, _| {});
}

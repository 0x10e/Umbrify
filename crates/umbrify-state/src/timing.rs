//! Lyrics without times get them from the user, who taps whenever a line begins. Behavior: `docs/spec/lyrics.md`,
//! "Times of one's own".

use crate::player::Command;
use crate::{App, Effect};
use std::sync::Arc;
use umbrify_model::{LyricsSyncType, Uri, UriKind};

/// Says in [`umbrify_model::Lyrics::provider`] that the user has timed the lines.
pub const PROVIDER: &str = "umbrify:own";
/// People hear a line before they tap.
const LATE_MS: u64 = 120;
/// So long before the line that is taken back the song goes on.
const BEFORE_MS: u64 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Begins with the song that plays, from its start.
    Begin,
    /// The next line begins now. The last one ends it and keeps the times.
    Tap,
    /// The last tap was wrong.
    Undo,
    Cancel,
    /// Forgets the times that were kept for the song that plays.
    Remove,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    pub song: Uri,
    pub lines: Vec<Arc<str>>,
    /// Of the lines that have begun.
    pub starts: Vec<u64>,
}

impl App {
    fn song_here(&self) -> Option<Uri> {
        let uri = self.player.playing.as_ref()?.item.uri();
        (uri.kind() == UriKind::Track).then(|| uri.clone())
    }

    /// The song that plays has words that wait for their times.
    pub fn can_time(&self, song: &Uri) -> bool {
        self.store.lyrics_of(song).ready().is_some_and(|l| {
            let free = l.sync_type == LyricsSyncType::Unsynced || l.provider.as_deref() == Some(PROVIDER);
            free && l.lines.iter().any(|l| !l.words.trim().is_empty())
        })
    }

    /// The lines that are being timed, if their song still plays.
    pub fn timing(&self) -> Option<&Timing> {
        self.timing.as_ref().filter(|t| self.player.playing.as_ref().is_some_and(|p| *p.item.uri() == t.song))
    }

    pub(crate) fn time_lines(&mut self, intent: Intent, now: f64, out: &mut Vec<Effect>) {
        let Some(song) = self.song_here() else {
            self.timing = None;
            return;
        };
        if intent == Intent::Begin {
            if !self.can_time(&song) {
                return;
            }
            let lyrics = self.store.lyrics_of(&song);
            let lines = lyrics.ready().into_iter().flat_map(|l| &l.lines).map(|l| l.words.clone());
            let lines = lines.filter(|w| !w.trim().is_empty()).collect();
            self.timing = Some(Timing { song, lines, starts: Vec::new() });
            self.apply(crate::Action::Seek(0), now, out);
            if !self.player.is_playing.get() {
                self.apply(crate::Action::Player(Command::Resume), now, out);
            }
            return;
        }
        if intent == Intent::Remove {
            self.timing = None;
            out.push(Effect::KeepTimes(song.clone(), Arc::default()));
            self.store.lyrics.outdate(&song);
            return;
        }
        let at = self.player.position_ms(now);
        let Some(timing) = self.timing.as_mut().filter(|t| t.song == song) else {
            self.timing = None;
            return;
        };
        match intent {
            Intent::Tap => {
                let first = timing.starts.last().map_or(0, |last| last + 1);
                timing.starts.push(at.saturating_sub(LATE_MS).max(first));
                if timing.starts.len() >= timing.lines.len() {
                    let lines = timing.starts.iter().copied().zip(timing.lines.iter().cloned()).collect();
                    self.timing = None;
                    out.push(Effect::KeepTimes(song.clone(), lines));
                    self.store.lyrics.outdate(&song);
                }
            }
            Intent::Undo => {
                if let Some(last) = timing.starts.pop() {
                    self.apply(crate::Action::Seek(last.saturating_sub(BEFORE_MS)), now, out);
                }
            }
            Intent::Cancel => self.timing = None,
            Intent::Begin | Intent::Remove => {}
        }
    }
}

//! Lyrics whose lines the user has timed: `lyrics/<song>.lrc` beside the settings, a common format, so that the files
//! are also good for other programs.

use crate::lrclib::read_lrc;
use crate::settings::write_file_atomic;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;
use umbrify_model::{Lyrics, LyricsSyncType, Uri, UriKind};

/// More than the longest song has.
const MOST_BYTES: u64 = 1 << 20;
/// Who provided such lyrics. The interface says it in words.
const PROVIDER: &str = umbrify_state::timing::PROVIDER;

/// `None` keeps nothing.
#[derive(Default)]
pub(crate) struct OwnTimes(pub Option<PathBuf>);

impl OwnTimes {
    /// The id is a part of a path, so nothing but letters and digits may be in it.
    fn file(&self, song: &Uri) -> Option<PathBuf> {
        let id = song.id();
        let good = song.kind() == UriKind::Track && !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric());
        self.0.as_ref().filter(|_| good).map(|dir| dir.join(format!("{id}.lrc")))
    }

    pub fn read(&self, song: &Uri) -> Option<Lyrics> {
        let file = self.file(song)?;
        if std::fs::metadata(&file).ok()?.len() > MOST_BYTES {
            return None;
        }
        let lines = read_lrc(&std::fs::read_to_string(file).ok()?);
        (!lines.is_empty()).then(|| Lyrics {
            sync_type: LyricsSyncType::LineSynced,
            lines,
            provider: Some(PROVIDER.into()),
            ..Lyrics::default()
        })
    }

    /// Without lines the song has the lyrics of the service again.
    pub fn keep(&self, song: &Uri, lines: &[(u64, Arc<str>)]) {
        let Some(file) = self.file(song) else { return };
        let done = if lines.is_empty() {
            std::fs::remove_file(&file)
                .or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        } else {
            let mut text = String::new();
            for (ms, words) in lines {
                let _ = writeln!(text, "[{:02}:{:02}.{:03}]{words}", ms / 60_000, ms / 1000 % 60, ms % 1000);
            }
            let made = file.parent().map_or(Ok(()), std::fs::create_dir_all);
            made.and_then(|()| write_file_atomic(&file, text.as_bytes()).map_err(std::io::Error::other))
        };
        if let Err(error) = done {
            umbrify_log::trouble!("runtime", "The times of lyrics cannot be written: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_back_with_their_times_until_they_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTimes(Some(dir.path().join("lyrics")));
        let song = Uri::track("abc123");
        assert!(own.read(&song).is_none());
        own.keep(&song, &[(1_234, "one".into()), (61_005, "two".into())]);
        let lyrics = own.read(&song).unwrap();
        let lines: Vec<_> = lyrics.lines.iter().map(|l| (l.start_ms, &*l.words)).collect();
        assert_eq!(lines, [(1_234, "one"), (61_005, "two")]);
        assert_eq!((lyrics.sync_type, lyrics.provider.as_deref()), (LyricsSyncType::LineSynced, Some(PROVIDER)));
        own.keep(&song, &[]);
        own.keep(&song, &[]);
        assert!(own.read(&song).is_none());
    }

    #[test]
    fn a_name_never_leads_out_of_the_folder() {
        let own = OwnTimes(Some("lyrics".into()));
        for uri in [Uri::track("../settings"), Uri::track(""), Uri::album("abc")] {
            assert!(own.file(&uri).is_none(), "{uri:?}");
        }
        assert!(OwnTimes(None).file(&Uri::track("abc")).is_none());
    }
}

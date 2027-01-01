//! What a whole list holds, for [`super::BuiltIn::ListOverview`]: its numbers, and its songs as a text to keep.

use crate::store::Text;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use umbrify_model::{Episode, PlaylistItemContent, Track, Uri};

/// How many artists are named.
pub const MOST_HEARD: usize = 5;

/// A row of any list.
#[derive(Clone, Copy)]
pub enum Row<'a> {
    Song(&'a Track),
    Episode(&'a Episode),
}

impl<'a> From<&'a PlaylistItemContent> for Row<'a> {
    fn from(content: &'a PlaylistItemContent) -> Self {
        match content {
            PlaylistItemContent::Track(song) => Self::Song(song),
            PlaylistItemContent::Episode(episode) => Self::Episode(episode),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overview {
    pub songs: u64,
    pub episodes: u64,
    pub artists: u64,
    pub albums: u64,
    pub duration_ms: u64,
    pub explicit: u64,
    /// Those that are in the list and cannot be played.
    pub gone: u64,
    /// The artists with the most songs, and how many those are.
    pub most: Vec<(Text, u64)>,
    /// With a line of headings, for a table.
    pub csv: String,
    /// "Title - Artists", a line for each.
    pub text: String,
}

/// A cell of a table. Names come from strangers, and a program for tables would carry out what begins like a formula.
fn cell(text: &str) -> String {
    let formula = text.trim_start().starts_with(['=', '+', '-', '@']) || text.starts_with(['\t', '\r', '\n']);
    let guard = if formula { "'" } else { "" };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

fn time(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The songs of an album do not always name it, so `album` stands in for that.
pub fn overview<'a>(rows: impl IntoIterator<Item = Row<'a>>, album: &str) -> Overview {
    let mut found = Overview { csv: "Title,Artists,Album,Duration,Address\r\n".into(), ..Overview::default() };
    let mut artists: HashMap<&str, (usize, &Text, u64)> = HashMap::new();
    let mut albums: HashSet<&Uri> = HashSet::new();
    for row in rows {
        let (uri, name, by, on, ms, explicit, playable) = match row {
            Row::Song(song) => {
                found.songs += 1;
                for artist in song.artists.iter() {
                    let next = artists.len();
                    // Songs on this PC have only the name.
                    artists.entry(&artist.name).or_insert((next, &artist.name, 0)).2 += 1;
                }
                albums.extend(song.album.as_ref().map(|album| &album.uri).filter(|uri| !uri.id().is_empty()));
                let album = song.album.as_ref().map_or(album, |album| &*album.name);
                (&song.uri, &song.name, song.artist_names(), album, song.duration_ms, song.explicit, song.playable)
            }
            Row::Episode(one) => {
                found.episodes += 1;
                (&one.uri, &one.name, one.show_name.to_string(), "", one.duration_ms, one.explicit, one.playable)
            }
        };
        found.duration_ms += ms;
        found.explicit += u64::from(explicit);
        found.gone += u64::from(!playable);
        let cells = [cell(name), cell(&by), cell(on), cell(&time(ms)), cell(uri.as_str())];
        let _ = write!(found.csv, "{}\r\n", cells.join(","));
        let line = if by.is_empty() { name.to_string() } else { format!("{name} - {by}") };
        let _ = writeln!(found.text, "{}", line.replace(['\r', '\n'], " "));
    }
    found.artists = artists.len() as u64;
    found.albums = albums.len() as u64;
    let mut most: Vec<_> = artists.into_values().collect();
    // Among equals the one that comes first in the list.
    most.sort_by_key(|(at, _, songs)| (std::cmp::Reverse(*songs), *at));
    found.most = most.into_iter().take(MOST_HEARD).map(|(_, name, songs)| (name.clone(), songs)).collect();
    found
}

#[cfg(test)]
mod tests {
    use super::super::tests::song;
    use super::*;
    use umbrify_model::{AlbumRef, ArtistRef};

    fn by(id: &str, name: &str, artists: &[&str]) -> Track {
        let artist = |name: &&str| ArtistRef { uri: Uri::artist(name), name: (*name).into() };
        Track { artists: artists.iter().map(artist).collect(), ..song(id, name) }
    }

    #[test]
    fn a_list_is_counted_and_its_artists_are_ranked() {
        let album = Some(AlbumRef { uri: Uri::album("x"), name: "Album".into() });
        let songs = [
            Track { explicit: true, album: album.clone(), ..by("1", "One", &["Ada"]) },
            Track { album, ..by("2", "Two", &["Bo", "Cy"]) },
            Track { playable: false, ..by("3", "Three", &["Bo"]) },
        ];
        let found = overview(songs.iter().map(Row::Song), "");
        assert_eq!((found.songs, found.episodes, found.artists, found.albums), (3, 0, 3, 1));
        assert_eq!((found.duration_ms, found.explicit, found.gone), (600_000, 1, 1));
        let most: Vec<_> = found.most.iter().map(|(name, songs)| (&**name, *songs)).collect();
        assert_eq!(most, [("Bo", 2), ("Ada", 1), ("Cy", 1)]);
        assert_eq!(found.text, "One - Ada\nTwo - Bo, Cy\nThree - Bo\n");
    }

    #[test]
    fn a_table_has_whole_cells_and_no_formulas() {
        let songs = [by("1", "Say \"Hi\", you", &["Ada"]), by("2", "=HYPERLINK(\"x\")", &["@SUM", "-1"])];
        let csv = overview(songs.iter().map(Row::Song), "Night").csv;
        let lines: Vec<_> = csv.split("\r\n").collect();
        assert_eq!(lines[0], "Title,Artists,Album,Duration,Address");
        assert_eq!(lines[1], "\"Say \"\"Hi\"\", you\",\"Ada\",\"Night\",\"3:20\",\"spotify:track:1\"");
        assert!(lines[2].starts_with("\"'=HYPERLINK(\"\"x\"\")\",\"'@SUM, -1\","), "{}", lines[2]);
        for bad in [" =1+1", "\t=1", "+1", "-1", "@a"] {
            assert!(cell(bad).starts_with("\"'"), "{bad:?}");
        }
        assert_eq!(cell("1-1"), "\"1-1\"");
    }

    #[test]
    fn an_empty_list_has_only_headings() {
        let found = overview([], "");
        assert_eq!((found.songs, found.most.len(), found.text.len()), (0, 0, 0));
        assert_eq!(found.csv.lines().count(), 1);
    }
}

//! The last source of lyrics, <https://genius.com>. It has many small releases that nobody else has, and never any
//! times. It is asked only for a song for which nobody else had words, with the same switch as the second source. See
//! `docs/spec/lyrics.md`, "Our lyrics".

use crate::lrclib::{plain_title, same_names, simple, usual_letters};
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, UNIX_EPOCH};
use umbrify_model::{LyricLine, Lyrics, LyricsSyncType, Track};

const ADDRESS: &str = "https://genius.com";
/// A page has about 400 KB. A much larger one is not about a song.
const LARGEST: usize = 4 << 20;
/// Seconds without a request after it refused one.
const PAUSE: u64 = 120;
/// No song has as many lines.
const MOST_LINES: usize = 2000;

#[derive(Default)]
pub(crate) struct Genius {
    rest: AtomicU64,
    #[cfg(test)]
    address: std::sync::OnceLock<String>,
}

#[derive(Deserialize)]
struct Found {
    response: Sections,
}

#[derive(Deserialize)]
struct Sections {
    #[serde(default)]
    sections: Vec<Section>,
}

#[derive(Deserialize)]
struct Section {
    #[serde(default)]
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    result: Song,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Song {
    title: String,
    artist_names: String,
    path: String,
    instrumental: bool,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

impl Genius {
    /// The words of this song without times. Whatever goes wrong here changes nothing.
    pub async fn words(&self, track: &Track) -> Option<Lyrics> {
        if self.rest.load(Relaxed) > now() {
            return None;
        }
        let artist = track.artists.first().map_or("", |a| &a.name);
        let words = usual_letters(&format!("{} {artist}", plain_title(&track.name)));
        let answer = self.get("/api/search/song", &[("q", &words)]).await?;
        let found: Found = serde_json::from_slice(&answer).ok()?;
        let songs = found.response.sections.into_iter().flat_map(|s| s.hits).map(|h| h.result).collect();
        let page = self.get(&choose(songs, track)?.path, &[]).await?;
        let lines = lines_of(&String::from_utf8_lossy(&page));
        (!lines.is_empty()).then(|| Lyrics {
            sync_type: LyricsSyncType::Unsynced,
            lines,
            provider: Some("Genius".into()),
            provider_display_name: Some("Genius".into()),
            ..Lyrics::default()
        })
    }

    fn address(&self) -> &str {
        #[cfg(test)]
        if let Some(address) = self.address.get() {
            return address;
        }
        ADDRESS
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Option<Vec<u8>> {
        let client = umbrify_api::proxy::client()
            .user_agent(concat!("umbrify/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .ok()?;
        let mut answer = client.get(format!("{}{path}", self.address())).query(query).send().await.ok()?;
        if matches!(answer.status().as_u16(), 403 | 429 | 503) {
            self.rest.store(now() + PAUSE, Relaxed);
        }
        if answer.status() != 200 {
            return None;
        }
        let mut bytes = Vec::new();
        while let Some(part) = answer.chunk().await.ok()? {
            bytes.extend_from_slice(&part);
            if bytes.len() > LARGEST {
                return None;
            }
        }
        Some(bytes)
    }
}

/// The same song by one of the same people. One whose whole title is the same goes before a demo or a remix.
fn choose(songs: Vec<Song>, track: &Track) -> Option<Song> {
    let mut songs: Vec<Song> = songs
        .into_iter()
        .filter(|s| {
            // Only a page on the same server.
            !s.instrumental
                && s.path.starts_with('/')
                && !s.path.starts_with("//")
                && same_names(&s.title, &s.artist_names, track)
        })
        .collect();
    songs.sort_by_key(|s| simple(&s.title) != simple(&track.name));
    songs.into_iter().next()
}

/// The part of `tag` that says what kind of element it is: `div` of `/div class="a"`.
fn kind(tag: &str) -> &str {
    let tag = tag.trim_start_matches('/');
    &tag[..tag.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(tag.len())]
}

/// What stands in the parts of the page that hold lyrics. The page is somebody else's, so it is only read as text:
/// whatever is no letter between two tags is left out.
fn lines_of(page: &str) -> Vec<LyricLine> {
    const PART: &str = "data-lyrics-container=\"true\"";
    const ASIDE: &str = "data-exclude-from-selection=\"true\"";
    let (mut text, mut rest) = (String::new(), page);
    while let Some(at) = rest.find(PART) {
        rest = &rest[at + PART.len()..];
        let Some(open) = rest.find('>') else { break };
        rest = &rest[open + 1..];
        // How many boxes are open, and inside which of them nothing counts.
        let (mut depth, mut aside) = (1usize, None::<usize>);
        while depth > 0 {
            let Some(next) = rest.find('<') else { break };
            if aside.is_none() {
                text.push_str(&plain(&rest[..next]));
            }
            let Some(end) = rest[next..].find('>') else { break };
            let tag = &rest[next + 1..next + end];
            rest = &rest[next + end + 1..];
            match (kind(tag), tag.starts_with('/')) {
                ("div", false) => {
                    depth += 1;
                    if aside.is_none() && tag.contains(ASIDE) {
                        aside = Some(depth);
                    }
                }
                ("div", true) => {
                    if aside == Some(depth) {
                        aside = None;
                    }
                    depth -= 1;
                }
                ("br", _) if aside.is_none() => text.push('\n'),
                _ => {}
            }
        }
        text.push('\n');
    }
    let mut lines: Vec<LyricLine> = Vec::new();
    for line in text.lines().map(str::trim) {
        // "[Chorus]" is a heading. It leaves the empty line that parts of a song have between them.
        let words = if line.starts_with('[') && line.ends_with(']') { "" } else { line };
        if words.is_empty() && lines.last().is_none_or(|l| l.words.is_empty()) {
            continue;
        }
        lines.push(LyricLine { words: words.into(), ..Default::default() });
        if lines.len() == MOST_LINES {
            break;
        }
    }
    while lines.last().is_some_and(|l| l.words.is_empty()) {
        lines.pop();
    }
    lines
}

/// Text of a page with its signs written out. Line breaks in it mean nothing.
fn plain(text: &str) -> String {
    umbrify_api::entities(&text.replace(['\n', '\r', '\t'], " ")).replace(['\n', '\u{a0}'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<html><div class="a" data-lyrics-container="true" class="b"><div data-exclude-from-selection="true"><div>12 Contributors</div><h2>Paper Boats Lyrics</h2></div>[Verse 1]<br/>It&#x27;s <a href="/1"><span>a
paper</span></a> boat &amp; rain<br/><br/>[Chorus: Mira]<br>La <i>la</i> &unknown; la</div><div>Embed</div>
<div data-lyrics-container="true">Last line<br/></div><script>no</script></html>"#;

    fn track(name: &str, artist: &str) -> Track {
        let artist = umbrify_model::ArtistRef { name: artist.into(), ..Default::default() };
        Track { name: name.into(), artists: vec![artist].into(), duration_ms: 60_000, ..Default::default() }
    }

    fn song(title: &str, artist: &str) -> Song {
        Song { title: title.into(), artist_names: artist.into(), path: format!("/{title}"), instrumental: false }
    }

    #[test]
    fn a_page_gives_its_lines_without_headings_and_notes() {
        let lines: Vec<_> = lines_of(PAGE).into_iter().map(|l| l.words.to_string()).collect();
        assert_eq!(lines, ["It's a paper boat & rain", "", "La la &unknown; la", "Last line"]);
    }

    #[test]
    fn a_page_that_is_broken_or_about_something_else_gives_nothing() {
        for page in ["", "<div>no</div>", "data-lyrics-container=\"true\"", "data-lyrics-container=\"true\"><div"] {
            assert!(lines_of(page).is_empty(), "{page}");
        }
        assert!(lines_of("<div data-lyrics-container=\"true\">[Instrumental]</div>").is_empty());
    }

    #[test]
    fn only_the_same_song_is_taken_and_the_usual_recording_first() {
        let songs =
            || vec![song("Paper Boats (Demo)", "Mira"), song("Other", "Mira"), song("Paper Boats", "Mira & Ada")];
        assert_eq!(choose(songs(), &track("Paper Boats", "Mira")).unwrap().title, "Paper Boats");
        assert!(choose(songs(), &track("Paper Boats", "Somebody")).is_none());
        // Letters that only look special, and a name that is a part of the other.
        assert!(choose(vec![song("PAPER", "Mira")], &track("𝘗𝘈𝘗𝘌𝘙", "Mira Vault")).is_some());
        let elsewhere = Song { path: "//example.com/a".into(), ..song("Paper Boats", "Mira") };
        assert!(choose(vec![elsewhere], &track("Paper Boats", "Mira")).is_none());
        let silent = Song { instrumental: true, ..song("Paper Boats", "Mira") };
        assert!(choose(vec![silent], &track("Paper Boats", "Mira")).is_none());
    }

    #[test]
    fn it_is_asked_with_the_names_only_and_left_alone_after_a_refusal() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let source = Genius::default();
        source.address.set(format!("http://{}", server.local_addr().unwrap())).unwrap();
        let found = r#"{"response":{"sections":[{"hits":[{"result":{"title":"Paper Boats","artist_names":"Mira","path":"/Mira-paper-boats-lyrics"}}]}]}}"#;
        let answers = [("200 OK", found), ("200 OK", PAGE), ("429 Too Many Requests", "")];
        let there = std::thread::spawn(move || {
            answers.map(|(status, body)| {
                let (mut to, _) = server.accept().unwrap();
                let mut asked = [0; 4096];
                let length = to.read(&mut asked).unwrap();
                write!(to, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
                    .unwrap();
                String::from_utf8_lossy(&asked[..length]).into_owned()
            })
        });
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let song = track("Paper Boats (feat. Ada)", "Mira");
        let lyrics = run.block_on(source.words(&song)).unwrap();
        assert_eq!((lyrics.sync_type, lyrics.lines.len()), (LyricsSyncType::Unsynced, 4));
        assert!(run.block_on(source.words(&song)).is_none());
        let asked = there.join().unwrap();
        assert!(asked[0].starts_with("GET /api/search/song?q=Paper+Boats+Mira "), "{asked:?}");
        assert!(asked[1].starts_with("GET /Mira-paper-boats-lyrics "), "{asked:?}");
        assert!(asked.iter().all(|a| !a.to_lowercase().contains("cookie")), "{asked:?}");
        assert!(run.block_on(source.words(&song)).is_none(), "nobody is there any more, and nobody asked");
    }

    /// Asks the real service. `UMBRIFY_SONGS` has a title, a bar and an artist in each line.
    #[test]
    #[ignore = "needs the network"]
    fn the_real_service_answers() {
        let songs = std::env::var("UMBRIFY_SONGS").unwrap_or("Geceler|Ezhel".into());
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let source = Genius::default();
        let mut found = 0;
        for song in songs.lines() {
            let (title, artist) = song.split_once('|').unwrap();
            let lyrics = run.block_on(source.words(&track(title, artist)));
            let lines = lyrics.as_ref().map_or(0, |l| l.lines.len());
            println!("{song}: {lines} lines, first: {:?}", lyrics.as_ref().map(|l| l.lines[0].words.chars().count()));
            found += usize::from(lines > 0);
        }
        assert!(found > 0);
    }
}

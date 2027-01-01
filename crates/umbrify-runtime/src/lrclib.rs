//! The second source of lyrics, <https://lrclib.net>. It is asked for songs that have none, unless the user switched that
//! off, and for the times of words only when the user switched that on, because it learns what is played. When its record is used: `docs/spec/lyrics.md`, "Our lyrics".

use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, UNIX_EPOCH};
use umbrify_model::{LyricLine, LyricSyllable, Lyrics, LyricsSyncType, Track};
use yaml_rust2::parser::{Event, Parser};

#[cfg(not(test))]
const ADDRESS: &str = "https://lrclib.net/api/get";
/// Larger answers are no lyrics.
const LARGEST: usize = 1 << 20;
/// A record of a longer or shorter recording has other times.
const SAME_LENGTH_MS: u64 = 2000;
/// One that is further apart than this may be another song.
const SAME_SONG_MS: u64 = 90_000;
/// How many records of a search are looked at.
const NEAREST: usize = 8;
/// Two sources mean the same line when they place it no further apart.
const SAME_LINE_MS: u64 = 1500;
/// How long it is left alone when it does not say how long.
const PAUSE: u64 = 20;
/// How often a song without lyrics is asked for when no answer comes, and how many seconds it waits for that at most.
const TRIES: u32 = 3;
const PATIENCE: u64 = 60;

/// It gave no answer, which says nothing about the song.
struct Silent;

#[derive(Default)]
pub(crate) struct Lrclib {
    /// The user wants the times of words.
    pub on: AtomicBool,
    /// The user wants lyrics for songs that have none.
    pub missing: AtomicBool,
    /// Seconds since 1970 until which it wants no more requests.
    rest: AtomicU64,
    #[cfg(test)]
    address: std::sync::OnceLock<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    track_name: String,
    artist_name: String,
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
    lyricsfile: Option<String>,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

impl Lrclib {
    /// Its lyrics when they say more about the times than `known` does. Whatever goes wrong here changes nothing.
    pub async fn better(&self, track: &Track, known: Option<&Lyrics>) -> Option<Lyrics> {
        let has_words = known.is_some_and(|l| l.sync_type == LyricsSyncType::SyllableSynced);
        let none = known.is_none_or(|l| l.lines.is_empty());
        let wanted = self.on.load(Relaxed) || none && self.missing.load(Relaxed);
        if !wanted || has_words {
            return None;
        }
        for attempt in 0..TRIES {
            let rest = self.rest.load(Relaxed).saturating_sub(now()).max(u64::from(attempt) * 2);
            // A song that has lyrics does not wait for better ones.
            if rest > if none { PATIENCE } else { 0 } {
                return None;
            }
            if rest > 0 {
                tokio::time::sleep(Duration::from_secs(rest)).await;
            }
            if let Ok(found) = self.find(track, known, none).await {
                return found;
            }
        }
        None
    }

    async fn find(&self, track: &Track, known: Option<&Lyrics>, none: bool) -> Result<Option<Lyrics>, Silent> {
        let title = plain_title(&track.name);
        let artist = track.artists.first().map_or("", |a| &a.name);
        let seconds = (track.duration_ms as f64 / 1000.).round().to_string();
        let album = track.album.as_ref().map_or("", |a| &a.name);
        let exact: Option<Record> = self
            .ask(
                self.address(),
                &[("track_name", &track.name), ("artist_name", artist), ("album_name", album), ("duration", &seconds)],
            )
            .await?;
        let mut found = exact.and_then(|record| choose(record, track.duration_ms, known));
        if !none || found.as_ref().is_some_and(|l| l.sync_type != LyricsSyncType::Unsynced) {
            return Ok(found);
        }
        // The album, the length or the way the names are written may be another one there. The nearest recording of the
        // same song is taken, and one with times before one without.
        let search = self.address().replace("/get", "/search");
        let words = format!("{title} {artist}");
        for query in [&[("track_name", title), ("artist_name", artist)][..], &[("q", &words)]] {
            let mut records: Vec<Record> = match self.ask(&search, query).await {
                Ok(records) => records.unwrap_or_default(),
                // What is there already is better than to begin again.
                Err(_) if found.is_some() => return Ok(found),
                Err(silent) => return Err(silent),
            };
            records.retain(|r| same_song(r, track));
            records.sort_by_key(|r| {
                let apart = ((r.duration * 1000.) as u64).abs_diff(track.duration_ms);
                (r.synced_lyrics.is_none() || apart > SAME_LENGTH_MS, apart)
            });
            let near = records.into_iter().take(NEAREST).find_map(|record| choose(record, track.duration_ms, known));
            if near.as_ref().is_some_and(|l| l.sync_type != LyricsSyncType::Unsynced) {
                return Ok(near);
            }
            found = found.or(near);
        }
        Ok(found)
    }

    fn address(&self) -> &str {
        #[cfg(test)]
        return self.address.get().expect("a test must not ask the real service");
        #[cfg(not(test))]
        ADDRESS
    }

    /// `None` when it does not know the song.
    async fn ask<T: serde::de::DeserializeOwned>(
        &self,
        address: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<T>, Silent> {
        let client = umbrify_api::proxy::client()
            .user_agent(concat!("umbrify/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| Silent)?;
        let mut answer = client.get(address).query(query).send().await.map_err(|_| Silent)?;
        let status = answer.status();
        if matches!(status.as_u16(), 429 | 503) {
            let after = answer.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
            self.rest.store(now().saturating_add(after.unwrap_or(PAUSE)), Relaxed);
        }
        if status.as_u16() == 429 || status.is_server_error() {
            return Err(Silent);
        }
        if status != 200 {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        while let Some(part) = answer.chunk().await.map_err(|_| Silent)? {
            bytes.extend_from_slice(&part);
            if bytes.len() > LARGEST {
                return Ok(None);
            }
        }
        Ok(serde_json::from_slice(&bytes).ok())
    }
}

/// Letters that only look special, like those of mathematics, as the usual ones.
pub(crate) fn usual_letters(name: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfkc().normalize(name).into_owned()
}

/// Letters and digits only, in small letters without the marks that people leave out.
pub(crate) fn simple(name: &str) -> String {
    let plain = |c: char| match c {
        'ı' | 'î' | 'í' | 'ì' | 'ï' => 'i',
        'ş' | 'ś' | 'š' => 's',
        'ç' | 'ć' | 'č' => 'c',
        'ğ' => 'g',
        'ö' | 'ô' | 'ó' | 'ò' | 'õ' | 'ø' => 'o',
        'ü' | 'û' | 'ú' | 'ù' => 'u',
        'â' | 'á' | 'à' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'ñ' | 'ń' => 'n',
        'ž' | 'ź' | 'ż' => 'z',
        'ł' => 'l',
        'ý' => 'y',
        other => other,
    };
    usual_letters(name).chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).map(plain).collect()
}

/// A search also finds other songs with some of the words.
fn same_song(record: &Record, track: &Track) -> bool {
    same_names(&record.track_name, &record.artist_name, track)
}

pub(crate) fn same_names(title: &str, artist: &str, track: &Track) -> bool {
    let plain = |name: &str| simple(plain_title(name));
    let by = simple(artist);
    plain(title) == plain(&track.name)
        && track
            .artists
            .iter()
            .map(|a| simple(&a.name))
            .any(|a| !a.is_empty() && !by.is_empty() && (by.contains(&a) || a.contains(&by)))
}

/// The title without what it says about the recording.
pub(crate) fn plain_title(title: &str) -> &str {
    let end = [" - ", " (", " ["].iter().filter_map(|sign| title.find(sign)).min().unwrap_or(title.len());
    title[..end].trim()
}

/// Lines without times, for a song that has nothing better.
fn read_plain(text: &str) -> Vec<LyricLine> {
    let lines = text.trim().lines().map(|words| LyricLine { words: words.trim().into(), ..Default::default() });
    lines.collect()
}

fn choose(record: Record, duration_ms: u64, known: Option<&Lyrics>) -> Option<Lyrics> {
    let apart = ((record.duration * 1000.) as u64).abs_diff(duration_ms);
    let none = known.is_none_or(|k| k.lines.is_empty());
    if apart > SAME_LENGTH_MS {
        // The words are the same in a slightly longer recording, only their times are not.
        let plain = record.plain_lyrics.filter(|_| none && apart <= SAME_SONG_MS)?;
        return Some(made(read_plain(&plain), LyricsSyncType::Unsynced, known)).filter(|l| !l.lines.is_empty());
    }
    let lines = record.lyricsfile.as_deref().and_then(read_file).filter(|l| l.iter().any(|l| !l.syllables.is_empty()));
    let (lines, sync_type) = match lines {
        Some(lines) => (lines, LyricsSyncType::SyllableSynced),
        None => match (&record.synced_lyrics, &record.plain_lyrics) {
            (Some(synced), _) => (read_lrc(synced), LyricsSyncType::LineSynced),
            (None, Some(plain)) if none => (read_plain(plain), LyricsSyncType::Unsynced),
            _ => return None,
        },
    };
    let rank = |t: LyricsSyncType| t as u8;
    if lines.is_empty() || known.is_some_and(|k| !k.lines.is_empty() && rank(k.sync_type) >= rank(sync_type)) {
        return None;
    }
    if let Some(known) = known.filter(|k| k.sync_type != LyricsSyncType::Unsynced) {
        let starts: Vec<u64> = known.lines.iter().filter(|l| sung(&l.words)).map(|l| l.start_ms).collect();
        let near = |at: &&u64| {
            let i = lines.partition_point(|l| l.start_ms < **at);
            lines[i.saturating_sub(1)..(i + 1).min(lines.len())]
                .iter()
                .any(|l| l.start_ms.abs_diff(**at) <= SAME_LINE_MS)
        };
        if starts.iter().filter(near).count() * 2 < starts.len() {
            return None;
        }
    }
    Some(made(lines, sync_type, known))
}

fn made(lines: Vec<LyricLine>, sync_type: LyricsSyncType, known: Option<&Lyrics>) -> Lyrics {
    let right_to_left =
        |c: char| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}');
    let rtl = lines.iter().filter(|l| l.words.chars().any(right_to_left)).count() * 2 > lines.len();
    Lyrics {
        sync_type,
        lines,
        provider: Some("LRCLIB".into()),
        provider_display_name: Some("LRCLIB".into()),
        language: known.and_then(|k| k.language.clone()),
        is_rtl: rtl,
        colors: known.and_then(|k| k.colors),
        ..Lyrics::default()
    }
}

fn sung(words: &str) -> bool {
    words.chars().any(char::is_alphanumeric)
}

/// `[01:02.34] words`. A line can have several times.
pub(crate) fn read_lrc(text: &str) -> Vec<LyricLine> {
    fn time(stamp: &str) -> Option<u64> {
        let (minutes, seconds) = stamp.split_once(':')?;
        let seconds: f64 = seconds.parse().ok().filter(|s: &f64| (0. ..60.).contains(s))?;
        Some(u64::from(minutes.parse::<u16>().ok()?) * 60_000 + (seconds * 1000.).round() as u64)
    }
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some((stamp, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(at) = time(stamp) else { break };
            times.push(at);
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|start_ms| LyricLine {
            start_ms,
            words: rest.into(),
            ..Default::default()
        }));
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}

#[derive(Default)]
struct Timed {
    text: String,
    start: Option<u64>,
    end: Option<u64>,
}

impl Timed {
    fn set(&mut self, key: &str, value: String) {
        match key {
            "text" => self.text = value,
            "start_ms" => self.start = value.parse().ok(),
            "end_ms" => self.end = value.parse().ok(),
            _ => {}
        }
    }
}

/// The lines of a `lyricsfile`. It is read event by event: people who can send records could also send one that
/// repeats itself or is nested without end.
fn read_file(text: &str) -> Option<Vec<LyricLine>> {
    /// A map with the key whose value comes next, or a list.
    enum Level {
        Map(Option<String>),
        List,
    }
    let mut parser = Parser::new_from_str(text);
    let mut levels: Vec<Level> = Vec::new();
    let mut lines = Vec::new();
    let (mut line, mut word, mut words) = (Timed::default(), Timed::default(), Vec::new());
    loop {
        // The names of the maps around this place: `lines`, or `lines` and `words`.
        let path = |levels: &[Level]| -> Vec<String> {
            levels.iter().filter_map(|l| if let Level::Map(Some(key)) = l { Some(key.clone()) } else { None }).collect()
        };
        match parser.next_token().ok()?.0 {
            Event::StreamEnd | Event::DocumentEnd => break,
            Event::Alias(_) => return None,
            Event::MappingStart(..) | Event::SequenceStart(..) if levels.len() > 8 => return None,
            Event::MappingStart(..) => levels.push(Level::Map(None)),
            Event::SequenceStart(..) => levels.push(Level::List),
            Event::MappingEnd | Event::SequenceEnd => {
                let map = matches!(levels.pop(), Some(Level::Map(_)));
                let path = path(&levels);
                match path.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                    ["lines"] if map => lines.extend(finish(std::mem::take(&mut line), std::mem::take(&mut words))),
                    ["lines", "words"] if map => words.push(std::mem::take(&mut word)),
                    _ => {}
                }
                if let Some(Level::Map(key)) = levels.last_mut() {
                    *key = None;
                }
            }
            Event::Scalar(value, ..) => {
                let around = path(&levels[..levels.len().saturating_sub(1)]);
                if let Some(Level::Map(key)) = levels.last_mut() {
                    match key.take() {
                        None => *key = Some(value),
                        Some(key) => match around.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                            ["lines"] => line.set(&key, value),
                            ["lines", "words"] => word.set(&key, value),
                            _ => {}
                        },
                    }
                }
            }
            _ => {}
        }
    }
    lines.sort_by_key(|l: &LyricLine| l.start_ms);
    Some(lines)
}

/// Without a time a line has no place in the song. Its words count only if all of them are found in it, in order.
fn finish(line: Timed, words: Vec<Timed>) -> Option<LyricLine> {
    let start_ms = line.start?;
    let mut from = 0;
    let syllables = words.iter().filter(|w| !w.text.trim().is_empty()).map(|w| {
        let word = w.text.trim();
        let start_byte = from + line.text.get(from..)?.find(word)?;
        from = start_byte + word.len();
        let start_ms = w.start?;
        Some(LyricSyllable { start_byte, start_ms, end_ms: w.end.filter(|end| *end > start_ms) })
    });
    let syllables: Vec<_> = syllables.collect::<Option<_>>().unwrap_or_default();
    let ordered = syllables.is_sorted_by_key(|s| s.start_ms);
    Some(LyricLine {
        start_ms,
        end_ms: line.end.filter(|end| *end > start_ms),
        words: line.text.as_str().into(),
        syllables: if ordered { syllables } else { Vec::new() },
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
version: "1"
metadata: { title: Paper Boats, words: [ { text: no } ] }
lines:
  - text: "Paper boats & rain"
    start_ms: 1000
    end_ms: 4000
    words:
      - { text: "Paper ", start_ms: 1000, end_ms: 1400 }
      - { text: "boats ", start_ms: 1400, end_ms: 2000 }
      - { text: "& rain", start_ms: 2100, end_ms: 3900 }
  - text: "it's a line without words"
    start_ms: 9000
  - text: "not where it says"
    start_ms: 12000
    words:
      - { text: "other", start_ms: 12000 }
  - text: "nobody knows when"
"#;

    fn known(sync_type: LyricsSyncType, starts: &[u64]) -> Lyrics {
        let lines = starts.iter().map(|&start_ms| LyricLine { start_ms, words: "la".into(), ..Default::default() });
        Lyrics { sync_type, lines: lines.collect(), language: Some("en".into()), ..Default::default() }
    }
    fn record(duration: f64, lrc: &str, file: &str) -> Record {
        Record { duration, synced_lyrics: Some(lrc.into()), lyricsfile: Some(file.into()), ..Default::default() }
    }

    #[test]
    fn words_are_placed_in_their_line() {
        let lines = read_file(FILE).unwrap();
        assert_eq!(lines.iter().map(|l| l.start_ms).collect::<Vec<_>>(), [1000, 9000, 12_000]);
        let cues: Vec<_> = lines[0].syllables.iter().map(|s| (s.start_byte, s.start_ms, s.end_ms)).collect();
        assert_eq!(cues, [(0, 1000, Some(1400)), (6, 1400, Some(2000)), (12, 2100, Some(3900))]);
        assert_eq!((&*lines[1].words, lines[1].syllables.len()), ("it's a line without words", 0));
        assert!(lines[2].syllables.is_empty(), "a word that is not in the line");
    }

    #[test]
    fn a_file_made_to_do_harm_is_refused() {
        assert!(read_file("a: &a [x, x]\nlines: [*a, *a]").is_none());
        assert!(read_file(&format!("lines: {}", "[".repeat(100_000))).is_none());
        assert!(read_file("lines: [ { text: \"x").is_none());
    }

    #[test]
    fn lrc_lines_have_one_time_or_several() {
        let lines = read_lrc("[ti:Paper Boats]\n[00:12.50]second\n[00:01.00][01:02.345] first \n[00:20.00]\nno time");
        let seen: Vec<_> = lines.iter().map(|l| (l.start_ms, &*l.words)).collect();
        assert_eq!(seen, [(1000, "first"), (12_500, "second"), (20_000, ""), (62_345, "first")]);
    }

    #[test]
    fn a_record_is_used_only_when_it_is_the_same_recording_and_says_more() {
        use LyricsSyncType::*;
        let lrc = "[00:01.00]one\n[00:09.00]two\n[00:12.00]three";
        let pick = |r: Record, k: Option<&Lyrics>| choose(r, 60_000, k).map(|l| l.sync_type);
        assert_eq!(pick(record(60., lrc, FILE), None), Some(SyllableSynced));
        assert_eq!(pick(record(61.9, lrc, ""), None), Some(LineSynced));
        assert_eq!(pick(record(63., lrc, FILE), None), None, "another recording");
        assert_eq!(pick(record(60., lrc, ""), Some(&known(LineSynced, &[1000, 9000]))), None, "it knows no more");
        assert_eq!(pick(record(60., lrc, ""), Some(&known(Unsynced, &[0, 0]))), Some(LineSynced));
        assert_eq!(pick(record(60., lrc, FILE), Some(&known(LineSynced, &[2400, 8000]))), Some(SyllableSynced));
        assert_eq!(
            pick(record(60., lrc, FILE), Some(&known(LineSynced, &[5000, 30_000, 12_000]))),
            None,
            "other times"
        );
        let found = choose(record(60., lrc, FILE), 60_000, Some(&known(LineSynced, &[1000]))).unwrap();
        assert_eq!(
            (found.provider.as_deref(), found.language.as_deref(), found.is_rtl),
            (Some("LRCLIB"), Some("en"), false)
        );
    }

    #[test]
    fn nothing_is_asked_until_it_is_switched_on() {
        let source = Lrclib::default();
        let track = Track::default();
        let run = tokio::runtime::Builder::new_current_thread().build().unwrap();
        // Without a runtime for network a request would panic.
        assert!(run.block_on(source.better(&track, None)).is_none());
        source.on.store(true, Relaxed);
        source.rest.store(now() + 100, Relaxed);
        assert!(run.block_on(source.better(&track, None)).is_none(), "it asked for a rest");
        source.rest.store(0, Relaxed);
        let words = known(LyricsSyncType::SyllableSynced, &[1]);
        assert!(run.block_on(source.better(&track, Some(&words))).is_none(), "there is nothing to gain");
    }

    #[test]
    fn words_without_times_are_taken_only_for_a_song_that_has_none() {
        use LyricsSyncType::*;
        let plain = |duration| Record { duration, plain_lyrics: Some("one\n\ntwo\n".into()), ..Default::default() };
        let found = choose(plain(68.), 60_000, None).unwrap();
        assert_eq!((found.sync_type, found.lines.len()), (Unsynced, 3));
        assert!(choose(plain(60.), 60_000, None).is_some());
        assert!(choose(plain(160.), 60_000, None).is_none(), "another song");
        assert!(choose(plain(60.), 60_000, Some(&known(Unsynced, &[0]))).is_none(), "there are some already");
        for (title, name) in [
            ("Paper Boats - Remastered 2011", "Paper Boats"),
            ("Paper Boats (feat. Mira)", "Paper Boats"),
            ("Paper Boats", "Paper Boats"),
        ] {
            assert_eq!(plain_title(title), name);
        }
    }

    /// The other end counts what arrives, with both switches off, and with the settings of a first start.
    #[test]
    fn nothing_is_sent_with_the_switches_off_and_a_song_without_lyrics_sends_only_its_name() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let source = Lrclib::default();
        source.address.set(format!("http://{}/get", server.local_addr().unwrap())).unwrap();
        let artist = umbrify_model::ArtistRef { name: "Mira".into(), ..Default::default() };
        let track = Track {
            uri: umbrify_model::Uri::track("secret"),
            name: "Paper Boats".into(),
            artists: vec![artist].into(),
            duration_ms: 60_000,
            ..Default::default()
        };
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let first = umbrify_state::Settings::default();
        assert!(!first.lyrics_words && first.lyrics_missing);
        assert!(run.block_on(source.better(&track, None)).is_none());
        server.set_nonblocking(true).unwrap();
        assert!(server.accept().is_err(), "somebody asked");

        server.set_nonblocking(false).unwrap();
        source.missing.store(first.lyrics_missing, Relaxed);
        let some = known(LyricsSyncType::LineSynced, &[1000]);
        assert!(run.block_on(source.better(&track, Some(&some))).is_none(), "it has lyrics");
        let answers = std::thread::spawn(move || {
            let (mut to, _) = server.accept().unwrap();
            let mut asked = [0; 4096];
            let length = to.read(&mut asked).unwrap();
            let body = r#"{"duration":60,"syncedLyrics":"[00:01.00]one"}"#;
            write!(to, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&asked[..length]).into_owned()
        });
        assert_eq!(run.block_on(source.better(&track, None)).unwrap().lines.len(), 1);
        let asked = answers.join().unwrap();
        assert!(
            asked.starts_with("GET /get?track_name=Paper+Boats&artist_name=Mira&album_name=&duration=60 "),
            "{asked}"
        );
        assert!(!asked.contains("secret") && !asked.to_lowercase().contains("cookie"), "{asked}");
    }

    /// A busy service, or one that writes the names in another way, is no reason to show nothing.
    #[test]
    fn a_song_without_lyrics_is_asked_for_again_and_in_other_words() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let source = Lrclib::default();
        source.missing.store(true, Relaxed);
        source.address.set(format!("http://{}/get", server.local_addr().unwrap())).unwrap();
        let artist = umbrify_model::ArtistRef { name: "Çınar Ağacı".into(), ..Default::default() };
        let track = Track {
            name: "Kâğıt Gemiler (feat. Mira)".into(),
            artists: vec![artist].into(),
            duration_ms: 60_000,
            ..Default::default()
        };
        let other = r#"{"trackName":"Another","artistName":"Cinar Agaci","duration":60,"syncedLyrics":"[00:01.00]no"}"#;
        let far = r#"{"trackName":"KAGIT GEMILER","artistName":"cinar agaci","duration":95,"plainLyrics":"words"}"#;
        let same = r#"{"trackName":"Kagit Gemiler","artistName":"Cinar Agaci, Mira","duration":61,"syncedLyrics":"[00:01.00]yes"}"#;
        let answers = [
            ("429 Too Many Requests\r\nretry-after: 1", String::new()),
            ("404 Not Found", String::new()),
            ("200 OK", format!("[{other},{far}]")),
            ("200 OK", format!("[{other},{same}]")),
        ];
        let there = std::thread::spawn(move || {
            answers.map(|(status, body)| {
                let (mut to, _) = server.accept().unwrap();
                let mut asked = [0; 4096];
                let length = to.read(&mut asked).unwrap();
                let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close", body.len());
                write!(to, "{head}\r\n\r\n{body}").unwrap();
                String::from_utf8_lossy(&asked[..length]).lines().next().unwrap_or_default().to_owned()
            })
        });
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let found = run.block_on(source.better(&track, None)).unwrap();
        assert_eq!((found.sync_type, &*found.lines[0].words), (LyricsSyncType::LineSynced, "yes"));
        let asked = there.join().unwrap();
        assert!(asked[0].starts_with("GET /get?") && asked[1].starts_with("GET /get?"), "{asked:?}");
        assert!(asked[2].starts_with("GET /search?track_name=") && asked[3].starts_with("GET /search?q="), "{asked:?}");
    }
}

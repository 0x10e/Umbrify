//! Lyrics without times are timed by tapping along. All lyrics here are invented.
use umbrify_lab::{fake, Lab, Setup, Step, Target};
use umbrify_model::{LyricLine, Lyrics, LyricsSyncType, Uri};
use umbrify_state::{Answer, Effect, Event, Query};

fn name(s: &str) -> Target {
    Target::Name(s.into())
}
fn song() -> Uri {
    fake::playing().playing.unwrap().item.uri().clone()
}
fn words(sync_type: LyricsSyncType) -> Lyrics {
    let lines = ["Paper boats go down the lane", "", "Every window keeps a lamp", "Nobody is home"];
    let lines = lines.into_iter().zip(1..).map(|(words, i)| LyricLine {
        start_ms: if sync_type == LyricsSyncType::Unsynced { 0 } else { i * 4000 },
        words: words.into(),
        ..Default::default()
    });
    Lyrics { sync_type, lines: lines.collect(), ..Default::default() }
}
fn play_at(l: &mut Lab, ms: u64) {
    let mut report = fake::playing();
    (report.position_ms, report.is_playing) = (ms, true);
    l.event(Event::Player(Box::new(report)));
}
fn lab(width: u32, height: u32, sync_type: LyricsSyncType) -> Lab {
    let mut l = Lab::new(&Setup { width, height, ..Default::default() }).unwrap();
    l.seed_lyrics(song(), Ok(Answer::Lyrics(words(sync_type))));
    play_at(&mut l, 30_000);
    l.cinema_lyrics();
    l.wait(1500);
    l.step(&Step::Hover(name("lyrics-page"))).unwrap();
    l.wait(600);
    l
}
fn kept(l: &Lab) -> Option<Vec<(u64, String)>> {
    l.effects().iter().rev().find_map(|e| match e {
        Effect::KeepTimes(uri, lines) if *uri == song() => {
            Some(lines.iter().map(|(ms, words)| (*ms, words.to_string())).collect())
        }
        _ => None,
    })
}

#[test]
fn each_tap_gives_the_next_line_its_time_and_the_last_one_keeps_them() {
    let mut l = lab(1440, 900, LyricsSyncType::Unsynced);
    l.step(&Step::Click(name("lyrics-time"))).unwrap();
    l.wait(200);
    assert!(l.find(&name("lyrics-timing")).is_ok());
    // The player is at the beginning, and the song runs on by itself.
    play_at(&mut l, 0);
    l.wait(5_000);
    l.step(&Step::Click(name("timing-tap"))).unwrap();
    // The space bar taps too, and does not pause the song.
    l.wait(1_000);
    l.step(&Step::Key("Space".into())).unwrap();
    assert!(l.app().player.is_playing.get());
    assert_eq!(l.app().timing().unwrap().starts.len(), 2);
    // That was too early. The song goes back to 3 s before it.
    l.step(&Step::Click(name("timing-undo"))).unwrap();
    assert_eq!(l.app().timing().unwrap().starts.len(), 1);
    play_at(&mut l, 3_000);
    l.wait(5_000);
    l.step(&Step::Key("Space".into())).unwrap();
    assert!(kept(&l).is_none(), "one line is left");
    l.wait(4_000);
    let before = l.requests().len();
    l.step(&Step::Key("Space".into())).unwrap();
    l.wait(100);
    let kept = kept(&l).unwrap();
    let expected =
        [(5_000, "Paper boats go down the lane"), (8_000, "Every window keeps a lamp"), (12_000, "Nobody is home")];
    assert_eq!(kept.len(), expected.len());
    for ((ms, words), (at, line)) in kept.iter().zip(expected) {
        assert!(words == line && ms.abs_diff(at) < 900, "{kept:?}");
    }
    assert!(l.app().timing().is_none());
    assert!(l.requests()[before..].contains(&Query::Lyrics(song())), "the kept ones are read");
}

#[test]
fn only_lines_without_times_are_offered_and_one_can_stop() {
    let l = lab(1440, 900, LyricsSyncType::LineSynced);
    assert!(l.find(&name("lyrics-time")).is_err());
    for (width, height) in [(800, 600), (1920, 1080)] {
        let mut l = lab(width, height, LyricsSyncType::Unsynced);
        l.step(&Step::Click(name("lyrics-time"))).unwrap();
        l.wait(200);
        for button in ["timing-tap", "timing-cancel"] {
            l.find(&name(button)).unwrap_or_else(|e| panic!("{width}: {e}"));
        }
        l.step(&Step::Click(name("timing-tap"))).unwrap();
        l.wait(300);
        l.step(&Step::Click(name("timing-cancel"))).unwrap();
        l.wait(100);
        assert!(l.app().timing().is_none() && kept(&l).is_none());
        // The space bar pauses again.
        l.step(&Step::Key("Space".into())).unwrap();
        assert!(l.app().timing().is_none());
    }
}

#[test]
fn times_of_ones_own_can_be_removed_and_another_song_ends_the_timing() {
    let mut l = lab(1440, 900, LyricsSyncType::LineSynced);
    let own = Lyrics { provider: Some(umbrify_state::timing::PROVIDER.into()), ..words(LyricsSyncType::LineSynced) };
    l.seed_lyrics(song(), Ok(Answer::Lyrics(own)));
    l.wait(200);
    l.step(&Step::Click(name("lyrics-time"))).unwrap();
    l.wait(200);
    l.step(&Step::Click(name("timing-remove"))).unwrap();
    l.wait(100);
    assert_eq!(kept(&l), Some(vec![]));
    assert!(l.app().timing().is_none());

    let mut l = lab(1440, 900, LyricsSyncType::Unsynced);
    l.step(&Step::Click(name("lyrics-time"))).unwrap();
    l.wait(200);
    assert!(l.app().timing().is_some());
    l.event(Event::Player(Box::new(umbrify_state::player::Report { is_playing: true, ..Default::default() })));
    l.wait(200);
    assert!(l.app().timing().is_none() && kept(&l).is_none());
}

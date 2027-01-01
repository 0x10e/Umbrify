//! The interface modes, the designs of the player and what can be hidden in it.
use umbrify_lab::{Lab, Setup, Step, Target};
use umbrify_state::theme::{Mode, Part, PlayerBar};
use umbrify_state::RightPanel;

fn page(width: u32, height: u32) -> Lab {
    let setup = Setup {
        page: "/themes".into(),
        width,
        height,
        right: Some(RightPanel::NowPlaying),
        showcase: true,
        ..Setup::default()
    };
    let mut lab = Lab::new(&setup).unwrap();
    lab.theme("umbrify").unwrap();
    lab.wait(900);
    lab
}

fn place(lab: &mut Lab, name: &str) -> Option<[f32; 4]> {
    lab.outcome().elements.iter().find(|e| e.name == name).map(|e| e.rect)
}

fn choose(lab: &mut Lab, name: &str) {
    lab.step(&Step::Click(Target::Name(format!("theme-choice:{name}")))).unwrap();
    lab.wait(700);
}

const BUTTONS: [&str; 8] = [
    "control-button-shuffle",
    "control-button-skip-back",
    "control-button-playpause",
    "control-button-skip-forward",
    "control-button-repeat",
    "lyrics-button",
    "control-button-queue",
    "fullscreen-mode-button",
];

/// Names of the controls of the player that are outside of the window or lie over each other.
fn crowded(lab: &mut Lab, width: f32, height: f32) -> Vec<String> {
    let all: Vec<_> = lab.outcome().elements.into_iter().filter(|e| BUTTONS.contains(&&*e.name)).collect();
    let mut wrong = Vec::new();
    for (i, one) in all.iter().enumerate() {
        let [x, y, w, h] = one.rect;
        if x < 0. || y < 0. || x + w > width || y + h > height {
            wrong.push(format!("{} leaves the window", one.name));
        }
        for other in &all[i + 1..] {
            let [a, b, c, d] = other.rect;
            if x + w > a + 0.5 && a + c > x + 0.5 && y + h > b + 0.5 && b + d > y + 0.5 {
                wrong.push(format!("{} lies over {}", one.name, other.name));
            }
        }
    }
    wrong
}

#[test]
fn the_choice_of_a_mode_stays_where_it_was_clicked() {
    let mut lab = page(1440, 900);
    for mode in Mode::ALL.iter().skip(1) {
        let name = format!("theme-choice:Interface mode:{mode:?}");
        let before = place(&mut lab, &name).unwrap();
        choose(&mut lab, &format!("Interface mode:{mode:?}"));
        let after = place(&mut lab, &name).unwrap();
        assert!((before[1] - after[1]).abs() < 1., "{mode:?} went from {} to {}", before[1], after[1]);
    }
}

#[test]
fn deck_turns_the_layout_around() {
    let mut lab = page(1440, 900);
    let sides = |lab: &mut Lab| {
        let library = place(lab, "library-item").or_else(|| place(lab, "library-item#0")).unwrap();
        (library[0], place(lab, "control-button-playpause").unwrap()[1])
    };
    let (library, player) = sides(&mut lab);
    assert!(library < 200. && player > 700.);
    choose(&mut lab, "Interface mode:Deck");
    let (library, player) = sides(&mut lab);
    assert!(library > 1100. && player < 200., "{library} {player}");
}

#[test]
fn pages_pass_below_the_player_of_glass_and_end_above_it() {
    let mut lab = page(1440, 900);
    choose(&mut lab, "Interface mode:Glass");
    let below = |r: [f32; 4]| r[1] + r[3];
    let main = place(&mut lab, "main-view").unwrap();
    let bar = place(&mut lab, "now-playing-bar").unwrap();
    assert!(below(main) > below(bar), "{main:?} ends above {bar:?}");
    assert!((below(main) - below(bar) - 12.).abs() < 1. && (bar[0] - 24.).abs() < 1., "{main:?} {bar:?}");

    // Over the player the wheel and a click do not reach what is below it.
    let (top, theme) = (place(&mut lab, "themes-page").unwrap(), lab.app().settings.appearance.theme.clone());
    let free = Target::At(400., bar[1] + bar[3] / 2.);
    lab.step(&Step::Hover(free.clone())).unwrap();
    lab.step(&Step::Wheel(5.)).unwrap();
    lab.step(&Step::Click(free)).unwrap();
    lab.wait(900);
    assert_eq!(place(&mut lab, "themes-page").unwrap()[1], top[1]);
    assert_eq!(lab.app().settings.appearance.theme, theme);

    for (x, list, room) in [(720., "themes-page", 12.), (150., "library-grid", 20.)] {
        lab.step(&Step::Hover(Target::At(x, 400.))).unwrap();
        for _ in 0..4 {
            lab.step(&Step::Wheel(60.)).unwrap();
            lab.wait(900);
        }
        let end = below(place(&mut lab, list).unwrap());
        assert!((bar[1] - end - room).abs() < 1.5, "{list} ends at {end}, the player begins at {}", bar[1]);
    }
}

/// The title of a page and the head of its list stay at the top as one piece of the page's own glass.
#[test]
fn what_stays_at_the_top_of_a_page_of_glass_is_no_block() {
    for theme in ["umbrify", "blossom"] {
        let mut lab = page(1440, 900);
        lab.theme(theme).unwrap();
        choose(&mut lab, "Interface mode:Glass");
        lab.step(&Step::Click(Target::Name("library-item#3".into()))).unwrap();
        lab.wait(1500);
        lab.step(&Step::Hover(Target::At(660., 400.))).unwrap();
        lab.step(&Step::Wheel(4.)).unwrap();
        // The pointer goes away, so that no row is lit.
        lab.step(&Step::Hover(Target::At(720., 20.))).unwrap();
        lab.wait(1500);
        assert!(place(&mut lab, "topbar-title").is_some(), "{theme}: the page has not been scrolled");
        let top = place(&mut lab, "main-view").unwrap()[1];
        let pixels = lab.pixels();
        // Between the title and the plays nothing is written. The lower end of the title, the upper one of the head of
        // the list, its lower one, and the page below it.
        let seen @ [title, upper, lower, row] = [60., 68., 95., 104.].map(|y| {
            let at = ((top + y) as usize * 1440 + 660) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        });
        let apart = |a: [u8; 3], b: [u8; 3]| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap();
        assert!(apart(title, upper) <= 4, "{theme}: two blocks, one above the other: {seen:?}");
        assert!(apart(lower, row) <= 24, "{theme}: a block over the page: {seen:?}");
    }
}

#[test]
fn every_design_of_the_player_keeps_its_buttons_apart() {
    let mut wrong = Vec::new();
    for (width, height) in [(1000, 700), (1440, 900)] {
        let mut lab = page(width, height);
        for mode in [Mode::Theme, Mode::Deck] {
            choose(&mut lab, &format!("Interface mode:{mode:?}"));
            for design in PlayerBar::ALL {
                let mut look = lab.app().settings.appearance.player.clone();
                look.design = Some(*design);
                let intent = umbrify_state::theme::Intent::Player(look);
                lab.act(umbrify_state::Action::Set(umbrify_state::Setting::Theme(intent)));
                lab.wait(300);
                for what in crowded(&mut lab, width as f32, height as f32) {
                    wrong.push(format!("{width} {mode:?} {design:?}: {what}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_is_hidden_in_the_player_is_gone_and_comes_back() {
    let mut lab = page(1440, 900);
    for (part, mark) in [
        (Part::Shuffle, "control-button-shuffle"),
        (Part::Repeat, "control-button-repeat"),
        (Part::Lyrics, "lyrics-button"),
        (Part::Queue, "control-button-queue"),
        (Part::Devices, "connect-device-button"),
        (Part::Volume, "volume-bar"),
        (Part::FullScreen, "fullscreen-mode-button"),
    ] {
        assert!(place(&mut lab, mark).is_some(), "{mark}");
        choose(&mut lab, &format!("Shown in the player:{part:?}"));
        assert!(place(&mut lab, mark).is_none(), "{mark} is still there");
        choose(&mut lab, &format!("Shown in the player:{part:?}"));
        assert!(place(&mut lab, mark).is_some(), "{mark} did not come back");
    }
}

/// The view with the lyrics, while the song plays.
fn lyrics() -> Lab {
    let mut lab = page(1440, 900);
    lab.step(&Step::Click(Target::Name("lyrics-button".into()))).unwrap();
    if !lab.app().player.is_playing.get() {
        lab.step(&Step::Click(Target::Name("control-button-playpause".into()))).unwrap();
    }
    lab.step(&Step::Hover(Target::At(900., 500.))).unwrap();
    lab.wait(1200);
    lab
}

#[test]
fn the_buttons_above_the_lyrics_leave_a_resting_pointer_alone() {
    let mut lab = lyrics();
    assert!(place(&mut lab, "cinema-close").is_some());
    lab.wait(3500);
    assert!(place(&mut lab, "cinema-close").is_none(), "they are still there");
    lab.step(&Step::Hover(Target::At(920., 520.))).unwrap();
    lab.wait(500);
    let close = place(&mut lab, "cinema-close").expect("the pointer brings them back");
    // Under the pointer they stay.
    lab.step(&Step::Hover(Target::At(close[0] + 10., close[1] + 10.))).unwrap();
    lab.wait(4000);
    assert!(place(&mut lab, "cinema-close").is_some());
    lab.wait(3500);
    assert!(place(&mut lab, "cinema-close").is_none() && place(&mut lab, "player-shown").is_some());
    lab.step(&Step::Hover(Target::At(900., 500.))).unwrap();
    // While the song is paused as well.
    lab.step(&Step::Click(Target::Name("control-button-playpause".into()))).unwrap();
    lab.step(&Step::Hover(Target::At(900., 500.))).unwrap();
    lab.wait(4000);
    assert!(place(&mut lab, "cinema-close").is_some());
}

#[test]
fn in_full_screen_the_player_leaves_as_well() {
    let mut lab = lyrics();
    lab.step(&Step::Click(Target::Name("cinema-fullscreen".into()))).unwrap();
    lab.step(&Step::Hover(Target::At(900., 500.))).unwrap();
    lab.wait(1200);
    let player = place(&mut lab, "player-shown").unwrap();
    let text = |lab: &Lab| {
        let inside = |r: rust_glass::Rect| r.min.y >= player[1] && r.max.y <= player[1] + player[3];
        lab.painted()
            .iter()
            .filter(|m| matches!(m.what, rust_glass::paint::Painted::Text(_)) && m.alpha > 0.1 && inside(m.rect))
            .count()
    };
    assert!(text(&lab) > 1);
    lab.wait(3500);
    assert!(place(&mut lab, "player-shown").is_none() && place(&mut lab, "cinema-fullscreen").is_none());
    assert_eq!(text(&lab), 0, "something of it is still painted");
    lab.step(&Step::Hover(Target::At(920., 520.))).unwrap();
    lab.wait(500);
    assert!(place(&mut lab, "player-shown").is_some() && place(&mut lab, "cinema-fullscreen").is_some());
}

#[test]
fn the_cover_turns_after_the_pointer_and_back() {
    let mut lab = lyrics();
    let cover = place(&mut lab, "lyrics-cover").unwrap();
    assert!(place(&mut lab, "cover-leans").is_none());
    lab.step(&Step::Hover(Target::At(cover[0] + 30., cover[1] + 30.))).unwrap();
    lab.wait(600);
    assert_eq!(place(&mut lab, "cover-leans"), Some(cover), "its place stays the same");
    lab.step(&Step::Hover(Target::At(900., 500.))).unwrap();
    lab.wait(2000);
    assert!(place(&mut lab, "cover-leans").is_none());
}

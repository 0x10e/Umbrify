//! The window of the installer, in every size and every language.
use rust_glass::input::{Event, Key};
use rust_glass::Rect;
use umbrify_lab::setup::{page, Installer, PAGES};
use umbrify_state::settings::{Language, Settings};
use umbrify_ui::setup_window::{Page, Wish, LEAST};
use umbrify_ui::WindowRequest;

fn installer(name: &str, size: (u32, u32)) -> Installer {
    let mut window = Installer::new(Settings::default(), page(name).unwrap(), size, 1.).unwrap();
    window.step(&[], 100);
    window
}

fn place(window: &Installer, name: &str) -> Rect {
    window.marks().iter().find(|m| m.name == name).unwrap_or_else(|| panic!("there is no {name}")).rect
}

fn inside(outer: Rect, inner: Rect) -> bool {
    inner.min.x >= outer.min.x - 0.5
        && inner.min.y >= outer.min.y - 0.5
        && inner.max.x <= outer.max.x + 0.5
        && inner.max.y <= outer.max.y + 0.5
}

#[test]
fn nothing_is_cut_or_lies_over_something_else_in_any_size_and_language() {
    let least = (LEAST.0 as u32, LEAST.1 as u32);
    std::thread::scope(|s| {
        for size in [least, (480, 600), (639, 520), (640, 460), (840, 520), (1440, 900)] {
            s.spawn(move || {
                for language in Language::ALL {
                    for name in PAGES {
                        let settings = Settings { language: Some(language.code().into()), ..Settings::default() };
                        let mut window = Installer::new(settings, page(name).unwrap(), size, 1.).unwrap();
                        window.step(&[], 50);
                        let about = format!("{name} in {} at {size:?}", language.code());
                        let (panel, brand) = (place(&window, "setup-page"), place(&window, "setup-brand"));
                        assert!(
                            panel.intersect(brand).width() <= 0. || panel.intersect(brand).height() <= 0.,
                            "{about}"
                        );
                        let screen =
                            Rect { min: Default::default(), max: rust_glass::vec2(size.0 as f32, size.1 as f32) };
                        assert!(inside(screen, panel) && inside(screen, brand), "{about}");
                        assert!(inside(brand, place(&window, "setup-icon")), "{about}: the icon");
                        let buttons: Vec<_> = window
                            .marks()
                            .iter()
                            .filter(|m| {
                                ["setup-install", "setup-open", "setup-remove", "setup-close"].contains(&&*m.name)
                            })
                            .map(|m| m.rect)
                            .collect();
                        for (n, a) in buttons.iter().enumerate() {
                            assert!(inside(panel, *a), "{about}: a button at {a:?} in {panel:?}");
                            for b in &buttons[..n] {
                                let both = a.intersect(*b);
                                assert!(both.width() <= 0. || both.height() <= 0., "{about}: {a:?} over {b:?}");
                            }
                        }
                        let foot = buttons.iter().map(|b| b.min.y).fold(panel.max.y, f32::min);
                        for text in window.marks().iter().filter(|m| m.name == "setup-text") {
                            assert!(
                                text.rect.min.x >= panel.min.x && text.rect.max.x <= panel.max.x,
                                "{about}: too wide"
                            );
                            assert!(
                                text.visible.height() <= 0. || text.visible.max.y <= foot,
                                "{about}: under a button"
                            );
                        }
                        // With the usual size nobody has to scroll.
                        if size.0 >= 840 {
                            let whole = |m: &&umbrify_ui::Mark| m.name == "setup-text" && m.visible != m.rect;
                            assert!(!window.marks().iter().any(|m| whole(&m)), "{about}: cut");
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn the_panels_stand_side_by_side_as_soon_as_there_is_room() {
    let narrow = installer("install", (480, 640));
    assert!(place(&narrow, "setup-brand").max.y < place(&narrow, "setup-page").min.y);
    let wide = installer("install", (840, 520));
    let (brand, page) = (place(&wide, "setup-brand"), place(&wide, "setup-page"));
    assert!(brand.max.x < page.min.x && brand.min.y == page.min.y && brand.max.y == page.max.y);
}

#[test]
fn the_buttons_say_what_people_want() {
    let mut window = installer("install", (840, 520));
    assert_eq!(window.step(&[Event::Key(Key::Enter)], 0), [Wish::Install], "at once");
    assert!(window.window().choices.desktop);
    assert_eq!(window.click("setup-desktop"), []);
    assert!(!window.window().choices.desktop, "no icon on the desktop");
    assert_eq!(window.click("setup-install"), [Wish::Install]);
    assert_eq!(window.click("setup-close"), [Wish::Close]);
    assert_eq!(window.step(&[Event::Key(Key::Escape)], 0), [Wish::Close]);
    window.window().page = Page::Ready;
    window.step(&[], 400);
    assert_eq!(window.click("setup-open"), [Wish::Open]);
    window.window().page = page("failed").unwrap();
    window.step(&[], 400);
    assert_eq!(window.click("setup-install"), [Wish::Install], "once more");
}

#[test]
fn data_goes_only_when_somebody_says_so() {
    let mut window = installer("remove", (840, 520));
    assert!(!window.window().choices.forget);
    assert_eq!(window.step(&[Event::Key(Key::Enter)], 50), [Wish::Close], "enter deletes nothing");
    assert_eq!(window.click("setup-forget"), []);
    assert!(window.window().choices.forget);
    assert_eq!(window.click("setup-remove"), [Wish::Remove]);
}

#[test]
fn nobody_stops_in_the_middle_and_the_rest_keeps_still() {
    let mut window = installer("working", (840, 520));
    assert_eq!(window.step(&[Event::Key(Key::Escape)], 50), []);
    assert_eq!(window.click("Close"), [], "nor with the cross");
    assert!(window.context().wants_repaint(), "the lines move while he rises");
    let mut window = installer("install", (840, 520));
    window.step(&[], 1000);
    assert!(!window.context().wants_repaint(), "nothing is drawn for nothing");
    assert_eq!(window.click("Close"), [Wish::Window(WindowRequest::Close)]);
}

/// A small window whose page is too long scrolls, and the buttons stay.
#[test]
fn what_does_not_fit_can_be_reached() {
    let settings = Settings { language: Some("de".into()), ..Settings::default() };
    let size = (LEAST.0 as u32, LEAST.1 as u32);
    let mut window = Installer::new(settings, page("remove").unwrap(), size, 1.).unwrap();
    window.step(&[], 100);
    let (button, last) = (place(&window, "setup-remove"), |w: &Installer| place(w, "setup-forget").min.y);
    let before = last(&window);
    window.step(&[Event::PointerMoved(rust_glass::vec2(180., 300.))], 20);
    window.step(&[Event::Scroll(rust_glass::vec2(0., -400.))], 600);
    assert_eq!(place(&window, "setup-remove"), button);
    assert!(last(&window) <= before);
}

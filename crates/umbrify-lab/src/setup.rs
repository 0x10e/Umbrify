//! Draws the window of the installer without one.

use crate::{fonts_dir, load_fonts};
use rust_glass::app::{App, FrameInfo};
use rust_glass::headless::Headless;
use rust_glass::input::Event;
use rust_glass::{vec2, Context};
use umbrify_state::settings::Settings;
use umbrify_ui::setup_window::{Choices, Page, SetupWindow, Wish};
use umbrify_ui::{theme, Mark};

const FRAME: f64 = 1. / 60.;
/// The pages by the names that the command line gives them.
pub const PAGES: [&str; 9] =
    ["install", "update", "working", "ready", "failed", "remove", "removing", "gone", "left-over"];

/// A page with the longest that can be in it.
pub fn page(name: &str) -> Option<Page> {
    let why = "There is not enough space on the disk. (os error 112)";
    let left = r"C:\Users\Somebody\AppData\Local\Programs\umbrify\data";
    Some(match name {
        "install" => Page::Install { over: None, newer: false },
        "update" => Page::Install { over: Some("0.9.0".into()), newer: true },
        "working" => Page::Working { removing: false, part: 0.6 },
        "ready" => Page::Ready,
        "failed" => Page::Failed { why: why.into() },
        "remove" => Page::Remove,
        "removing" => Page::Working { removing: true, part: 0.6 },
        "gone" => Page::Gone { kept: true, left: None },
        "left-over" => Page::Gone { kept: false, left: Some(left.into()) },
        _ => return None,
    })
}

pub struct Installer {
    host: Headless,
    screen: Screen,
    size: (u32, u32),
}

struct Screen {
    window: SetupWindow,
    wishes: Vec<Wish>,
}

impl App for Screen {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let wishes = self.window.frame(ctx);
        self.wishes.extend(wishes);
    }
}

impl Installer {
    /// `size` in points.
    pub fn new(settings: Settings, page: Page, size: (u32, u32), scale: f32) -> Result<Self, String> {
        let pixels = ((size.0 as f32 * scale) as u32, (size.1 as f32 * scale) as u32);
        let mut host = Headless::new(pixels.0, pixels.1, scale)?;
        host.set_full_redraw(true);
        theme::use_fonts(&mut host.ctx, fonts_dir().map(|dir| load_fonts(&dir)).unwrap_or_default());
        umbrify_ui::words::speak(settings.language());
        let choices = Choices { desktop: true, forget: false };
        let mut window = SetupWindow::new(settings, page, env!("CARGO_PKG_VERSION").into(), choices);
        window.keep_marks();
        Ok(Self { host, screen: Screen { window, wishes: Vec::new() }, size: pixels })
    }

    pub fn window(&mut self) -> &mut SetupWindow {
        &mut self.screen.window
    }

    pub fn context(&mut self) -> &mut Context {
        &mut self.host.ctx
    }

    pub fn marks(&self) -> &[Mark] {
        self.screen.window.marks()
    }

    /// Sends the events in one frame and lets time pass. Returns what was asked for.
    pub fn step(&mut self, events: &[Event], ms: u32) -> Vec<Wish> {
        self.host.step(&mut self.screen, FRAME, events);
        for _ in 0..(f64::from(ms) / 1000. / FRAME) as usize {
            self.host.step(&mut self.screen, FRAME, &[]);
        }
        std::mem::take(&mut self.screen.wishes)
    }

    /// Clicks into the middle of what has this name.
    pub fn click(&mut self, name: &str) -> Vec<Wish> {
        let mark = self.marks().iter().find(|m| m.name == name).unwrap_or_else(|| panic!("there is no {name}"));
        let at = mark.visible.center();
        let moved = self.step(&[Event::PointerMoved(vec2(at.x, at.y))], 20);
        [moved, self.step(&[Event::PointerDown], 20), self.step(&[Event::PointerUp], 20)].concat()
    }

    pub fn png(&mut self) -> Result<Vec<u8>, String> {
        crate::encode(&self.host.pixels(), self.size.0, self.size.1)
    }
}

//! Installing and removing umbrify, each in a window that looks like the program. `--quiet` does it without one, for
//! scripts and for package managers.

use crate::{fonts, platform};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use umbrify_runtime::{Settings, SettingsFile};
use umbrify_setup::{Target, Version, BUILD};
use umbrify_ui::rust_glass::app::{run, App, FrameInfo, Options};
use umbrify_ui::rust_glass::context::HostCommand;
use umbrify_ui::rust_glass::{Context, Waker};
use umbrify_ui::setup_window::{Choices, Page, SetupWindow, Wish, LEAST, SIZE};
use umbrify_ui::words::{put, t};
use umbrify_ui::{theme, WindowRequest};

/// Mostly it takes only a moment. A page that is gone before it can be read looks like a fault.
const SHORTEST: Duration = Duration::from_millis(900);
/// The end of the progress is seen, too.
const FULL: Duration = Duration::from_millis(600);

/// What there is to do it with.
#[derive(Clone)]
struct Job {
    exe: PathBuf,
    target: Target,
    /// Where the user keeps the songs and pictures, if that is another place.
    moved: Option<PathBuf>,
}

/// What the work says to the window.
enum News {
    Part(f32),
    Installed(Result<PathBuf, String>),
    /// With a folder that could not be deleted.
    Removed(Option<PathBuf>),
}

/// The settings that are there already, for the look and the language, and what is done. `None` when Windows does not
/// say where the folders of this user are.
fn begin(exe: &Path) -> Option<(Job, Settings)> {
    let target = Target::current_user()?;
    let loaded = Settings::load(&target.data.join("settings.json"));
    let spoken = platform::language().filter(|_| loaded.first).unwrap_or(loaded.settings.language());
    umbrify_ui::words::speak_elsewhere(spoken);
    // As the runtime names it below the folder that the user has chosen.
    let moved = loaded.settings.cache_dir.as_ref().map(|d| Path::new(d).join("umbrify")).filter(|d| d.is_absolute());
    Some((Job { exe: exe.into(), target, moved }, loaded.settings))
}

impl Job {
    fn install(&self, desktop: bool, part: impl Fn(f32)) -> std::io::Result<PathBuf> {
        part(0.2);
        platform::end_running();
        part(0.6);
        self.target.install(&self.exe, BUILD, &umbrify_ui::dialogs::third_party(), desktop)
    }

    fn remove(&self, all: bool, part: impl Fn(f32)) -> Option<PathBuf> {
        part(0.2);
        platform::end_running();
        part(0.6);
        let left = self.target.uninstall(&std::env::temp_dir(), all, self.moved.as_deref());
        platform::unregister(&self.exe);
        left.into_iter().next()
    }

    /// Nobody is asked. Starts the program when it is there.
    fn install_quietly(&self) -> std::io::Result<()> {
        let installed = self.install(self.target.on_desktop(), |_| ())?;
        start(&installed)
    }
}

/// `--updated` lets it come to the front.
fn start(installed: &Path) -> std::io::Result<()> {
    Command::new(installed).arg("--updated").spawn().map(drop)
}

/// Installs this copy for the user. Says why, if it still has to be used from where it is.
pub fn install(exe: &Path, quiet: bool) -> Result<(), String> {
    let (job, settings) = begin(exe).ok_or("Windows does not say where the programs of this user belong.")?;
    if !quiet {
        let over = job.target.installed();
        let newer = over.as_deref().and_then(Version::parse) < Version::parse(BUILD) && over.is_some();
        let choices = Choices { desktop: job.target.on_desktop(), forget: false };
        let page = Page::Install { over, newer };
        if show(job.clone(), settings, page, choices, t("Install umbrify")) {
            return Ok(());
        }
    }
    job.install_quietly().map_err(|e| e.to_string())
}

/// Takes umbrify away. Whether what it kept goes too is up to the user: without an answer it stays.
pub fn uninstall(exe: &Path, quiet: bool) {
    let Some((job, settings)) = begin(exe) else { return platform::unregister(exe) };
    let choices = Choices { desktop: false, forget: false };
    if quiet || !show(job.clone(), settings, Page::Remove, choices, t("Remove umbrify")) {
        job.remove(false, |_| ());
    }
}

/// `false` when there was no window, so that nobody could answer.
fn show(job: Job, settings: Settings, page: Page, choices: Choices, title: &str) -> bool {
    let options = Options {
        title: title.into(),
        app_id: "umbrify".into(),
        size: SIZE,
        min_size: LEAST,
        software: !settings.hardware_acceleration,
        icon: platform::window_icon(),
        ..Options::desktop()
    };
    let window = Window {
        fonts: fonts::in_memory(&job.target.data.join("cache")),
        ui: SetupWindow::new(settings, page, BUILD.into(), choices),
        job,
        news: None,
        installed: None,
        wake: Arc::default(),
    };
    let shown = run(options, window);
    if let Err(e) = &shown {
        umbrify_log::trouble!("app", "The window of the installer could not open: {e}");
    }
    shown.is_ok()
}

struct Window {
    ui: SetupWindow,
    job: Job,
    fonts: Vec<Vec<u8>>,
    /// While something is done.
    news: Option<Receiver<News>>,
    installed: Option<PathBuf>,
    wake: Arc<OnceLock<Waker>>,
}

impl Window {
    /// Does it on another thread. The window goes on.
    fn work(&mut self, removing: bool) {
        self.ui.page = Page::Working { removing, part: 0. };
        let (say, news) = channel();
        self.news = Some(news);
        let (job, choices, wake) = (self.job.clone(), self.ui.choices, self.wake.clone());
        std::thread::spawn(move || {
            let say = |news| {
                let _ = say.send(news);
                if let Some(waker) = wake.get() {
                    waker.wake();
                }
            };
            let part = |part| say(News::Part(part));
            let since = Instant::now();
            let end = if removing {
                News::Removed(job.remove(choices.forget, part))
            } else {
                News::Installed(job.install(choices.desktop, part).map_err(|e| e.to_string()))
            };
            std::thread::sleep(SHORTEST.saturating_sub(since.elapsed()));
            if !matches!(end, News::Installed(Err(_))) {
                part(1.);
                std::thread::sleep(FULL);
            }
            say(end);
        });
    }

    fn hear(&mut self) {
        while let Some(news) = self.news.as_ref().and_then(|news| news.try_recv().ok()) {
            let page = match news {
                News::Part(now) => {
                    if let Page::Working { part, .. } = &mut self.ui.page {
                        *part = now;
                    }
                    continue;
                }
                News::Installed(Ok(exe)) => {
                    self.installed = Some(exe);
                    Page::Ready
                }
                News::Installed(Err(why)) => Page::Failed { why },
                News::Removed(left) => Page::Gone {
                    kept: !self.ui.choices.forget && self.job.target.data.exists(),
                    left: left.map(|left| left.display().to_string()),
                },
            };
            self.news = None;
            self.ui.page = page;
        }
    }
}

impl App for Window {
    fn setup(&mut self, ctx: &mut Context) {
        theme::use_fonts(ctx, std::mem::take(&mut self.fonts));
        if let Some(waker) = ctx.waker() {
            let _ = self.wake.set(waker);
        }
    }

    fn woken(&mut self, ctx: &mut Context) {
        ctx.request_repaint();
    }

    fn close_requested(&mut self, _: &mut Context) -> bool {
        // Half an installation is none.
        self.news.is_none()
    }

    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        self.hear();
        self.ui.about(info.maximized, info.high_contrast);
        for wish in self.ui.frame(ctx) {
            let command = match wish {
                Wish::Install | Wish::Remove => {
                    self.work(wish == Wish::Remove);
                    ctx.request_repaint();
                    continue;
                }
                Wish::Open => {
                    if let Some(Err(e)) = self.installed.as_deref().map(start) {
                        platform::complain(&put("umbrify could not start: {0}", &e.to_string()), false);
                    }
                    HostCommand::Close
                }
                Wish::Close | Wish::Window(WindowRequest::Close) => HostCommand::Close,
                Wish::Window(WindowRequest::Minimize) => HostCommand::Minimize,
                Wish::Window(WindowRequest::Maximize) => HostCommand::Maximize,
                Wish::Window(WindowRequest::Restore) => HostCommand::Restore,
                Wish::Window(WindowRequest::StartDrag) => HostCommand::StartDrag,
                Wish::Window(WindowRequest::SystemMenu(at)) => HostCommand::SystemMenu(at),
                Wish::Window(_) => continue,
            };
            ctx.window_command(command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use umbrify_setup::install::DATA;

    /// A place where nothing of the real installation is.
    fn job(name: &str) -> (tempfile::TempDir, Job) {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("program");
        let registry = format!(r"Software\UmbrifyTest\{}-{name}", std::process::id());
        let target = Target {
            data: program.join(DATA),
            program,
            start_menu: dir.path().join("menu"),
            desktop: Some(dir.path().to_path_buf()),
            run: format!("{registry}-run"),
            registry,
        };
        let exe = dir.path().join("umbrify-setup.exe");
        std::fs::write(&exe, "program").unwrap();
        (dir, Job { exe, target, moved: None })
    }

    #[test]
    fn what_goes_wrong_is_said_and_the_window_can_be_closed_again() {
        let (_dir, mut job) = job("window");
        job.exe = job.exe.with_file_name("missing.exe");
        let choices = Choices { desktop: true, forget: false };
        let page = Page::Install { over: None, newer: false };
        let ui = SetupWindow::new(Settings::default(), page, BUILD.into(), choices);
        let (say, news) = channel();
        let mut window = Window { ui, job, fonts: Vec::new(), news: Some(news), installed: None, wake: Arc::default() };
        window.ui.page = Page::Working { removing: false, part: 0. };
        assert!(!window.close_requested(&mut Context::new()), "not in the middle of it");
        say.send(News::Part(0.6)).unwrap();
        window.hear();
        assert_eq!(window.ui.page, Page::Working { removing: false, part: 0.6 });
        say.send(News::Installed(Err("no room".into()))).unwrap();
        window.hear();
        assert_eq!(window.ui.page, Page::Failed { why: "no room".into() });
        assert!(window.close_requested(&mut Context::new()));
        let (say, news) = channel();
        window.news = Some(news);
        say.send(News::Removed(None)).unwrap();
        window.hear();
        assert_eq!(window.ui.page, Page::Gone { kept: false, left: None });
    }
}

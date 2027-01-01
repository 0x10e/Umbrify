//! The program: a window, the runtime, the player, and the wires between them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cover;
mod fonts;
mod frame;
mod host;
#[cfg(feature = "memory")]
mod memory;
mod places;
mod platform;
#[cfg(feature = "silent")]
mod script;
#[cfg(windows)]
mod setup;
mod themes;
mod updates;
#[cfg(windows)]
mod windows;

use umbrify_setup::Kind;
use umbrify_ui::rust_glass::app::{run, Options};
use umbrify_ui::rust_glass::WindowsFrame;

fn main() {
    // A window without sound that uses the files of the user would only confuse them.
    #[cfg(feature = "silent")]
    if std::env::var_os("UMBRIFY_LAB").is_none() {
        eprintln!("This silent build is for tests: set UMBRIFY_LAB to a folder for its files.");
        std::process::exit(2);
    }
    if std::env::args().skip(1).any(|a| matches!(&*a, "--version" | "--help")) {
        println!("umbrify {}", umbrify_setup::BUILD);
        return;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let kind = Kind::of(&exe);
    let asked = |what: &str| std::env::args().skip(1).any(|a| a == what);
    if asked("--uninstall") {
        #[cfg(windows)]
        return setup::uninstall(&exe, asked("--quiet"));
        #[cfg(not(windows))]
        return platform::unregister(&exe);
    }
    #[cfg(windows)]
    if kind == Kind::Setup {
        match setup::install(&exe, asked("--quiet")) {
            Ok(()) => return,
            // It still works from where it is.
            Err(e) => eprintln!("umbrify could not be installed: {e}"),
        }
    }
    let Some(program) = platform::Program::begin() else { return };
    let places = places::Places::find(&kind, program.apart());
    umbrify_ui::rust_glass::crash::watch(places.crash(), &format!("umbrify {}", umbrify_setup::BUILD));
    let how = if matches!(kind, Kind::Portable(_)) { "portable" } else { "installed" };
    let about = format!("{}, {how}, {}", umbrify_setup::BUILD, platform::system());
    umbrify_log::begin(places.log(), &about);
    let updates = updates::Updates::find(&exe, &kind, &places);
    // Mostly at once. Otherwise a newer version runs now.
    let program = match &updates {
        Some(updates) => match updates.before(program) {
            Some(program) => program,
            None => return,
        },
        None => program,
    };
    let files = places.everything();
    let trial = updates.as_ref().is_some_and(updates::Updates::on_trial);
    let host = match host::Host::new(places, &program, updates.clone()) {
        Ok(host) => host,
        Err(e) => {
            platform::complain(&umbrify_ui::words::put("umbrify could not start: {0}", &e.to_string()), trial);
            umbrify_log::flush();
            std::process::exit(1);
        }
    };
    let placement = host.placement();
    let frame = places::aside(1600, 900).unwrap_or(WindowsFrame {
        placement,
        activate: program.takes_focus(),
        ..WindowsFrame::default()
    });
    let desktop = Options::desktop();
    // On Windows the frame brings the window to its last place and size.
    let size = placement
        .filter(|_| platform::uses_native_frame())
        .map_or(desktop.size, |p| (p.width.max(800) as f32, p.height.max(600) as f32));
    let options = Options {
        title: platform::PRODUCT.into(),
        app_id: "umbrify".into(),
        size,
        windows_frame: (!platform::uses_native_frame()).then_some(frame),
        visible: program.shows_window(),
        // The buttons of macOS stand in our bar, and a title bar of the system is as dark as the interface.
        mac_bar: Some(umbrify_ui::shell::NAV),
        title_bar_follows_theme: platform::uses_native_frame(),
        software: !host.hardware_acceleration(),
        ..desktop
    };
    #[cfg(feature = "memory")]
    memory::sample("before_window");
    if let Err(e) = run(options, host) {
        platform::complain(&umbrify_ui::words::put("umbrify could not open its window: {0}", &e.to_string()), trial);
        umbrify_log::flush();
        std::process::exit(1);
    }
    // The window and its scripts are gone. What one of them was just storing may still be on its way to the disk.
    umbrify_ui::extensions::wait_for_stores(std::time::Duration::from_secs(2));
    umbrify_log::note!("start", "the window is closed");
    umbrify_log::flush();
    program.end(&files);
    if let Some(updates) = updates {
        updates.after();
    }
}

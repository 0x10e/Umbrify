//! Installing for the current user, without administrator rights.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const EXE: &str = "umbrify.exe";
/// The program that was replaced, a newer one that waits to be put in place, one that is just being written, and one
/// that did not come up. Windows lets a running file be renamed, but not deleted.
const OLD: &str = if cfg!(windows) { "umbrify.old.exe" } else { ".umbrify.old" };
const STAGED: &str = if cfg!(windows) { "umbrify.new.exe" } else { ".umbrify.new" };
const UNSTAGED: &str = if cfg!(windows) { "umbrify.part.exe" } else { ".umbrify.part" };
const FAILED: &str = if cfg!(windows) { "umbrify.failed.exe" } else { ".umbrify.failed" };
/// The licenses of what others wrote.
pub const THIRD_PARTY: &str = "THIRD_PARTY.md";
/// This file beside the program makes it a portable copy.
pub const PORTABLE: &str = "portable";
/// Everything that umbrify keeps lies in this folder beside the program, portable or installed.
pub const DATA: &str = "data";
pub const APP_ID: &str = "0x10e.umbrify";

/// How this copy of the program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It was downloaded to be installed.
    Setup,
    /// Data belongs into this folder.
    Portable(PathBuf),
    Installed,
}

impl Kind {
    pub fn of(exe: &Path) -> Self {
        let name = exe.file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let folder = exe.parent().unwrap_or(Path::new("."));
        if folder.join(PORTABLE).exists() {
            Kind::Portable(folder.join(DATA))
        } else if name.contains("setup") {
            Kind::Setup
        } else {
            Kind::Installed
        }
    }
}

/// Where things go.
#[derive(Clone, Debug)]
pub struct Target {
    pub program: PathBuf,
    pub start_menu: PathBuf,
    /// Gets a shortcut if the user wants one.
    pub desktop: Option<PathBuf>,
    /// Settings, sign-in, extensions, songs and pictures. Nothing of umbrify lies anywhere else, except for a cache
    /// that the user has moved.
    pub data: PathBuf,
    /// Below `HKEY_CURRENT_USER`. The entry in "Installed apps".
    pub registry: String,
    /// Below `HKEY_CURRENT_USER`. What starts with Windows, so that nothing stays there after removal.
    pub run: String,
}

impl Target {
    pub fn current_user() -> Option<Self> {
        Self::below(std::env::var_os("LOCALAPPDATA")?.into(), std::env::var_os("APPDATA")?.into())
    }

    /// `None` for folders that are not full paths. Files would go to and from wherever the program was started.
    fn below(local: PathBuf, roaming: PathBuf) -> Option<Self> {
        if !local.is_absolute() || !roaming.is_absolute() {
            return None;
        }
        let program = local.join("Programs").join("umbrify");
        Some(Self {
            data: program.join(DATA),
            program,
            start_menu: roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
            desktop: desktop(&roaming),
            registry: r"Software\Microsoft\Windows\CurrentVersion\Uninstall\umbrify".into(),
            run: r"Software\Microsoft\Windows\CurrentVersion\Run".into(),
        })
    }

    pub fn exe(&self) -> PathBuf {
        self.program.join(EXE)
    }

    pub fn shortcut(&self) -> PathBuf {
        self.start_menu.join("umbrify.lnk")
    }

    fn desktop_shortcut(&self) -> Option<PathBuf> {
        Some(self.desktop.as_ref()?.join("umbrify.lnk"))
    }

    /// The version that is installed, as Windows lists it.
    #[cfg(windows)]
    pub fn installed(&self) -> Option<String> {
        let key = windows_registry::CURRENT_USER.open(&self.registry).ok().filter(|_| self.exe().exists())?;
        key.get_string("DisplayVersion").ok()
    }

    /// Whether the desktop has our icon, or gets one because umbrify is new here. Somebody who took it away does not want
    /// it back.
    pub fn on_desktop(&self) -> bool {
        !self.exe().exists() || self.desktop_shortcut().is_some_and(|link| link.exists())
    }

    /// Copies `from` to its place, over an older version if there is one, with `licenses` beside it, and tells Windows
    /// about it. `desktop` says whether there is an icon on the desktop afterwards. Returns the program to start.
    pub fn install(&self, from: &Path, version: &str, licenses: &str, desktop: bool) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.program)?;
        fs::write(self.program.join(THIRD_PARTY), licenses)?;
        let fresh = self.program.join(STAGED);
        fs::copy(from, &fresh)?;
        replace(&self.exe(), &fresh)?;
        #[cfg(windows)]
        {
            fs::create_dir_all(&self.start_menu)?;
            crate::shortcut::write(&self.shortcut(), &self.exe(), APP_ID).map_err(io::Error::other)?;
            if let Some(link) = self.desktop_shortcut() {
                // The program is there without it, too.
                if !desktop {
                    let _ = fs::remove_file(link);
                } else if !link.exists() {
                    let _ = crate::shortcut::write(&link, &self.exe(), APP_ID);
                }
            }
            self.register(version).map_err(io::Error::other)?;
        }
        #[cfg(not(windows))]
        let _ = (version, desktop);
        Ok(self.exe())
    }

    #[cfg(windows)]
    fn register(&self, version: &str) -> windows_registry::Result<()> {
        let key = windows_registry::CURRENT_USER.create(&self.registry)?;
        let exe = self.exe().display().to_string();
        key.set_string("DisplayName", "umbrify")?;
        key.set_string("DisplayVersion", version)?;
        key.set_string("Publisher", "0x10e")?;
        key.set_string("DisplayIcon", &exe)?;
        key.set_string("InstallLocation", self.program.display().to_string())?;
        key.set_string("UninstallString", format!("\"{exe}\" --uninstall"))?;
        key.set_string("QuietUninstallString", format!("\"{exe}\" --uninstall --quiet"))?;
        key.set_u32("NoModify", 1)?;
        key.set_u32("NoRepair", 1)?;
        let size = fs::metadata(self.exe()).map_or(0, |m| m.len() / 1024);
        key.set_u32("EstimatedSize", size.min(u64::from(u32::MAX)) as u32)
    }

    /// After an update: tells Windows which version it is now. Only for the installed copy.
    #[cfg(windows)]
    pub fn updated(&self, exe: &Path, version: &str) {
        let size = fs::metadata(exe).map_or(0, |m| m.len() / 1024).min(u64::from(u32::MAX)) as u32;
        let key = windows_registry::CURRENT_USER.options().read().write().open(&self.registry);
        if let Some(key) = key.ok().filter(|_| exe == self.exe()) {
            let _ = key.set_string("DisplayVersion", version);
            let _ = key.set_u32("EstimatedSize", size);
        }
    }

    /// Takes everything away that [`Self::install`] made, and what can be loaded again. With `all` the settings, the login
    /// and the extensions go too. Without it a new installation starts with them. `moved` is where the user keeps the songs
    /// and pictures, if that is another place. Only these two go there: a folder of that name may have been there before.
    /// The program cannot delete its own file while it runs, so that goes to `trash`, the folder for temporary files.
    /// Returns what could not be removed.
    pub fn uninstall(&self, trash: &Path, all: bool, moved: Option<&Path>) -> Vec<PathBuf> {
        let _ = fs::remove_file(self.shortcut());
        if let Some(link) = self.desktop_shortcut() {
            let _ = fs::remove_file(link);
        }
        #[cfg(windows)]
        {
            let _ = windows_registry::CURRENT_USER.remove_tree(&self.registry);
            if let Ok(run) = windows_registry::CURRENT_USER.options().read().write().open(&self.run) {
                let _ = run.remove_value("umbrify");
            }
        }
        for name in [OLD, STAGED, UNSTAGED, FAILED, THIRD_PARTY, EXE] {
            let file = self.program.join(name);
            if fs::remove_file(&file).is_err() && file.exists() {
                let _ = fs::rename(&file, trash.join(format!("{name}.{}", std::process::id())));
            }
        }
        let data = if all { self.data.clone() } else { self.data.join("cache") };
        let elsewhere = moved.into_iter().flat_map(|m| [m.join("songs"), m.join("pictures")]);
        let folders: Vec<_> = [data].into_iter().chain(elsewhere).collect();
        for folder in &folders {
            let _ = fs::remove_dir_all(folder);
        }
        // Only empty folders go. Whatever somebody else put there is not ours.
        for folder in moved.into_iter().chain([&*self.data, &self.program]) {
            let _ = fs::remove_dir(folder);
        }
        let kept = !all && self.data.exists();
        let program = (!kept).then(|| self.program.clone());
        [self.exe()].into_iter().chain(program).chain(folders).filter(|p| p.exists()).collect()
    }
}

/// The desktop of the user, which may have been moved to another folder. `None` when `roaming` is not where Windows keeps
/// the data of this user: then the program is only tried out.
pub fn desktop(roaming: &Path) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    if !roaming.starts_with(&home)
        || !roaming.ends_with(r"AppData\Roaming")
        || roaming.components().count() != home.components().count() + 2
    {
        return None;
    }
    #[cfg(windows)]
    {
        let folders = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
        let moved = windows_registry::CURRENT_USER.open(folders).and_then(|key| key.get_string("Desktop"));
        if let Ok(moved) = moved {
            let moved = match moved.strip_prefix("%USERPROFILE%") {
                Some(rest) => home.join(rest.trim_start_matches('\\')),
                None => PathBuf::from(moved),
            };
            if moved.is_dir() {
                return Some(moved);
            }
        }
    }
    Some(home.join("Desktop")).filter(|desktop| desktop.is_dir())
}

/// Puts `fresh` in the place of `exe`, which may be running. On failure the old program is back in its place.
pub fn replace(exe: &Path, fresh: &Path) -> io::Result<()> {
    let old = exe.with_file_name(OLD);
    let had = exe.exists();
    if had {
        let _ = fs::remove_file(&old);
        fs::rename(exe, &old)?;
    }
    fs::rename(fresh, exe).inspect_err(|_| {
        if had {
            let _ = fs::rename(&old, exe);
        }
    })
}

/// Takes back what [`replace`] did.
pub fn restore(exe: &Path) -> io::Result<()> {
    let (old, failed) = (exe.with_file_name(OLD), exe.with_file_name(FAILED));
    if !old.exists() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let _ = fs::remove_file(&failed);
    if exe.exists() {
        fs::rename(exe, &failed)?;
    }
    fs::rename(&old, exe).inspect_err(|_| drop(fs::rename(&failed, exe)))?;
    let _ = fs::remove_file(failed);
    Ok(())
}

/// After an update: what the new program contains. An update brings only the program. A copy without the file, such as an
/// AppImage, gets none.
pub fn renew_licenses(exe: &Path, licenses: &str) {
    let file = exe.with_file_name(THIRD_PARTY);
    if file.exists() {
        let _ = fs::write(file, licenses);
    }
}

/// Deletes what an update left behind. Only for a program that has come up: until then the old one may be needed.
/// Says whether everything is gone. The old program may still be about to end.
pub fn tidy(exe: &Path) -> bool {
    [OLD, FAILED].map(|name| exe.with_file_name(name)).iter().all(|f| fs::remove_file(f).is_ok() || !f.exists())
}

pub(crate) fn staged_beside(exe: &Path) -> PathBuf {
    exe.with_file_name(STAGED)
}

pub(crate) fn unstaged_beside(exe: &Path) -> PathBuf {
    exe.with_file_name(UNSTAGED)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir().join(format!("umbrify-setup-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(&at).unwrap();
            Self(at)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_name_and_the_folder_decide_what_a_copy_does() {
        let dir = Folder::new("kind");
        assert_eq!(Kind::of(&dir.0.join("umbrify-setup-1.0.exe")), Kind::Setup);
        assert_eq!(Kind::of(&dir.0.join("umbrify.exe")), Kind::Installed);
        fs::write(dir.0.join(PORTABLE), "").unwrap();
        assert_eq!(Kind::of(&dir.0.join("umbrify.exe")), Kind::Portable(dir.0.join("data")));
    }

    #[test]
    fn only_full_paths_are_places_to_install_to() {
        let good = std::env::temp_dir();
        for bad in ["", "relative", r"\no-drive"] {
            assert!(Target::below(bad.into(), good.clone()).is_none(), "{bad}");
            assert!(Target::below(good.clone(), bad.into()).is_none(), "{bad}");
        }
        assert_eq!(Target::below(good.clone(), good.clone()).unwrap().program, good.join("Programs").join("umbrify"));
    }

    #[cfg(windows)]
    #[test]
    fn removing_leaves_files_of_others_alone() {
        let dir = Folder::new("others");
        let target = Target {
            program: dir.0.join("program"),
            start_menu: dir.0.join("menu"),
            desktop: Some(dir.0.clone()),
            data: dir.0.join("program").join(DATA),
            registry: format!(r"Software\UmbrifyTest\{}-others", std::process::id()),
            run: format!(r"Software\UmbrifyTest\{}-others-run", std::process::id()),
        };
        let from = dir.0.join("umbrify-setup.exe");
        fs::write(&from, "one").unwrap();
        target.install(&from, "0.1.0", "old words", true).unwrap();
        fs::write(target.program.join("notes.txt"), "mine").unwrap();
        fs::write(target.start_menu.join("Other.lnk"), "mine").unwrap();
        assert_eq!(target.uninstall(&dir.0, true, None), std::slice::from_ref(&target.program));
        assert!(target.program.join("notes.txt").exists() && target.start_menu.join("Other.lnk").exists());
        assert!(!target.exe().exists());
    }

    #[cfg(windows)]
    #[test]
    fn the_desktop_gets_a_shortcut_once_and_only_from_a_real_installation() {
        let dir = Folder::new("desktop");
        assert!(desktop(&dir.0).is_none(), "another folder for the data: somebody only tries it");
        let target = Target {
            program: dir.0.join("program"),
            start_menu: dir.0.join("menu"),
            desktop: Some(dir.0.clone()),
            data: dir.0.join("program").join(DATA),
            registry: format!(r"Software\UmbrifyTest\{}-desktop", std::process::id()),
            run: format!(r"Software\UmbrifyTest\{}-desktop-run", std::process::id()),
        };
        let (from, link) = (dir.0.join("umbrify-setup.exe"), dir.0.join("umbrify.lnk"));
        fs::write(&from, "one").unwrap();
        assert!(target.on_desktop() && target.installed().is_none(), "new here");
        target.install(&from, "0.1.0", "", true).unwrap();
        assert!(link.exists() && target.on_desktop());
        fs::remove_file(&link).unwrap();
        assert!(!target.on_desktop(), "the user took it away");
        target.install(&from, "0.2.0", "", target.on_desktop()).unwrap();
        assert!(!link.exists());
        target.install(&from, "0.2.0", "", true).unwrap();
        assert!(link.exists(), "wanted again");
        target.install(&from, "0.2.0", "", false).unwrap();
        assert!(!link.exists(), "and not wanted any more");
        fs::write(&link, "").unwrap();
        target.uninstall(&dir.0, false, None);
        assert!(!link.exists());
    }

    #[test]
    fn a_failed_replacement_keeps_the_old_program() {
        let dir = Folder::new("replace");
        let exe = dir.0.join(EXE);
        fs::write(&exe, "1").unwrap();
        assert!(replace(&exe, &dir.0.join("missing")).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "1");
        fs::write(dir.0.join("new"), "2").unwrap();
        replace(&exe, &dir.0.join("new")).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "2");
        assert!(dir.0.join(OLD).exists());
        assert!(tidy(&exe));
        assert!(!dir.0.join(OLD).exists());
    }

    #[test]
    fn an_update_renews_the_licenses_only_where_they_lie_beside_the_program() {
        let dir = Folder::new("licenses");
        let (exe, file) = (dir.0.join(EXE), dir.0.join(THIRD_PARTY));
        renew_licenses(&exe, "new");
        assert!(!file.exists());
        fs::write(&file, "old").unwrap();
        renew_licenses(&exe, "new");
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    }

    #[test]
    fn a_replacement_can_be_taken_back_once() {
        let dir = Folder::new("restore");
        let exe = dir.0.join(EXE);
        fs::write(&exe, "1").unwrap();
        fs::write(dir.0.join("new"), "2").unwrap();
        replace(&exe, &dir.0.join("new")).unwrap();
        restore(&exe).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "1");
        assert!(restore(&exe).is_err(), "there is nothing older");
        assert_eq!(fs::read_to_string(&exe).unwrap(), "1");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn installing_twice_and_removing_leaves_nothing() {
        let dir = Folder::new("install");
        let target = Target {
            program: dir.0.join("program"),
            start_menu: dir.0.join("menu"),
            desktop: Some(dir.0.clone()),
            data: dir.0.join("program").join(DATA),
            registry: format!(r"Software\UmbrifyTest\{}", std::process::id()),
            run: format!(r"Software\UmbrifyTest\{}-run", std::process::id()),
        };
        let from = dir.0.join("umbrify-setup.exe");
        fs::write(&from, "one").unwrap();
        target.install(&from, "0.1.0", "old words", true).unwrap();
        fs::write(&from, "two").unwrap();
        assert_eq!(target.installed().as_deref(), Some("0.1.0"));
        let exe = target.install(&from, "0.2.0", "words", target.on_desktop()).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "two");
        assert_eq!(fs::read_to_string(target.program.join(THIRD_PARTY)).unwrap(), "words");
        assert!(target.shortcut().exists());
        let key = windows_registry::CURRENT_USER.open(&target.registry).unwrap();
        assert_eq!(key.get_string("DisplayVersion").unwrap(), "0.2.0");
        target.updated(&exe, "0.3.0");
        target.updated(&dir.0.join("portable.exe"), "0.4.0");
        assert_eq!(key.get_string("DisplayVersion").unwrap(), "0.3.0");
        assert!(key.get_string("UninstallString").unwrap().ends_with("umbrify.exe\" --uninstall"));
        assert!(key.get_string("QuietUninstallString").unwrap().ends_with("umbrify.exe\" --uninstall --quiet"));
        // Windows writes out a folder that was given by its short name.
        let (to, id) = crate::shortcut::read(&target.shortcut()).unwrap();
        assert_eq!((to.canonicalize().unwrap(), &*id), (exe.canonicalize().unwrap(), APP_ID));

        let run = windows_registry::CURRENT_USER.create(&target.run).unwrap();
        run.set_string("umbrify", "x").unwrap();
        assert!(target.uninstall(&dir.0, false, None).is_empty());
        assert!(run.get_string("umbrify").is_err());
        assert!(!target.program.exists() && !target.shortcut().exists());
        assert!(windows_registry::CURRENT_USER.open(&target.registry).is_err());
        let _ = windows_registry::CURRENT_USER.remove_tree(r"Software\UmbrifyTest");
    }

    /// What umbrify keeps in its folder, and songs in a place of the user's own.
    fn used(name: &str) -> (Folder, Target, PathBuf) {
        let dir = Folder::new(name);
        let mut target = Target::below(dir.0.join("local"), dir.0.join("roaming")).unwrap();
        target.registry = format!(r"Software\UmbrifyTest\{}-{name}", std::process::id());
        target.run = format!(r"Software\UmbrifyTest\{}-{name}-run", std::process::id());
        let moved = dir.0.join("music").join("umbrify");
        for (folder, file) in [
            (target.data.clone(), "settings.json"),
            (target.data.join("session"), "session.json"),
            (target.data.join("addons"), "mine.js"),
            (target.data.join("cache").join("songs"), "a.ogg"),
            (target.data.join("cache").join("pictures"), "b.img"),
            (target.data.join("cache").join("update"), "state.json"),
            (moved.join("songs"), "c.ogg"),
        ] {
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(file), "x").unwrap();
        }
        fs::write(target.exe(), "program").unwrap();
        fs::write(dir.0.join("music").join("holiday.mp3"), "mine").unwrap();
        (dir, target, moved)
    }

    #[test]
    fn whoever_says_no_keeps_settings_and_sign_in() {
        let (dir, target, moved) = used("keeps");
        assert_eq!(target.uninstall(&dir.0, false, Some(&moved)), Vec::<PathBuf>::new());
        assert!(!target.exe().exists() && !target.data.join("cache").exists() && !moved.exists());
        for file in ["settings.json", "session/session.json", "addons/mine.js"] {
            assert!(target.data.join(file).exists(), "{file}");
        }
        assert!(dir.0.join("music").join("holiday.mp3").exists());
    }

    #[test]
    fn whoever_says_yes_keeps_nothing() {
        let (dir, target, moved) = used("everything");
        assert_eq!(target.uninstall(&dir.0, true, Some(&moved)), Vec::<PathBuf>::new());
        assert!(!target.program.exists() && !moved.exists());
        assert!(dir.0.join("music").join("holiday.mp3").exists(), "that is not ours");
    }

    /// Somebody may have had a folder of this name, and chosen the one above it for the cache.
    #[test]
    fn a_folder_called_umbrify_that_was_there_before_loses_only_songs_and_pictures() {
        let (dir, target, moved) = used("before");
        fs::create_dir_all(moved.join("src")).unwrap();
        fs::write(moved.join("src").join("main.rs"), "mine").unwrap();
        fs::write(moved.join("notes.txt"), "mine").unwrap();
        assert_eq!(target.uninstall(&dir.0, true, Some(&moved)), Vec::<PathBuf>::new());
        assert!(!moved.join("songs").exists());
        assert!(moved.join("src").join("main.rs").exists() && moved.join("notes.txt").exists());
    }
}

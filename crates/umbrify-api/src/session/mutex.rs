//! Cross-process named mutex safe to hold across `.await` points on Windows.
//!
//! Win32 mutexes have thread affinity: `ReleaseMutex` must execute on the exact OS thread
//! that called `WaitForSingleObject`. To uphold that invariant under a multi-threaded Tokio
//! runtime, each acquisition runs on a short-lived dedicated OS thread that holds the mutex
//! until the returned [`NamedMutexGuard`] is dropped.

use crate::error::ApiError;
use std::time::Duration;

#[cfg(windows)]
pub(crate) struct NamedMutexGuard {
    release_tx: Option<std::sync::mpsc::Sender<()>>,
    owner_thread: Option<std::thread::JoinHandle<()>>,
    abandoned: bool,
}

#[cfg(windows)]
impl NamedMutexGuard {
    pub(crate) fn was_abandoned(&self) -> bool {
        self.abandoned
    }
}

#[cfg(windows)]
impl Drop for NamedMutexGuard {
    fn drop(&mut self) {
        self.release_tx.take();
        if let Some(handle) = self.owner_thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(windows)]
pub(crate) async fn acquire_named_mutex(name: String, timeout: Duration) -> Result<NamedMutexGuard, ApiError> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject, INFINITE};

    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<bool, ApiError>>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();

    let thread = std::thread::Builder::new()
        .name("umbrify-session-lock".into())
        .spawn(move || {
            let wide: Vec<u16> = OsStr::new(&name).encode_wide().chain(std::iter::once(0)).collect();
            let handle = unsafe { CreateMutexW(null(), 0, wide.as_ptr()) };
            if handle.is_null() {
                let err = std::io::Error::last_os_error();
                let _ = ready_tx.send(Err(ApiError::SessionLock(format!("CreateMutexW failed: {err}"))));
                return;
            }

            let wait_ms: u32 = timeout.as_millis().try_into().unwrap_or(INFINITE.saturating_sub(1));
            let wait_rc = unsafe { WaitForSingleObject(handle, wait_ms) };
            let abandoned = match wait_rc {
                rc if rc == WAIT_OBJECT_0 => false,
                rc if rc == WAIT_ABANDONED => true,
                rc if rc == WAIT_TIMEOUT => {
                    unsafe { CloseHandle(handle) };
                    let _ = ready_tx.send(Err(ApiError::SessionLock(format!(
                        "timed out after {}ms waiting for mutex",
                        timeout.as_millis()
                    ))));
                    return;
                }
                rc if rc == WAIT_FAILED => {
                    let err = std::io::Error::last_os_error();
                    unsafe { CloseHandle(handle) };
                    let _ = ready_tx.send(Err(ApiError::SessionLock(format!("WaitForSingleObject failed: {err}"))));
                    return;
                }
                other => {
                    unsafe { CloseHandle(handle) };
                    let _ = ready_tx
                        .send(Err(ApiError::SessionLock(format!("unexpected WaitForSingleObject result: {other}"))));
                    return;
                }
            };

            if ready_tx.send(Ok(abandoned)).is_ok() {
                // Hold the Win32 mutex on this thread until the guard drops.
                let _ = release_rx.recv();
            }

            unsafe {
                ReleaseMutex(handle);
                CloseHandle(handle);
            }
        })
        .map_err(|e| ApiError::SessionLock(format!("failed to spawn mutex thread: {e}")))?;

    match ready_rx.await {
        Ok(Ok(abandoned)) => {
            Ok(NamedMutexGuard { release_tx: Some(release_tx), owner_thread: Some(thread), abandoned })
        }
        Ok(Err(err)) => {
            let _ = thread.join();
            Err(err)
        }
        Err(_) => {
            let _ = thread.join();
            Err(ApiError::SessionLock("mutex owner thread terminated unexpectedly".into()))
        }
    }
}

#[cfg(unix)]
pub(crate) struct NamedMutexGuard {
    file: std::fs::File,
}

#[cfg(unix)]
impl NamedMutexGuard {
    pub(crate) fn was_abandoned(&self) -> bool {
        false
    }
}

#[cfg(unix)]
impl Drop for NamedMutexGuard {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        // SAFETY: `self.file` is an open file descriptor owned by this guard.
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

/// A folder for locks and sockets that only this user can enter. Without `XDG_RUNTIME_DIR` it is one of our own in the
/// shared temporary folder, where anybody else could have put something under our names before.
#[cfg(unix)]
pub fn private_runtime_dir() -> std::io::Result<std::path::PathBuf> {
    let given = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = given.filter(|dir| dir.is_absolute() && dir.is_dir()) {
        return Ok(dir);
    }
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::geteuid() };
    let dir = std::env::temp_dir().join(format!("umbrify-{uid}"));
    own_folder(&dir, uid)?;
    Ok(dir)
}

/// Makes `dir`, or takes it when it is a real folder of `uid` that is closed to all others.
#[cfg(unix)]
fn own_folder(dir: &std::path::Path, uid: u32) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let found = std::fs::symlink_metadata(dir)?;
    if !found.is_dir() || found.uid() != uid || found.mode() & 0o077 != 0 {
        return Err(Error::new(ErrorKind::PermissionDenied, format!("{} is not private", dir.display())));
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) async fn acquire_named_mutex(name: String, timeout: Duration) -> Result<NamedMutexGuard, ApiError> {
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    use std::time::Instant;

    let sanitized: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let dir =
        private_runtime_dir().map_err(|e| ApiError::SessionLock(format!("no private folder for the lock: {e}")))?;
    let uid = unsafe { libc::geteuid() };
    let lock_path = dir.join(format!("{sanitized}_{uid}.lock"));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&lock_path)
        .map_err(|e| ApiError::SessionLock(format!("lock file {} open error: {e}", lock_path.display())))?;

    let deadline = Instant::now() + timeout;
    loop {
        // SAFETY: `file` is an open file descriptor; LOCK_EX | LOCK_NB is non-blocking and releases on crash.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc == 0 {
            return Ok(NamedMutexGuard { file });
        }
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::WouldBlock || err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            if Instant::now() >= deadline {
                return Err(ApiError::SessionLock(format!("timed out waiting for lock file {}", lock_path.display())));
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        } else {
            return Err(ApiError::SessionLock(format!("flock error on {}: {err}", lock_path.display())));
        }
    }
}

#[cfg(not(any(windows, unix)))]
pub(crate) struct NamedMutexGuard {
    lock_path: std::path::PathBuf,
}

#[cfg(not(any(windows, unix)))]
impl NamedMutexGuard {
    pub(crate) fn was_abandoned(&self) -> bool {
        false
    }
}

#[cfg(not(any(windows, unix)))]
impl Drop for NamedMutexGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.lock_path);
    }
}

#[cfg(not(any(windows, unix)))]
pub(crate) async fn acquire_named_mutex(name: String, timeout: Duration) -> Result<NamedMutexGuard, ApiError> {
    use std::fs::OpenOptions;
    use std::time::Instant;

    let sanitized: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let lock_path = std::env::temp_dir().join(format!("{sanitized}.lock"));
    let deadline = Instant::now() + timeout;
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&lock_path) {
            Ok(_) => return Ok(NamedMutexGuard { lock_path }),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if Instant::now() >= deadline {
                    return Err(ApiError::SessionLock(format!(
                        "timed out waiting for lock file {}",
                        lock_path.display()
                    )));
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Err(e) => return Err(ApiError::SessionLock(format!("lock file error: {e}"))),
        }
    }
}

#[cfg(all(test, unix))]
mod private_folder {
    use super::own_folder;
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

    #[test]
    fn only_a_closed_folder_of_this_user_is_taken() {
        let base = std::env::temp_dir().join(format!("umbrify-folder-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        // SAFETY: `geteuid` has no preconditions and cannot fail.
        let uid = unsafe { libc::geteuid() };
        let dir = base.join("own");
        own_folder(&dir, uid).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        own_folder(&dir, uid).unwrap();
        assert!(own_folder(&dir, uid + 1).is_err(), "of somebody else");
        symlink(&dir, base.join("link")).unwrap();
        assert!(own_folder(&base.join("link"), uid).is_err(), "a link leads anywhere");
        std::fs::write(base.join("file"), "").unwrap();
        assert!(own_folder(&base.join("file"), uid).is_err());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(own_folder(&dir, uid).is_err(), "open to others");
        std::fs::remove_dir_all(&base).unwrap();
    }
}

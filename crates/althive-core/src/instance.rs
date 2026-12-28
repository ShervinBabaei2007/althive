//! Windows-only helper that lets several Roblox clients run at the same time.
//!
//! Reserves the two session-local names Roblox uses as its singleton lock,
//! `ROBLOX_singletonMutex` and `ROBLOX_singletonEvent`, as mutexes. Roblox then
//! cannot create its event that asks the running client to close, so each
//! client starts normally. `RobloxCookies.dat` stays locked to avoid error 773.

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::OsStr;
    use std::fs::{File, OpenOptions};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    use crate::CoreError;

    /// Names Roblox checks to decide whether another client may run.
    /// The event name is held as a mutex on purpose: one object name can have
    /// only one type, so Roblox fails to open it as an event and starts a new
    /// client instead of closing the running one.
    const SINGLETON_NAMES: [&str; 2] = ["ROBLOX_singletonMutex", "ROBLOX_singletonEvent"];

    /// Holds the reserved names and cookie-file lock for as long as it is alive.
    pub struct MultiInstanceGuard {
        handles: Vec<HANDLE>,
        _cookies_lock: Option<File>,
    }

    // The handles are only stored and closed on drop; they are not thread-owned.
    unsafe impl Send for MultiInstanceGuard {}
    unsafe impl Sync for MultiInstanceGuard {}

    impl MultiInstanceGuard {
        /// Reserves both singleton names; fails while Roblox holds either name as an event.
        pub fn acquire() -> Result<Self, CoreError> {
            let mut handles = Vec::with_capacity(SINGLETON_NAMES.len());
            for name in SINGLETON_NAMES {
                match reserve_name_as_mutex(name) {
                    Some(handle) => handles.push(handle),
                    None => {
                        for handle in handles {
                            // SAFETY: each handle came from CreateMutexW and is closed once.
                            unsafe { CloseHandle(handle) };
                        }
                        return Err(CoreError::Unsupported(
                            "Roblox is already running, or another multi-instance tool holds the lock. Close all Roblox windows and try again."
                                .into(),
                        ));
                    }
                }
            }
            Ok(Self {
                handles,
                _cookies_lock: lock_cookie_file(),
            })
        }
    }

    impl Drop for MultiInstanceGuard {
        fn drop(&mut self) {
            for handle in self.handles.drain(..) {
                // SAFETY: each handle came from CreateMutexW and is closed once.
                unsafe { CloseHandle(handle) };
            }
        }
    }

    /// Creates or opens a mutex with this name and keeps the handle open.
    /// Returns `None` when the name already belongs to a non-mutex object (Roblox's event).
    fn reserve_name_as_mutex(name: &str) -> Option<HANDLE> {
        let wide: Vec<u16> = OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // Not owned by a thread: only the name needs to exist while the handle is open.
        // SAFETY: `wide` is a valid, null-terminated UTF-16 string.
        let handle = unsafe { CreateMutexW(ptr::null(), 0, wide.as_ptr()) };
        if handle.is_null() {
            None
        } else {
            Some(handle)
        }
    }

    /// Keeps Roblox from writing its cookie cache so clients do not collide (error 773).
    fn lock_cookie_file() -> Option<File> {
        let local_app_data = std::env::var_os("LOCALAPPDATA")?;
        let path = PathBuf::from(local_app_data)
            .join("Roblox")
            .join("LocalStorage")
            .join("RobloxCookies.dat");
        OpenOptions::new().read(true).share_mode(0).open(path).ok()
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use crate::CoreError;

    /// Placeholder so the guard type exists on non-Windows targets.
    pub struct MultiInstanceGuard;

    impl MultiInstanceGuard {
        /// Multiple instances rely on Windows named objects, so other platforms reject it.
        pub fn acquire() -> Result<Self, CoreError> {
            Err(CoreError::Unsupported(
                "Multiple Roblox instances are only supported on Windows".into(),
            ))
        }
    }
}

pub use platform::MultiInstanceGuard;

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::MultiInstanceGuard;
    use crate::CoreError;

    #[test]
    fn multi_instance_is_windows_only() {
        assert!(matches!(
            MultiInstanceGuard::acquire(),
            Err(CoreError::Unsupported(_))
        ));
    }
}

//! Windows-only helper that lets several Roblox clients run at the same time.
//!
//! Uses the same method as MultipleRobloxInstances: hold the named
//! `ROBLOX_singletonMutex` so Roblox does not block later clients, and keep
//! `RobloxCookies.dat` locked to avoid Roblox error 773 during teleports.

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::OsStr;
    use std::fs::{File, OpenOptions};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex};

    use crate::CoreError;

    const SINGLETON_MUTEX: &str = "ROBLOX_singletonMutex";

    /// Holds the mutex and cookie-file lock for as long as it is alive.
    pub struct MultiInstanceGuard {
        mutex: HANDLE,
        _cookies_lock: Option<File>,
    }

    // The handle is only used to release the mutex when the guard is dropped.
    unsafe impl Send for MultiInstanceGuard {}
    unsafe impl Sync for MultiInstanceGuard {}

    impl MultiInstanceGuard {
        /// Acquires the Roblox singleton mutex; fails while Roblox or another tool holds it.
        pub fn acquire() -> Result<Self, CoreError> {
            let name: Vec<u16> = OsStr::new(SINGLETON_MUTEX)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: `name` is a valid, null-terminated UTF-16 string.
            let mutex = unsafe { CreateMutexW(ptr::null(), 1, name.as_ptr()) };
            if mutex.is_null() {
                return Err(CoreError::Unsupported(
                    "Could not create the Roblox instance lock".into(),
                ));
            }
            // SAFETY: read right after CreateMutexW, as the Win32 contract requires.
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                unsafe { CloseHandle(mutex) };
                return Err(CoreError::Unsupported(
                    "Roblox or another multi-instance tool is already running. Close all Roblox windows and try again."
                        .into(),
                ));
            }
            Ok(Self {
                mutex,
                _cookies_lock: lock_cookie_file(),
            })
        }
    }

    impl Drop for MultiInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.mutex);
                CloseHandle(self.mutex);
            }
        }
    }

    /// Keeps Roblox from writing its cookie cache so clients do not collide (error 773).
    fn lock_cookie_file() -> Option<File> {
        let local_app_data = std::env::var_os("LOCALAPPDATA")?;
        let path = PathBuf::from(local_app_data)
            .join("Roblox")
            .join("LocalStorage")
            .join("RobloxCookies.dat");
        OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(path)
            .ok()
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use crate::CoreError;

    /// Placeholder so the guard type exists on non-Windows targets.
    pub struct MultiInstanceGuard;

    impl MultiInstanceGuard {
        /// Multiple instances rely on a Windows named mutex, so other platforms reject it.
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

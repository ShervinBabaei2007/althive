//! Keyboard-triggered auto clicker that clicks without changing the active window.
//!
//! The hotkey works system-wide on Windows so it keeps clicking while a Roblox
//! window has focus. Clicks go to the center of each visible Roblox window, a
//! chosen point inside each window, the screen center, or a fixed screen point,
//! and never call `SetForegroundWindow`, so windows do not jump in front of each
//! other. An optional timer stops clicking by itself.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::shortcut::{self, ShortcutScope};

pub const HOTKEY_LABEL: &str = "Ctrl+Alt+C";
pub const DEFAULT_INTERVAL_MS: u32 = 1;
pub const MIN_INTERVAL_MS: u32 = 1;
pub const MAX_INTERVAL_MS: u32 = 5_000;
/// Highest accepted screen-point coordinate in pixels; the platform clamps it to the screen.
pub const MAX_SCREEN_POINT: u32 = 16_384;
/// Longest auto-stop timer, in seconds; 0 means no timer.
pub const MAX_DURATION_SECONDS: u32 = 3_600;
pub const DEFAULT_POINT_PERCENT: u32 = 50;

/// Where each click goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutoClickerTarget {
    /// Center of every visible Roblox window; falls back to the screen center.
    #[default]
    RobloxWindows,
    /// Center of the primary screen.
    ScreenCenter,
    /// A chosen point inside every visible Roblox window, in percent of its size.
    RobloxWindowsPoint,
    /// A fixed point on the primary screen, in pixels.
    ScreenPoint,
}

impl AutoClickerTarget {
    /// True when `point_x` and `point_y` are percentages of a window instead of pixels.
    pub fn uses_window_percent(self) -> bool {
        matches!(self, Self::RobloxWindowsPoint)
    }

    /// Largest accepted coordinate for this target; `None` when points are unused.
    pub fn point_limit(self) -> Option<u32> {
        match self {
            Self::RobloxWindowsPoint => Some(100),
            Self::ScreenPoint => Some(MAX_SCREEN_POINT),
            Self::RobloxWindows | Self::ScreenCenter => None,
        }
    }
}

pub fn clamp_point(target: AutoClickerTarget, point: u32) -> u32 {
    let limit = target.point_limit().unwrap_or(MAX_SCREEN_POINT);
    point.min(limit)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoClickerStatus {
    pub running: bool,
    pub available: bool,
    pub hotkey: String,
    pub hotkey_registered: bool,
    pub interval_ms: u32,
    pub target: AutoClickerTarget,
    pub point_x: u32,
    pub point_y: u32,
    pub duration_seconds: u32,
    /// Milliseconds left before the auto-stop timer fires; `None` when no timer is set.
    pub remaining_ms: Option<u64>,
}

pub fn clamp_interval(interval_ms: u32) -> u32 {
    interval_ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS)
}

pub fn clamp_duration(duration_seconds: u32) -> u32 {
    duration_seconds.min(MAX_DURATION_SECONDS)
}

pub fn is_supported() -> bool {
    cfg!(target_os = "windows")
}

struct Inner {
    running: AtomicBool,
    generation: AtomicU64,
    interval_ms: AtomicU64,
    target: Mutex<AutoClickerTarget>,
    point_x: AtomicU64,
    point_y: AtomicU64,
    duration_seconds: AtomicU64,
    deadline: Mutex<Option<Instant>>,
    hotkey_registered: AtomicBool,
    hotkey: Mutex<String>,
    hotkey_thread: Mutex<Option<platform::HotkeyThread>>,
    hotkey_shutdown: AtomicBool,
}

/// Shared handle to the auto clicker; clones refer to the same clicker.
#[derive(Clone)]
pub struct AutoClicker {
    inner: Arc<Inner>,
}

impl Default for AutoClicker {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoClicker {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                running: AtomicBool::new(false),
                generation: AtomicU64::new(0),
                interval_ms: AtomicU64::new(u64::from(DEFAULT_INTERVAL_MS)),
                target: Mutex::new(AutoClickerTarget::default()),
                point_x: AtomicU64::new(u64::from(DEFAULT_POINT_PERCENT)),
                point_y: AtomicU64::new(u64::from(DEFAULT_POINT_PERCENT)),
                duration_seconds: AtomicU64::new(0),
                deadline: Mutex::new(None),
                hotkey_registered: AtomicBool::new(false),
                hotkey: Mutex::new(HOTKEY_LABEL.to_string()),
                hotkey_thread: Mutex::new(None),
                hotkey_shutdown: AtomicBool::new(false),
            }),
        }
    }

    pub fn status(&self) -> AutoClickerStatus {
        let target = self
            .inner
            .target
            .lock()
            .map(|guard| *guard)
            .unwrap_or_default();
        AutoClickerStatus {
            running: self.is_running(),
            available: is_supported(),
            hotkey: self.hotkey(),
            hotkey_registered: self.inner.hotkey_registered.load(Ordering::Relaxed),
            interval_ms: self.interval_ms(),
            target,
            point_x: self.inner.point_x.load(Ordering::Relaxed) as u32,
            point_y: self.inner.point_y.load(Ordering::Relaxed) as u32,
            duration_seconds: self.inner.duration_seconds.load(Ordering::Relaxed) as u32,
            remaining_ms: self.remaining_ms(),
        }
    }

    pub fn hotkey(&self) -> String {
        self.inner
            .hotkey
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| HOTKEY_LABEL.to_string())
    }

    pub fn is_running(&self) -> bool {
        self.inner.running.load(Ordering::Relaxed)
    }

    pub fn interval_ms(&self) -> u32 {
        self.inner.interval_ms.load(Ordering::Relaxed) as u32
    }

    fn remaining_ms(&self) -> Option<u64> {
        if !self.is_running() {
            return None;
        }
        let deadline = self.inner.deadline.lock().ok().and_then(|guard| *guard)?;
        Some(
            deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as u64,
        )
    }

    /// Registers the system-wide toggle hotkey once; safe to call at startup.
    pub fn install_hotkey(&self) {
        if !is_supported() {
            return;
        }
        let Ok(mut slot) = self.inner.hotkey_thread.lock() else {
            return;
        };
        if slot.is_some() {
            return;
        }
        let combo = self.hotkey();
        let (registered, thread) = platform::spawn_hotkey_listener(Arc::clone(&self.inner), &combo);
        self.inner
            .hotkey_registered
            .store(registered, Ordering::SeqCst);
        *slot = thread;
    }

    /// Changes the global toggle hotkey and re-registers it with the system.
    pub fn set_hotkey(&self, combo: &str) -> Result<AutoClickerStatus, CoreError> {
        let normalized = shortcut::normalize(combo, ShortcutScope::Global)?;
        let changed = {
            let mut current = self.inner.hotkey.lock().map_err(|_| {
                CoreError::Storage("The auto clicker settings are unavailable".into())
            })?;
            if *current == normalized {
                false
            } else {
                *current = normalized.clone();
                true
            }
        };
        if !changed {
            return Ok(self.status());
        }
        self.stop_hotkey_thread();
        if is_supported() {
            let (registered, thread) =
                platform::spawn_hotkey_listener(Arc::clone(&self.inner), &normalized);
            self.inner
                .hotkey_registered
                .store(registered, Ordering::SeqCst);
            match self.inner.hotkey_thread.lock() {
                Ok(mut slot) => *slot = thread,
                Err(_) => {
                    if let Some(thread) = thread {
                        thread.stop();
                    }
                }
            }
        }
        Ok(self.status())
    }

    fn stop_hotkey_thread(&self) {
        self.inner.hotkey_shutdown.store(true, Ordering::SeqCst);
        let taken = self
            .inner
            .hotkey_thread
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        if let Some(thread) = taken {
            thread.stop();
        }
        self.inner.hotkey_registered.store(false, Ordering::SeqCst);
    }

    /// Starts or stops clicking, keeping the configured interval, target, and timer.
    pub fn set_running(&self, enabled: bool) -> Result<AutoClickerStatus, CoreError> {
        if enabled {
            self.start()?;
        } else {
            self.stop();
        }
        Ok(self.status())
    }

    /// Toggles the clicker; used by the global hotkey.
    pub fn toggle(&self) -> Result<AutoClickerStatus, CoreError> {
        self.set_running(!self.is_running())
    }

    pub fn configure(
        &self,
        interval_ms: u32,
        target: AutoClickerTarget,
        point_x: u32,
        point_y: u32,
        duration_seconds: u32,
    ) -> Result<AutoClickerStatus, CoreError> {
        self.inner
            .interval_ms
            .store(u64::from(clamp_interval(interval_ms)), Ordering::Relaxed);
        if let Ok(mut guard) = self.inner.target.lock() {
            *guard = target;
        }
        self.inner
            .point_x
            .store(u64::from(clamp_point(target, point_x)), Ordering::Relaxed);
        self.inner
            .point_y
            .store(u64::from(clamp_point(target, point_y)), Ordering::Relaxed);
        self.inner.duration_seconds.store(
            u64::from(clamp_duration(duration_seconds)),
            Ordering::Relaxed,
        );
        Ok(self.status())
    }

    fn start(&self) -> Result<(), CoreError> {
        if !is_supported() {
            return Err(CoreError::Unsupported(
                "The auto clicker is only supported on Windows".into(),
            ));
        }
        if self.inner.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let duration = self.inner.duration_seconds.load(Ordering::Relaxed);
        let deadline = if duration == 0 {
            None
        } else {
            Some(Instant::now() + Duration::from_secs(duration))
        };
        if let Ok(mut guard) = self.inner.deadline.lock() {
            *guard = deadline;
        }
        let inner = Arc::clone(&self.inner);
        thread::Builder::new()
            .name("althive-autoclicker".into())
            .spawn(move || run_click_loop(inner, generation))
            .map(|_| ())
            .map_err(|_| {
                self.inner.running.store(false, Ordering::SeqCst);
                if let Ok(mut guard) = self.inner.deadline.lock() {
                    *guard = None;
                }
                CoreError::Storage("Could not start the auto clicker".into())
            })
    }

    fn stop(&self) {
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        self.inner.running.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.inner.deadline.lock() {
            *guard = None;
        }
    }
}

/// How often the click points are re-read from open windows.
const TARGET_REFRESH: Duration = Duration::from_millis(250);
/// Longest sleep slice so a stop or a new setting applies quickly at any interval.
const STOP_CHECK_SLICE: Duration = Duration::from_millis(25);

fn run_click_loop(inner: Arc<Inner>, generation: u64) {
    let _timer = platform::TimerGuard::new();
    let mut points: Vec<(i32, i32)> = Vec::new();
    let mut refresh_at = Instant::now();
    let mut next_click = Instant::now();
    loop {
        if !inner.running.load(Ordering::Relaxed)
            || inner.generation.load(Ordering::Relaxed) != generation
        {
            break;
        }
        let deadline = inner.deadline.lock().ok().and_then(|guard| *guard);
        let now = Instant::now();
        if let Some(deadline) = deadline {
            if now >= deadline {
                // Only stop if no new start or stop changed the generation meanwhile.
                if inner
                    .generation
                    .compare_exchange(
                        generation,
                        generation.wrapping_add(1),
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
                {
                    inner.running.store(false, Ordering::SeqCst);
                    if let Ok(mut guard) = inner.deadline.lock() {
                        *guard = None;
                    }
                }
                break;
            }
        }
        // Window scans are slow, so the points are cached and refreshed a few times a second.
        if now >= refresh_at {
            let target = inner.target.lock().map(|guard| *guard).unwrap_or_default();
            let point_x = inner.point_x.load(Ordering::Relaxed) as u32;
            let point_y = inner.point_y.load(Ordering::Relaxed) as u32;
            points = platform::resolve_points(target, point_x, point_y);
            refresh_at = now + TARGET_REFRESH;
        }
        if !points.is_empty() {
            platform::click_points(&points);
        }
        let interval = Duration::from_millis(u64::from(clamp_interval(
            inner.interval_ms.load(Ordering::Relaxed) as u32,
        )));
        // Fixed schedule keeps the click rate steady even when a click takes time.
        next_click += interval;
        let mut wake_at = next_click;
        if let Some(deadline) = deadline {
            wake_at = wake_at.min(deadline);
        }
        loop {
            let now = Instant::now();
            if now >= wake_at {
                break;
            }
            thread::sleep((wake_at - now).min(STOP_CHECK_SLICE));
            if !inner.running.load(Ordering::Relaxed)
                || inner.generation.load(Ordering::Relaxed) != generation
            {
                return;
            }
        }
        let now = Instant::now();
        if next_click < now {
            // The machine could not keep up; continue at full speed without a burst.
            next_click = now;
        }
    }
}

/// Center of a rectangle, used to aim clicks at window or screen centers.
pub fn rect_center(left: i32, top: i32, right: i32, bottom: i32) -> Option<(i32, i32)> {
    if right <= left || bottom <= top {
        return None;
    }
    Some((
        left.saturating_add((right - left) / 2),
        top.saturating_add((bottom - top) / 2),
    ))
}

/// Point inside a rectangle at the given percentages of its width and height.
/// A value of 100 stops on the last pixel inside the rectangle.
pub fn rect_point(
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    percent_x: u32,
    percent_y: u32,
) -> Option<(i32, i32)> {
    if right <= left || bottom <= top {
        return None;
    }
    let width = i64::from(right) - i64::from(left);
    let height = i64::from(bottom) - i64::from(top);
    let offset_x = width * i64::from(percent_x.min(100)) / 100;
    let offset_y = height * i64::from(percent_y.min(100)) / 100;
    let x = (i64::from(left) + offset_x).min(i64::from(right) - 1);
    let y = (i64::from(top) + offset_y).min(i64::from(bottom) - 1);
    Some((x as i32, y as i32))
}

/// Clamps a screen point to the visible screen area.
pub fn clamp_screen_point(x: u32, y: u32, width: i32, height: i32) -> (i32, i32) {
    let max_x = width.saturating_sub(1).max(0);
    let max_y = height.saturating_sub(1).max(0);
    let clamped_x = i32::try_from(x).unwrap_or(i32::MAX).clamp(0, max_x);
    let clamped_y = i32::try_from(y).unwrap_or(i32::MAX).clamp(0, max_y);
    (clamped_x, clamped_y)
}

#[cfg(target_os = "windows")]
mod platform {
    use std::collections::HashSet;
    use std::ptr;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::thread;

    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        mouse_event, RegisterHotKey, UnregisterHotKey, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetCursorPos, GetSystemMetrics, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, PeekMessageW, SetCursorPos, MSG, PM_REMOVE,
        SM_CXSCREEN, SM_CYSCREEN, WM_HOTKEY,
    };

    use super::{clamp_screen_point, rect_center, rect_point, AutoClickerTarget};
    use crate::process;

    const HOTKEY_ID: i32 = 0x4148;

    pub struct HotkeyThread {
        handle: thread::JoinHandle<()>,
    }

    impl HotkeyThread {
        pub fn stop(self) {
            let _ = self.handle.join();
        }
    }

    pub fn spawn_hotkey_listener(
        inner: Arc<crate::autoclicker::Inner>,
        combo: &str,
    ) -> (bool, Option<HotkeyThread>) {
        let Ok(hotkey) = crate::shortcut::parse_global(combo) else {
            return (false, None);
        };
        inner.hotkey_shutdown.store(false, Ordering::SeqCst);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
        let spawned = thread::Builder::new()
            .name("althive-autoclicker-hotkey".into())
            .spawn(move || {
                let modifiers = hotkey.win32_modifiers();
                // SAFETY: a null window handle registers a thread-wide hotkey.
                let ok =
                    unsafe { RegisterHotKey(ptr::null_mut(), HOTKEY_ID, modifiers, hotkey.vk) };
                let registered = ok != 0;
                inner.hotkey_registered.store(registered, Ordering::SeqCst);
                let _ = ready_tx.send(registered);
                if !registered {
                    return;
                }
                // Poll the queue so a hotkey change can stop this thread cleanly.
                while !inner.hotkey_shutdown.load(Ordering::SeqCst) {
                    let mut message: MSG = unsafe { std::mem::zeroed() };
                    // SAFETY: `message` is a valid output buffer.
                    let has_message = unsafe {
                        PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0
                    };
                    if has_message && message.message == WM_HOTKEY {
                        let clicker = crate::autoclicker::AutoClicker {
                            inner: Arc::clone(&inner),
                        };
                        let _ = clicker.toggle();
                    } else {
                        thread::sleep(std::time::Duration::from_millis(20));
                    }
                }
                // SAFETY: releases the thread-wide hotkey before exit.
                unsafe {
                    UnregisterHotKey(ptr::null_mut(), HOTKEY_ID);
                }
            });
        match spawned {
            Ok(handle) => {
                let registered = ready_rx
                    .recv_timeout(std::time::Duration::from_millis(500))
                    .unwrap_or(false);
                (registered, Some(HotkeyThread { handle }))
            }
            Err(_) => (false, None),
        }
    }

    /// Raises the Windows timer resolution to 1 ms while the clicker runs.
    pub struct TimerGuard;

    impl TimerGuard {
        pub fn new() -> Self {
            // SAFETY: the matching timeEndPeriod runs when the guard is dropped.
            unsafe {
                timeBeginPeriod(1);
            }
            Self
        }
    }

    impl Drop for TimerGuard {
        fn drop(&mut self) {
            // SAFETY: matches the timeBeginPeriod call in new().
            unsafe {
                timeEndPeriod(1);
            }
        }
    }

    pub fn resolve_points(
        target: AutoClickerTarget,
        point_x: u32,
        point_y: u32,
    ) -> Vec<(i32, i32)> {
        match target {
            AutoClickerTarget::ScreenCenter => vec![screen_center()],
            AutoClickerTarget::ScreenPoint => vec![clamp_screen_point(
                point_x,
                point_y,
                screen_width(),
                screen_height(),
            )],
            AutoClickerTarget::RobloxWindows => {
                let points: Vec<(i32, i32)> = roblox_window_rects()
                    .into_iter()
                    .filter_map(|rect| rect_center(rect.0, rect.1, rect.2, rect.3))
                    .collect();
                if points.is_empty() {
                    vec![screen_center()]
                } else {
                    points
                }
            }
            AutoClickerTarget::RobloxWindowsPoint => {
                let points: Vec<(i32, i32)> = roblox_window_rects()
                    .into_iter()
                    .filter_map(|rect| rect_point(rect.0, rect.1, rect.2, rect.3, point_x, point_y))
                    .collect();
                if points.is_empty() {
                    vec![screen_center()]
                } else {
                    points
                }
            }
        }
    }

    pub fn click_points(points: &[(i32, i32)]) {
        let mut previous = POINT { x: 0, y: 0 };
        // SAFETY: `previous` is a valid output buffer.
        let had_position = unsafe { GetCursorPos(&mut previous) } != 0;
        for &(x, y) in points {
            // Move the pointer only for the click and restore it afterwards.
            // No window is focused or raised.
            unsafe {
                SetCursorPos(x, y);
                mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            }
        }
        if had_position {
            unsafe {
                SetCursorPos(previous.x, previous.y);
            }
        }
    }

    fn screen_width() -> i32 {
        unsafe { GetSystemMetrics(SM_CXSCREEN) }
    }

    fn screen_height() -> i32 {
        unsafe { GetSystemMetrics(SM_CYSCREEN) }
    }

    fn screen_center() -> (i32, i32) {
        (screen_width() / 2, screen_height() / 2)
    }

    fn roblox_window_rects() -> Vec<(i32, i32, i32, i32)> {
        struct Collector {
            client_pids: HashSet<u32>,
            rects: Vec<(i32, i32, i32, i32)>,
        }

        // SAFETY: the callback receives a valid pointer for its whole lifetime.
        unsafe extern "system" fn collect(hwnd: HWND, lparam: isize) -> i32 {
            let collector = &mut *(lparam as *mut Collector);
            if unsafe { IsWindowVisible(hwnd) } == 0 {
                return 1;
            }
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            let mut title_buffer = [0u16; 256];
            let length = unsafe {
                GetWindowTextW(hwnd, title_buffer.as_mut_ptr(), title_buffer.len() as i32)
            };
            if length <= 0 {
                return 1;
            }
            let title: String =
                String::from_utf16_lossy(&title_buffer[..length as usize]).to_lowercase();
            let is_roblox = collector.client_pids.contains(&pid)
                || title.contains("roblox")
                || title.starts_with("sober")
                || title.starts_with("vinegar");
            if !is_roblox {
                return 1;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
                collector
                    .rects
                    .push((rect.left, rect.top, rect.right, rect.bottom));
            }
            1
        }

        let client_pids: HashSet<u32> = process::scan_clients()
            .into_iter()
            .map(|client| client.pid)
            .collect();
        let mut collector = Collector {
            client_pids,
            rects: Vec::new(),
        };
        // SAFETY: the collector outlives this synchronous enumeration.
        unsafe {
            EnumWindows(Some(collect), (&mut collector as *mut Collector) as isize);
        }
        collector.rects
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use std::sync::Arc;

    use super::AutoClickerTarget;

    pub struct HotkeyThread;

    impl HotkeyThread {
        pub fn stop(self) {}
    }

    pub fn spawn_hotkey_listener(
        _inner: Arc<crate::autoclicker::Inner>,
        _combo: &str,
    ) -> (bool, Option<HotkeyThread>) {
        (false, None)
    }

    pub struct TimerGuard;

    impl TimerGuard {
        pub fn new() -> Self {
            Self
        }
    }

    pub fn resolve_points(
        _target: AutoClickerTarget,
        _point_x: u32,
        _point_y: u32,
    ) -> Vec<(i32, i32)> {
        Vec::new()
    }

    pub fn click_points(_points: &[(i32, i32)]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_clamped_to_a_safe_range() {
        assert_eq!(MIN_INTERVAL_MS, 1);
        assert_eq!(DEFAULT_INTERVAL_MS, 1);
        assert_eq!(clamp_interval(0), MIN_INTERVAL_MS);
        assert_eq!(clamp_interval(1), 1);
        assert_eq!(clamp_interval(5), 5);
        assert_eq!(clamp_interval(250), 250);
        assert_eq!(clamp_interval(999_999), MAX_INTERVAL_MS);
    }

    #[test]
    fn duration_is_clamped_to_a_safe_range() {
        assert_eq!(clamp_duration(0), 0);
        assert_eq!(clamp_duration(30), 30);
        assert_eq!(
            clamp_duration(MAX_DURATION_SECONDS + 5),
            MAX_DURATION_SECONDS
        );
    }

    #[test]
    fn rect_center_ignores_empty_rectangles() {
        assert_eq!(rect_center(0, 0, 100, 50), Some((50, 25)));
        assert_eq!(rect_center(-100, -50, 0, 0), Some((-50, -25)));
        assert_eq!(rect_center(10, 10, 10, 40), None);
        assert_eq!(rect_center(0, 0, 100, 0), None);
    }

    #[test]
    fn rect_point_lands_inside_the_rectangle() {
        assert_eq!(rect_point(0, 0, 100, 50, 50, 50), Some((50, 25)));
        assert_eq!(rect_point(0, 0, 100, 50, 60, 80), Some((60, 40)));
        assert_eq!(rect_point(0, 0, 100, 100, 0, 0), Some((0, 0)));
        // 100 percent stops on the last pixel inside the rectangle.
        assert_eq!(rect_point(0, 0, 100, 50, 100, 100), Some((99, 49)));
        assert_eq!(rect_point(0, 0, 100, 50, 500, 500), Some((99, 49)));
        assert_eq!(rect_point(10, 10, 10, 40, 50, 50), None);
    }

    #[test]
    fn screen_points_are_clamped_to_the_screen() {
        assert_eq!(clamp_screen_point(0, 0, 1920, 1080), (0, 0));
        assert_eq!(clamp_screen_point(960, 540, 1920, 1080), (960, 540));
        assert_eq!(clamp_screen_point(5000, 5000, 1920, 1080), (1919, 1079));
    }

    #[test]
    fn configure_stores_clamped_interval_target_point_and_duration() {
        let clicker = AutoClicker::new();
        let status = clicker
            .configure(5_000, AutoClickerTarget::ScreenPoint, 20_000, 600, 45)
            .unwrap();
        assert_eq!(status.interval_ms, MAX_INTERVAL_MS);
        assert_eq!(status.target, AutoClickerTarget::ScreenPoint);
        assert_eq!(status.point_x, MAX_SCREEN_POINT);
        assert_eq!(status.point_y, 600);
        assert_eq!(status.duration_seconds, 45);
        assert!(!status.running);
        assert_eq!(status.remaining_ms, None);
        assert_eq!(status.hotkey, HOTKEY_LABEL);

        let window_point = clicker
            .configure(100, AutoClickerTarget::RobloxWindowsPoint, 60, 150, 0)
            .unwrap();
        assert_eq!(window_point.point_x, 60);
        assert_eq!(window_point.point_y, 100);
    }

    #[test]
    fn setting_the_same_hotkey_returns_status_without_deadlock() {
        let clicker = AutoClicker::new();
        let status = clicker.set_hotkey(HOTKEY_LABEL).unwrap();
        assert_eq!(status.hotkey, HOTKEY_LABEL);
    }

    #[test]
    fn hotkey_can_be_changed_and_bad_combos_are_rejected() {
        let clicker = AutoClicker::new();
        assert!(clicker.set_hotkey("C").is_err());
        assert_eq!(clicker.status().hotkey, HOTKEY_LABEL);
        if !cfg!(target_os = "windows") {
            let status = clicker.set_hotkey("ctrl+shift+f9").unwrap();
            assert_eq!(status.hotkey, "Ctrl+Shift+F9");
            assert!(!status.hotkey_registered);
        }
    }

    #[test]
    fn starting_is_rejected_off_windows() {
        let clicker = AutoClicker::new();
        let result = clicker.set_running(true);
        if cfg!(target_os = "windows") {
            assert!(result.is_ok());
            assert!(clicker.is_running());
            assert!(!clicker.set_running(false).unwrap().running);
        } else {
            assert!(matches!(result, Err(CoreError::Unsupported(_))));
            assert!(!clicker.is_running());
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn timer_stops_the_clicker_by_itself() {
        let clicker = AutoClicker::new();
        // A one second timer with a long interval limits each test to two clicks per window.
        clicker
            .configure(5_000, AutoClickerTarget::ScreenCenter, 50, 50, 1)
            .unwrap();
        let status = clicker.set_running(true).unwrap();
        assert!(status.running);
        assert!(status.remaining_ms.is_some());
        let started = Instant::now();
        while clicker.is_running() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!clicker.is_running());
        assert!(clicker.status().remaining_ms.is_none());
    }
}

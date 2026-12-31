//! Keyboard shortcut parsing and validation shared by settings and the global hotkey.

use crate::error::CoreError;

/// Whether a shortcut is handled inside the app window or system-wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutScope {
    /// Shortcuts used while the AltHive window has focus.
    InApp,
    /// System-wide hotkeys such as the auto clicker toggle.
    Global,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalHotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows virtual-key code.
    pub vk: u32,
}

impl GlobalHotkey {
    /// Win32 modifier flags for `RegisterHotKey`, including `MOD_NOREPEAT`.
    pub fn win32_modifiers(&self) -> u32 {
        const MOD_ALT: u32 = 0x0001;
        const MOD_CONTROL: u32 = 0x0002;
        const MOD_SHIFT: u32 = 0x0004;
        const MOD_WIN: u32 = 0x0008;
        const MOD_NOREPEAT: u32 = 0x4000;

        let mut flags = MOD_NOREPEAT;
        if self.alt {
            flags |= MOD_ALT;
        }
        if self.ctrl {
            flags |= MOD_CONTROL;
        }
        if self.shift {
            flags |= MOD_SHIFT;
        }
        if self.win {
            flags |= MOD_WIN;
        }
        flags
    }
}

fn invalid(message: &str) -> CoreError {
    CoreError::InvalidInput(message.into())
}

fn normalize_key(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "space" => Some("Space".into()),
        "enter" => Some("Enter".into()),
        "tab" => Some("Tab".into()),
        "backspace" => Some("Backspace".into()),
        "delete" => Some("Delete".into()),
        "home" => Some("Home".into()),
        "end" => Some("End".into()),
        "pageup" => Some("PageUp".into()),
        "pagedown" => Some("PageDown".into()),
        "up" => Some("Up".into()),
        "down" => Some("Down".into()),
        "left" => Some("Left".into()),
        "right" => Some("Right".into()),
        // Escape cancels shortcut recording, so it cannot be bound.
        "escape" | "esc" => None,
        _ => {
            let mut chars = token.chars();
            let first = chars.next()?;
            if chars.next().is_none() {
                if first.is_ascii_alphabetic() {
                    return Some(first.to_ascii_uppercase().to_string());
                }
                if first.is_ascii_digit() {
                    return Some(first.to_string());
                }
                if "?/.,;'[]-=`".contains(first) {
                    return Some(first.to_string());
                }
                return None;
            }
            let rest = lower.strip_prefix('f')?;
            if rest.starts_with('0') {
                return None;
            }
            let number: u32 = rest.parse().ok()?;
            if (1..=12).contains(&number) {
                Some(format!("F{number}"))
            } else {
                None
            }
        }
    }
}

fn is_global_key(key: &str) -> bool {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() == 1 {
        let ch = chars[0];
        return ch.is_ascii_uppercase() || ch.is_ascii_digit();
    }
    key.strip_prefix('F')
        .and_then(|rest| rest.parse::<u32>().ok())
        .is_some_and(|number| (1..=12).contains(&number))
}

/// Returns the canonical form of `combo`, or an error when it is not allowed.
pub fn normalize(combo: &str, scope: ShortcutScope) -> Result<String, CoreError> {
    let trimmed = combo.trim();
    if trimmed.is_empty() {
        return Err(invalid("A shortcut cannot be empty"));
    }
    let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(invalid("The shortcut is not valid"));
    }
    let (key_token, modifier_tokens) = parts
        .split_last()
        .ok_or_else(|| invalid("The shortcut is not valid"))?;
    let key =
        normalize_key(key_token).ok_or_else(|| invalid("The shortcut key is not supported"))?;

    let mut flags = [false; 5];
    for token in modifier_tokens {
        match token.to_ascii_lowercase().as_str() {
            "mod" => flags[0] = true,
            "ctrl" | "control" => flags[1] = true,
            "alt" => flags[2] = true,
            "shift" => flags[3] = true,
            "win" | "meta" | "super" => flags[4] = true,
            _ => return Err(invalid("The shortcut modifier is not supported")),
        }
    }
    if flags[0] && (flags[1] || flags[4]) {
        return Err(invalid("Use either Mod or Ctrl/Win, not both"));
    }

    match scope {
        ShortcutScope::InApp => {
            let has_modifier = flags.iter().any(|flag| *flag);
            let plain_key_allowed = key == "?"
                || key
                    .strip_prefix('F')
                    .and_then(|rest| rest.parse::<u32>().ok())
                    .is_some_and(|number| (1..=12).contains(&number));
            if !has_modifier && !plain_key_allowed {
                return Err(invalid(
                    "Shortcuts need Ctrl, Alt, or Shift, or use ? or an F-key",
                ));
            }
        }
        ShortcutScope::Global => {
            if flags[0] {
                return Err(invalid("The global hotkey needs Ctrl, Alt, or Shift"));
            }
            if !flags.iter().any(|flag| *flag) {
                return Err(invalid("The global hotkey needs Ctrl, Alt, or Shift"));
            }
            if !is_global_key(&key) {
                return Err(invalid("Global hotkeys use a letter, number, or F-key"));
            }
        }
    }

    let names = ["Mod", "Ctrl", "Alt", "Shift", "Win"];
    let mut tokens: Vec<String> =
        Vec::with_capacity(flags.iter().filter(|flag| **flag).count() + 1);
    for (index, flag) in flags.iter().enumerate() {
        if *flag {
            tokens.push(names[index].to_string());
        }
    }
    tokens.push(key);
    Ok(tokens.join("+"))
}

/// Parses a system-wide hotkey for `RegisterHotKey`.
pub fn parse_global(combo: &str) -> Result<GlobalHotkey, CoreError> {
    let canonical = normalize(combo, ShortcutScope::Global)?;
    let parts: Vec<&str> = canonical.split('+').collect();
    let key = parts
        .last()
        .copied()
        .ok_or_else(|| invalid("The shortcut is not valid"))?;
    let mut hotkey = GlobalHotkey {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        vk: 0,
    };
    for part in &parts[..parts.len().saturating_sub(1)] {
        match *part {
            "Ctrl" => hotkey.ctrl = true,
            "Alt" => hotkey.alt = true,
            "Shift" => hotkey.shift = true,
            "Win" => hotkey.win = true,
            _ => return Err(invalid("The shortcut modifier is not supported")),
        }
    }
    hotkey.vk = virtual_key_for(key).ok_or_else(|| invalid("The shortcut key is not supported"))?;
    Ok(hotkey)
}

fn virtual_key_for(key: &str) -> Option<u32> {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() == 1 {
        let ch = chars[0];
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(ch as u32);
        }
        return None;
    }
    let number: u32 = key.strip_prefix('F')?.parse().ok()?;
    if (1..=12).contains(&number) {
        Some(0x70 + number - 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_app_shortcuts_normalize_to_a_canonical_form() {
        assert_eq!(
            normalize(" mod + k ", ShortcutScope::InApp).unwrap(),
            "Mod+K"
        );
        assert_eq!(
            normalize("shift+mod+?", ShortcutScope::InApp).unwrap(),
            "Mod+Shift+?"
        );
        assert_eq!(
            normalize("alt+f12", ShortcutScope::InApp).unwrap(),
            "Alt+F12"
        );
        assert_eq!(normalize("?", ShortcutScope::InApp).unwrap(), "?");
    }

    #[test]
    fn in_app_shortcuts_reject_unsafe_or_unknown_forms() {
        assert!(normalize("", ShortcutScope::InApp).is_err());
        assert!(normalize("K", ShortcutScope::InApp).is_err());
        assert!(normalize("Mod+K+", ShortcutScope::InApp).is_err());
        assert!(normalize("Mod+Escape", ShortcutScope::InApp).is_err());
        assert!(normalize("Hyper+K", ShortcutScope::InApp).is_err());
        assert!(normalize("Mod+Ctrl+K", ShortcutScope::InApp).is_err());
        assert!(normalize("Mod+F13", ShortcutScope::InApp).is_err());
    }

    #[test]
    fn global_hotkeys_require_a_modifier_and_a_safe_key() {
        assert_eq!(
            normalize("ctrl+alt+c", ShortcutScope::Global).unwrap(),
            "Ctrl+Alt+C"
        );
        assert!(normalize("C", ShortcutScope::Global).is_err());
        assert!(normalize("Mod+K", ShortcutScope::Global).is_err());
        assert!(normalize("Ctrl+?", ShortcutScope::Global).is_err());
        assert!(normalize("Ctrl+Space", ShortcutScope::Global).is_err());
        assert_eq!(
            normalize("Win+Shift+F5", ShortcutScope::Global).unwrap(),
            "Shift+Win+F5"
        );
    }

    #[test]
    fn global_hotkey_parses_to_win32_values() {
        let hotkey = parse_global("Ctrl+Alt+C").unwrap();
        assert!(hotkey.ctrl);
        assert!(hotkey.alt);
        assert!(!hotkey.shift);
        assert!(!hotkey.win);
        assert_eq!(hotkey.vk, 0x43);
        // MOD_NOREPEAT | MOD_ALT | MOD_CONTROL
        assert_eq!(hotkey.win32_modifiers(), 0x4000 | 0x0001 | 0x0002);

        let function_key = parse_global("Shift+F12").unwrap();
        assert_eq!(function_key.vk, 0x7B);
        let digit = parse_global("Alt+9").unwrap();
        assert_eq!(digit.vk, 0x39);
    }
}

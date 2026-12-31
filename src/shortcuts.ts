import type { Keybindings } from "./types";

export const DEFAULT_KEYBINDINGS: Keybindings = {
  commandPalette: "Mod+K",
  searchAccounts: "Mod+F",
  lockVault: "Mod+L",
  showShortcuts: "?",
  toggleAutoClicker: "Ctrl+Alt+C",
};

const MODIFIER_NAMES = ["Mod", "Ctrl", "Alt", "Shift", "Win"] as const;
const NAMED_KEYS = [
  "Space",
  "Enter",
  "Tab",
  "Backspace",
  "Delete",
  "Home",
  "End",
  "PageUp",
  "PageDown",
  "Up",
  "Down",
  "Left",
  "Right",
] as const;
const SYMBOL_KEYS = "?/.,;'[]-=`";

export interface ParsedCombo {
  tokens: string[];
  modifiers: Set<string>;
  key: string;
}

/** Converts a keyboard event key to the same token the Rust side stores. */
export function normalizeKeyToken(raw: string): string | null {
  if (raw === " ") {
    return "Space";
  }
  const named = NAMED_KEYS.find((name) => name.toLowerCase() === raw.toLowerCase());
  if (named) {
    return named;
  }
  if (/^[a-zA-Z]$/.test(raw)) {
    return raw.toUpperCase();
  }
  if (/^[0-9]$/.test(raw)) {
    return raw;
  }
  if (raw.length === 1 && SYMBOL_KEYS.includes(raw)) {
    return raw;
  }
  const functionKey = /^f([1-9]|1[0-2])$/i.exec(raw);
  if (functionKey) {
    return `F${functionKey[1]}`;
  }
  return null;
}

export function parseCombo(combo: string): ParsedCombo | null {
  if (typeof combo !== "string") {
    return null;
  }
  const parts = combo
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) {
    return null;
  }
  const key = normalizeKeyToken(parts[parts.length - 1] ?? "");
  if (!key) {
    return null;
  }
  const modifiers = new Set<string>();
  for (const raw of parts.slice(0, -1)) {
    const lower = raw.toLowerCase();
    const modifier =
      lower === "mod"
        ? "Mod"
        : lower === "ctrl" || lower === "control"
          ? "Ctrl"
          : lower === "alt"
            ? "Alt"
            : lower === "shift"
              ? "Shift"
              : lower === "win" || lower === "meta" || lower === "super"
                ? "Win"
                : null;
    if (!modifier) {
      return null;
    }
    modifiers.add(modifier);
  }
  if (modifiers.has("Mod") && (modifiers.has("Ctrl") || modifiers.has("Win"))) {
    return null;
  }
  return {
    tokens: [...MODIFIER_NAMES.filter((name) => modifiers.has(name)), key],
    modifiers,
    key,
  };
}

export function normalizeCombo(combo: string): string | null {
  return parseCombo(combo)?.tokens.join("+") ?? null;
}

function isFunctionKey(key: string): boolean {
  return /^F([1-9]|1[0-2])$/.test(key);
}

export function isValidInAppCombo(combo: string): boolean {
  const parsed = parseCombo(combo);
  if (!parsed) {
    return false;
  }
  return parsed.modifiers.size > 0 || parsed.key === "?" || isFunctionKey(parsed.key);
}

export function isValidGlobalCombo(combo: string): boolean {
  const parsed = parseCombo(combo);
  if (!parsed) {
    return false;
  }
  if (parsed.modifiers.has("Mod") || parsed.modifiers.size === 0) {
    return false;
  }
  return /^[A-Z0-9]$/.test(parsed.key) || isFunctionKey(parsed.key);
}

export function isValidCombo(combo: string, scope: "inApp" | "global"): boolean {
  return scope === "global" ? isValidGlobalCombo(combo) : isValidInAppCombo(combo);
}

/** Display tokens with Mod translated for the current platform. */
export function comboKeycaps(combo: string, platform = "windows"): string[] {
  const parsed = parseCombo(combo);
  if (!parsed) {
    return combo ? [combo] : [];
  }
  const modifier = platform === "macos" ? "Cmd" : "Ctrl";
  return parsed.tokens.map((token) => (token === "Mod" ? modifier : token));
}

/** Builds a combo string while the user records a new shortcut. */
export function comboFromEvent(event: KeyboardEvent, scope: "inApp" | "global"): string | null {
  if (["Control", "Alt", "Shift", "Meta", "OS"].includes(event.key)) {
    return null;
  }
  const key = normalizeKeyToken(event.key);
  if (!key) {
    return null;
  }
  const isLetterOrDigit = /^[A-Z0-9]$/.test(key);
  const isSymbol = key.length === 1 && !isLetterOrDigit;
  if (scope === "global" && !(isLetterOrDigit || isFunctionKey(key))) {
    return null;
  }

  const modifiers: string[] = [];
  if (scope === "global") {
    if (event.ctrlKey) {
      modifiers.push("Ctrl");
    }
    if (event.altKey) {
      modifiers.push("Alt");
    }
    if (event.shiftKey) {
      modifiers.push("Shift");
    }
    if (event.metaKey) {
      modifiers.push("Win");
    }
  } else {
    if (event.ctrlKey || event.metaKey) {
      modifiers.push("Mod");
    }
    if (event.altKey) {
      modifiers.push("Alt");
    }
    if (event.shiftKey && !isSymbol) {
      modifiers.push("Shift");
    }
  }
  const combo = [...modifiers, key].join("+");
  return isValidCombo(combo, scope) ? combo : null;
}

/** True for bindings that include Ctrl, Alt, or the window key. */
export function bindingHasCommandModifier(binding: string): boolean {
  const parsed = parseCombo(binding);
  if (!parsed) {
    return false;
  }
  return ["Mod", "Ctrl", "Alt", "Win"].some((name) => parsed.modifiers.has(name));
}

export function matchesBinding(binding: string, event: KeyboardEvent): boolean {
  const parsed = parseCombo(binding);
  if (!parsed) {
    return false;
  }
  const pressed = normalizeKeyToken(event.key);
  if (!pressed || pressed !== parsed.key) {
    return false;
  }
  const ctrlOrMeta = event.ctrlKey || event.metaKey;
  const wantsMod = parsed.modifiers.has("Mod");
  const wantsCtrl = parsed.modifiers.has("Ctrl");
  const wantsWin = parsed.modifiers.has("Win");
  if (wantsMod) {
    if (!ctrlOrMeta) {
      return false;
    }
  } else {
    if (wantsCtrl && !event.ctrlKey) {
      return false;
    }
    if (wantsWin && !event.metaKey) {
      return false;
    }
    if (!wantsCtrl && !wantsWin && ctrlOrMeta) {
      return false;
    }
  }
  if (parsed.modifiers.has("Alt") !== event.altKey) {
    return false;
  }
  const isSymbol = parsed.key.length === 1 && !/^[A-Z0-9]$/.test(parsed.key);
  if (parsed.modifiers.has("Shift")) {
    return event.shiftKey || isSymbol;
  }
  return !event.shiftKey || isSymbol;
}

/** Reports the first action whose combo is used more than once. */
export function findDuplicateBinding(bindings: Keybindings, scope: "inApp" | "global"): string | null {
  const entries = Object.entries(bindings) as [keyof Keybindings, string][];
  const seen = new Map<string, keyof Keybindings>();
  for (const [action, value] of entries) {
    const normalized = normalizeCombo(value);
    if (!normalized) {
      continue;
    }
    const previous = seen.get(normalized);
    if (previous) {
      // Only compare actions in the same domain.
      const previousScope = previous === "toggleAutoClicker" ? "global" : "inApp";
      if (previousScope === scope) {
        return action;
      }
    } else {
      seen.set(normalized, action);
    }
  }
  return null;
}

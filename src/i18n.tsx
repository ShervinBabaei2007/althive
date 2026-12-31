import { createContext, useContext, useMemo, type ReactNode } from "react";

import { BridgeError } from "./bridge";

import { en, type TranslationKey } from "./i18n/en";

export type { TranslationKey } from "./i18n/en";
import { de } from "./i18n/de";
import { es } from "./i18n/es";
import { pt } from "./i18n/pt";
import { fr } from "./i18n/fr";

export type Language = "en" | "de" | "es" | "pt" | "fr";

const dictionaries: Record<Language, Record<TranslationKey, string>> = {
  en,
  de,
  es,
  pt,
  fr,
};

const ERROR_KEYS: Record<string, TranslationKey> = {
  UNKNOWN: "error.UNKNOWN",
  VAULT_AUTH_FAILED: "error.VAULT_AUTH_FAILED",
  VAULT_LOCKED: "error.VAULT_LOCKED",
  VAULT_CORRUPT: "error.VAULT_CORRUPT",
  BACKUP_PASSWORD_REQUIRED: "error.BACKUP_PASSWORD_REQUIRED",
  LEGACY_ENCRYPTED_UNSUPPORTED: "error.LEGACY_ENCRYPTED_UNSUPPORTED",
  NO_LAUNCHER: "error.NO_LAUNCHER",
  NETWORK_ERROR: "error.NETWORK_ERROR",
  COOKIE_INVALID: "error.COOKIE_INVALID",
  ROBLOX_REQUEST_FAILED: "error.ROBLOX_REQUEST_FAILED",
  UNSUPPORTED: "error.UNSUPPORTED",
  INVALID_INPUT: "error.INVALID_INPUT",
};

export function normalizeLanguage(value: string): Language {
  return value === "de" || value === "es" || value === "pt" || value === "fr" ? value : "en";
}

export function translate(
  language: Language,
  key: TranslationKey,
  params?: Record<string, string | number>,
): string {
  const template = dictionaries[language][key] ?? en[key];
  if (!params) {
    return template;
  }
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in params ? String(params[name]) : match,
  );
}

export interface I18nValue {
  lang: Language;
  t: (key: TranslationKey, params?: Record<string, string | number>) => string;
}

const I18nContext = createContext<I18nValue>({
  lang: "en",
  t: (key, params) => translate("en", key, params),
});

export function I18nProvider({
  language,
  children,
}: {
  language: Language;
  children: ReactNode;
}) {
  const value = useMemo<I18nValue>(
    () => ({
      lang: language,
      t: (key, params) => translate(language, key, params),
    }),
    [language],
  );
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useT(): I18nValue {
  return useContext(I18nContext);
}

/** Converts known backend error codes to localized text without leaking raw payloads. */
export function describeError(error: unknown, t: I18nValue["t"]): string {
  const code = error instanceof BridgeError ? error.code : "UNKNOWN";
  if (code === "UNSUPPORTED" && error instanceof BridgeError) {
    return unsupportedMessage(error.message, t);
  }
  const key = ERROR_KEYS[code];
  if (key) {
    return t(key);
  }
  if (error instanceof BridgeError && error.message.trim()) {
    return error.message;
  }
  if (error instanceof Error && error.message.trim()) {
    return error.message;
  }
  return t("error.UNKNOWN");
}

/**
 * Turns a backend "unsupported" reason into plain words with a next step.
 * Falls back to the backend message when no known cause matches.
 */
function unsupportedMessage(message: string, t: I18nValue["t"]): string {
  const lower = message.toLowerCase();
  if (lower.includes("multiple roblox instances")) {
    return t("error.UNSUPPORTED_MULTI_INSTANCE");
  }
  if (lower.includes("wmctrl")) {
    return t("error.UNSUPPORTED_WINDOW_MANAGER");
  }
  if (lower.includes("focus")) {
    return t("error.UNSUPPORTED_WINDOW_FOCUS");
  }
  if (lower.includes("auto clicker")) {
    return t("error.UNSUPPORTED_AUTOCLICKER");
  }
  if (message.trim()) {
    return message.trim();
  }
  return t("error.UNSUPPORTED");
}

export const translationKeys = Object.keys(en) as TranslationKey[];
export const translations = { en, de, es, pt, fr };
export const germanTranslations = de;

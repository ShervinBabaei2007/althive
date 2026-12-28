import { describe, expect, it } from "vitest";

import { BridgeError } from "./bridge";
import {
  describeError,
  germanTranslations,
  normalizeLanguage,
  translate,
  translationKeys,
} from "./i18n";

function placeholders(template: string): string[] {
  return Array.from(template.matchAll(/\{(\w+)\}/g), (match) => match[1] ?? "").sort();
}

describe("i18n", () => {
  it("keeps English and German dictionaries in sync", () => {
    const germanKeys = Object.keys(germanTranslations).sort();
    expect(germanKeys).toEqual([...translationKeys].sort());
    for (const key of translationKeys) {
      expect(germanTranslations[key].trim().length).toBeGreaterThan(0);
    }
  });

  it("keeps interpolation placeholders identical across languages", () => {
    for (const key of translationKeys) {
      const english = translate("en", key);
      expect(placeholders(germanTranslations[key])).toEqual(placeholders(english));
    }
  });

  it("interpolates parameters and leaves unknown placeholders intact", () => {
    expect(
      translate("en", "accounts.launchConfirmBody", { game: "Crossroads", account: "Main" }),
    ).toBe("Open Crossroads as Main?");
    expect(translate("de", "accounts.launched", { name: "Main" })).toContain("Main");
    expect(translate("en", "accounts.launchConfirmBody", { game: "Crossroads" })).toContain(
      "{account}",
    );
  });

  it("normalizes unknown languages to English", () => {
    expect(normalizeLanguage("de")).toBe("de");
    expect(normalizeLanguage("en")).toBe("en");
    expect(normalizeLanguage("fr")).toBe("en");
  });

  it("maps known backend error codes to localized messages", () => {
    const t = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
      translate("en", key, params);
    expect(describeError(new BridgeError("VAULT_AUTH_FAILED", "raw"), t)).toBe(
      "That passphrase is not right. Try again.",
    );
    expect(describeError(new BridgeError("NO_LAUNCHER", "raw"), t)).toContain("Sober or Vinegar");
    expect(describeError(new Error("unexpected"), t)).toBe(
      "Something went wrong. Try again.",
    );
    expect(describeError(new BridgeError("UNMAPPED_CODE", "friendly detail"), t)).toBe(
      "friendly detail",
    );
    expect(describeError("not an error", t)).toBe("Something went wrong. Try again.");
  });
});

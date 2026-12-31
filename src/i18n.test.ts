import { describe, expect, it } from "vitest";

import { BridgeError } from "./bridge";
import {
  describeError,
  normalizeLanguage,
  translate,
  translationKeys,
  translations,
} from "./i18n";

function placeholders(template: string): string[] {
  return Array.from(template.matchAll(/\{(\w+)\}/g), (match) => match[1] ?? "").sort();
}

describe("i18n", () => {
  it("keeps every language dictionary in sync", () => {
    for (const dictionary of Object.values(translations)) {
      expect(Object.keys(dictionary).sort()).toEqual([...translationKeys].sort());
      for (const key of translationKeys) {
        expect(dictionary[key].trim().length).toBeGreaterThan(0);
      }
    }
  });

  it("keeps interpolation placeholders identical across languages", () => {
    for (const dictionary of Object.values(translations)) {
      for (const key of translationKeys) {
        const english = translate("en", key);
        expect(placeholders(dictionary[key])).toEqual(placeholders(english));
      }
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

  it("normalizes supported languages and unknown ones to English", () => {
    expect(normalizeLanguage("de")).toBe("de");
    expect(normalizeLanguage("en")).toBe("en");
    expect(normalizeLanguage("es")).toBe("es");
    expect(normalizeLanguage("pt")).toBe("pt");
    expect(normalizeLanguage("fr")).toBe("fr");
    expect(normalizeLanguage("xx")).toBe("en");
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

describe("unsupported errors", () => {
  const t = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
    translate("en", key, params);

  it("explains the real reason with a next step", () => {
    const multi = describeError(
      new BridgeError("UNSUPPORTED", "Multiple Roblox instances are only supported on Windows"),
      t,
    );
    expect(multi).toContain("only works on Windows");
    expect(multi).toContain("Turn off");
    expect(
      describeError(new BridgeError("UNSUPPORTED", "Window management requires wmctrl to be installed"), t),
    ).toContain("wmctrl");
    expect(
      describeError(new BridgeError("UNSUPPORTED", "The auto clicker is only supported on Windows"), t),
    ).toContain("only works on Windows");
    expect(describeError(new BridgeError("UNSUPPORTED", "Some other reason"), t)).toBe(
      "Some other reason",
    );
    expect(describeError(new BridgeError("UNSUPPORTED", ""), t)).toBe(
      "This does not work on this computer yet.",
    );
  });
});

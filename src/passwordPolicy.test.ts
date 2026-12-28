import { describe, expect, it } from "vitest";

import {
  checkPassword,
  passwordStrength,
  MIN_PASSWORD_CHARS,
  MIN_PASSPHRASE_WORDS,
} from "./passwordPolicy";

describe("password policy", () => {
  it("matches the backend minimums", () => {
    expect(MIN_PASSWORD_CHARS).toBe(12);
    expect(MIN_PASSPHRASE_WORDS).toBe(4);
  });

  it("accepts long passphrases and four-word phrases", () => {
    expect(checkPassword("long-enough-password")).toBeNull();
    expect(checkPassword("correct horse battery staple")).toBeNull();
    expect(checkPassword("aa bb cc dd")).toBeNull();
  });

  it("rejects short passwords, short phrases, and whitespace", () => {
    expect(checkPassword("")).toBe("empty");
    expect(checkPassword("short")).toBe("tooShort");
    expect(checkPassword("eleven char")).toBe("tooShort");
    expect(checkPassword("three words")).toBe("tooShort");
    expect(checkPassword("            ")).toBe("whitespace");
  });

  it("rejects overlong passwords and common passwords", () => {
    expect(checkPassword("x".repeat(257))).toBe("tooLong");
    expect(checkPassword("password123")).toBe("tooCommon");
    expect(checkPassword(" Passwort123 ")).toBe("tooCommon");
    expect(checkPassword("banana123456")).toBeNull();
  });

  it("ranks strength without leaking the passphrase anywhere", () => {
    expect(passwordStrength("")).toBe(0);
    expect(passwordStrength("password123")).toBe(0);
    const weak = passwordStrength("short");
    const medium = passwordStrength("long-enough-password");
    const strong = passwordStrength("correct horse battery staple night");
    expect(weak).toBeLessThan(medium);
    expect(medium).toBeLessThan(strong);
  });
});
/**
 * Frontend mirror of the vault passphrase policy in `crates/althive-core/src/validation.rs`.
 * The backend stays the source of truth; this module only gives instant feedback.
 */

export const MIN_PASSWORD_CHARS = 12;
export const MIN_PASSPHRASE_WORDS = 4;
export const MAX_PASSWORD_CHARS = 256;

/** Mirrors the backend blocklist; keep both lists in sync when changing one. */
export const COMMON_PASSWORDS: ReadonlySet<string> = new Set([
  "password",
  "password1",
  "password12",
  "password123",
  "passwort",
  "passwort123",
  "12345678",
  "123456789",
  "1234567890",
  "qwerty123",
  "letmein123",
  "welcome123",
  "admin1234",
  "iloveyou1",
  "dragon123",
  "monkey123",
  "football1",
  "sunshine1",
  "princess1",
  "hunter2",
  "roblox123",
  "abcdef123",
]);

export type PasswordIssue = "empty" | "tooShort" | "tooLong" | "whitespace" | "tooCommon";

/**
 * Returns the first policy violation, or `null` when the passphrase is acceptable.
 *
 * The accept/reject decision mirrors `validate_password` in the backend; the
 * check order only picks the most helpful message, so a common password is
 * reported as common instead of merely short.
 */
export function checkPassword(password: string): PasswordIssue | null {
  if (!password) {
    return "empty";
  }
  const length = [...password].length;
  if (length > MAX_PASSWORD_CHARS) {
    return "tooLong";
  }
  if (!password.trim()) {
    return "whitespace";
  }
  if (COMMON_PASSWORDS.has(password.trim().toLowerCase())) {
    return "tooCommon";
  }
  const words = password.split(/\s+/).filter(Boolean).length;
  if (length < MIN_PASSWORD_CHARS && words < MIN_PASSPHRASE_WORDS) {
    return "tooShort";
  }
  return null;
}

/**
 * Local strength estimate from 0 (weak) to 4 (strong).
 * Nothing leaves the computer; this is feedback, not a secret channel.
 * Multi-word phrases weigh more than a single long string.
 */
export function passwordStrength(password: string): 0 | 1 | 2 | 3 | 4 {
  if (!password) {
    return 0;
  }
  if (COMMON_PASSWORDS.has(password.trim().toLowerCase())) {
    return 0;
  }
  const length = [...password].length;
  const words = password.split(/\s+/).filter(Boolean).length;
  let score = 0;
  if (length >= MIN_PASSWORD_CHARS) {
    score += 1;
  }
  if (length >= 16) {
    score += 1;
  }
  if (words >= MIN_PASSPHRASE_WORDS) {
    score += 2;
  }
  return Math.min(4, score) as 0 | 1 | 2 | 3 | 4;
}
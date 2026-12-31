import { describe, expect, it } from "vitest";

import { parseReleaseNotes } from "./releaseNotes";

describe("parseReleaseNotes", () => {
  it("splits headings, lists, and paragraphs into readable blocks", () => {
    const blocks = parseReleaseNotes(
      [
        "## Changes",
        "",
        "- **Faster clicks.** Now up to 1000 per second",
        "* New guide",
        "",
        "## Fixes",
        "1. Fixed a crash",
        "",
        "Plain summary line",
        "that wraps across lines.",
      ].join("\n"),
    );

    expect(blocks).toEqual([
      { kind: "heading", text: "Changes" },
      {
        kind: "list",
        items: ["**Faster clicks.** Now up to 1000 per second", "New guide"],
      },
      { kind: "heading", text: "Fixes" },
      { kind: "list", items: ["Fixed a crash"] },
      { kind: "paragraph", text: "Plain summary line that wraps across lines." },
    ]);
  });

  it("cleans markdown noise and ignores empty input", () => {
    expect(parseReleaseNotes("   \n\n---\n")).toEqual([]);
    expect(
      parseReleaseNotes("## What's Changed:\n- [x] See [the docs](https://example.com) <br> `now`"),
    ).toEqual([
      { kind: "heading", text: "What's Changed" },
      { kind: "list", items: ["See the docs `now`"] },
    ]);
  });
});

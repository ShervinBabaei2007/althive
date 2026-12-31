import { describe, expect, it } from "vitest";

import { parseChangelog } from "./changelog";

describe("parseChangelog", () => {
  it("splits a changelog into version sections and skips other headings", () => {
    const sections = parseChangelog(
      [
        "# Changelog",
        "",
        "## [Unreleased]",
        "### Added",
        "- New thing",
        "",
        "## [0.13.0] - 2026-12-28",
        "- Shipped thing",
        "",
        "## Earlier versions",
        "See the releases page.",
      ].join("\r\n"),
    );

    expect(sections).toEqual([
      {
        version: "Unreleased",
        date: null,
        unreleased: true,
        notes: "### Added\n- New thing",
      },
      {
        version: "0.13.0",
        date: "2026-12-28",
        unreleased: false,
        notes: "- Shipped thing",
      },
    ]);
  });
});

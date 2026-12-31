export interface ChangelogSection {
  version: string;
  date: string | null;
  unreleased: boolean;
  notes: string;
}

/** Splits `CHANGELOG.md` into version sections, newest first, as written. */
export function parseChangelog(markdown: string): ChangelogSection[] {
  const sections: ChangelogSection[] = [];
  let version: string | null = null;
  let date: string | null = null;
  let unreleased = false;
  let lines: string[] = [];

  const flush = () => {
    if (version !== null) {
      const notes = lines.join("\n").trim();
      sections.push({ version, date, unreleased, notes });
    }
  };

  for (const line of markdown.replace(/\r\n/g, "\n").split("\n")) {
    if (line.startsWith("## ")) {
      flush();
      const heading = /^##\s+\[([^\]]+)\]\s*(?:-\s*(.+))?$/.exec(line.trim());
      if (!heading) {
        version = null;
        lines = [];
        continue;
      }
      version = (heading[1] ?? "").trim();
      date = heading[2]?.trim() || null;
      unreleased = version.toLowerCase() === "unreleased";
      lines = [];
      continue;
    }
    if (version !== null) {
      lines.push(line);
    }
  }
  flush();
  return sections;
}

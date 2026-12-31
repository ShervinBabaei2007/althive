export type ReleaseNoteBlock =
  | { kind: "heading"; text: string }
  | { kind: "list"; items: string[] }
  | { kind: "paragraph"; text: string };

/** Strips markdown links, HTML tags, and excess whitespace from one line. */
function cleanInline(text: string): string {
  return text
    .replace(/<[^>]+>/g, "")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Turns a GitHub release body or changelog section into readable blocks.
 * Understands headings, bullet and numbered lists, and plain paragraphs.
 */
export function parseReleaseNotes(markdown: string): ReleaseNoteBlock[] {
  const blocks: ReleaseNoteBlock[] = [];
  let list: string[] | null = null;
  let paragraph: string[] = [];

  const flushList = () => {
    if (list && list.length > 0) {
      blocks.push({ kind: "list", items: list });
    }
    list = null;
  };

  const flushParagraph = () => {
    if (paragraph.length > 0) {
      blocks.push({ kind: "paragraph", text: paragraph.join(" ") });
    }
    paragraph = [];
  };

  for (const rawLine of markdown.replace(/\r\n/g, "\n").split("\n")) {
    const line = rawLine.trim();

    if (!line) {
      flushParagraph();
      flushList();
      continue;
    }

    if (/^(-{3,}|\*{3,}|_{3,})$/.test(line)) {
      flushParagraph();
      flushList();
      continue;
    }

    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    if (heading) {
      const text = cleanInline((heading[1] ?? "").replace(/\*\*/g, "")).replace(/:$/, "");
      if (text) {
        flushParagraph();
        flushList();
        blocks.push({ kind: "heading", text });
      }
      continue;
    }

    const item = /^(?:[-*•]\s+|\d+[.)]\s+)(.*)$/.exec(line);
    if (item) {
      flushParagraph();
      const text = cleanInline((item[1] ?? "").replace(/^\[[ xX]\]\s*/, ""));
      if (text) {
        list ??= [];
        list.push(text);
      }
      continue;
    }

    if (list && list.length > 0) {
      const extra = cleanInline(line);
      const lastIndex = list.length - 1;
      const previous = list[lastIndex];
      if (extra && previous !== undefined) {
        list[lastIndex] = `${previous} ${extra}`;
      }
      continue;
    }

    const text = cleanInline(line);
    if (text) {
      paragraph.push(text);
    }
  }

  flushParagraph();
  flushList();
  return blocks;
}

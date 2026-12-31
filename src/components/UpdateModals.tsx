import { useMemo, type ReactNode } from "react";

import { useT } from "../i18n";
import { parseReleaseNotes } from "../releaseNotes";
import { IconDownload } from "./icons";
import { Modal } from "./ui";

/** Renders inline `**bold**` and `` `code` `` spans inside release notes. */
function InlineNote({ text }: { text: string }) {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  return (
    <>
      {parts.map((part, index): ReactNode => {
        if (part.length > 4 && part.startsWith("**") && part.endsWith("**")) {
          return <strong key={index}>{part.slice(2, -2)}</strong>;
        }
        if (part.length > 2 && part.startsWith("`") && part.endsWith("`")) {
          return (
            <code key={index} className="update-notes-code">
              {part.slice(1, -1)}
            </code>
          );
        }
        return part;
      })}
    </>
  );
}

/** Renders release notes as headings, bullets, and paragraphs; `scroll` off fits a page. */
export function ReleaseNotes({ notes, scroll = true }: { notes: string | null; scroll?: boolean }) {
  const { t } = useT();
  const blocks = useMemo(() => (notes ? parseReleaseNotes(notes) : []), [notes]);
  if (blocks.length === 0) {
    return <p className="text-sm text-muted">{t("updates.noNotes")}</p>;
  }
  return (
    <div className={`update-notes${scroll ? "" : " update-notes-static"}`}>
      {blocks.map((block, index) => {
        if (block.kind === "heading") {
          return (
            <h4 key={index} className="update-notes-heading">
              {block.text}
            </h4>
          );
        }
        if (block.kind === "list") {
          return (
            <ul key={index} className="update-notes-list">
              {block.items.map((item, itemIndex) => (
                <li key={itemIndex} className="update-notes-item">
                  <InlineNote text={item} />
                </li>
              ))}
            </ul>
          );
        }
        return (
          <p key={index} className="update-notes-paragraph">
            <InlineNote text={block.text} />
          </p>
        );
      })}
    </div>
  );
}

interface UpdateInstallModalProps {
  currentVersion: string;
  latestVersion: string;
  notes: string | null;
  onConfirm: () => void;
  onClose: () => void;
}

/** Shown before the old version opens the download page for a new update. */
export function UpdateInstallModal({
  currentVersion,
  latestVersion,
  notes,
  onConfirm,
  onClose,
}: UpdateInstallModalProps) {
  const { t } = useT();
  return (
    <Modal
      title={t("updates.installTitle", { version: latestVersion })}
      onClose={onClose}
      size="wide"
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            {t("app.cancel")}
          </button>
          <button type="button" className="btn btn-primary" onClick={onConfirm}>
            <IconDownload size={14} />
            {t("updates.installConfirm")}
          </button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <p className="text-sm leading-relaxed text-muted">
          {t("updates.installBody", { current: currentVersion, latest: latestVersion })}
        </p>
        <p className="text-sm font-semibold">{t("updates.notesHeading", { version: latestVersion })}</p>
        <ReleaseNotes notes={notes} />
      </div>
    </Modal>
  );
}

interface WhatsNewModalProps {
  version: string;
  previousVersion: string;
  notes: string | null;
  onClose: () => void;
}

/** Small log shown once after AltHive starts in a new version. */
export function WhatsNewModal({ version, previousVersion, notes, onClose }: WhatsNewModalProps) {
  const { t } = useT();
  const body = previousVersion
    ? t("updates.whatsNewBody", { previous: previousVersion, version })
    : t("updates.whatsNewBodyFirst", { version });
  return (
    <Modal
      title={t("updates.whatsNewTitle", { version })}
      onClose={onClose}
      size="wide"
      footer={
        <button type="button" className="btn btn-primary" onClick={onClose}>
          {t("updates.whatsNewClose")}
        </button>
      }
    >
      <div className="flex flex-col gap-3">
        <p className="text-sm leading-relaxed text-muted">{body}</p>
        <ReleaseNotes notes={notes} />
      </div>
    </Modal>
  );
}

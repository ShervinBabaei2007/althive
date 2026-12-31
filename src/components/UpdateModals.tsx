import { useT } from "../i18n";
import { IconDownload } from "./icons";
import { Modal } from "./ui";

function ReleaseNotes({ notes }: { notes: string | null }) {
  const { t } = useT();
  if (!notes) {
    return <p className="text-sm text-muted">{t("updates.noNotes")}</p>;
  }
  return <pre className="update-notes">{notes}</pre>;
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
        <p className="text-xs font-semibold">{t("updates.notesHeading", { version: latestVersion })}</p>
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

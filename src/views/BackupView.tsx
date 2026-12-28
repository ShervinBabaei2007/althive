import { useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { chooseBackupDestination, chooseImportFile } from "../dialogs";
import { IconDownload, IconUpload } from "../components/icons";
import { ConfirmModal, Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import { checkPassword } from "../passwordPolicy";
import type { AccountSummary, ImportSummary } from "../types";

type NotifyKind = "success" | "error" | "info";

interface BackupViewProps {
  accounts: AccountSummary[];
  onAccountsChange: (accounts: AccountSummary[]) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
}

export function BackupView({ accounts, onAccountsChange, onNotify }: BackupViewProps) {
  const { t } = useT();
  const [exportPassword, setExportPassword] = useState("");
  const [exportConfirm, setExportConfirm] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);

  const [filePath, setFilePath] = useState<string | null>(null);
  const [filePassword, setFilePassword] = useState("");
  const [mode, setMode] = useState<"merge" | "replace">("merge");
  const [importBusy, setImportBusy] = useState(false);
  const [importError, setImportError] = useState<string | null>(null);
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [confirmReplace, setConfirmReplace] = useState(false);

  async function handleExport(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setExportError(null);
    const issue = checkPassword(exportPassword);
    if (issue === "tooShort" || issue === "whitespace" || issue === "empty") {
      setExportError(t("backup.passwordTooShort"));
      return;
    }
    if (issue === "tooCommon") {
      setExportError(t("backup.passwordTooCommon"));
      return;
    }
    if (exportPassword !== exportConfirm) {
      setExportError(t("backup.passwordMismatch"));
      return;
    }
    setExportBusy(true);
    try {
      const destination = await chooseBackupDestination();
      if (!destination) {
        return;
      }
      await bridge.exportBackup(destination, exportPassword);
      setExportPassword("");
      setExportConfirm("");
      onNotify("success", t("backup.exported"));
    } catch (caught) {
      setExportError(describeError(caught, t));
    } finally {
      setExportBusy(false);
    }
  }

  async function pickFile() {
    setImportError(null);
    try {
      const selected = await chooseImportFile();
      if (selected) {
        setFilePath(selected);
      }
    } catch (caught) {
      setImportError(describeError(caught, t));
    }
  }

  async function executeImport() {
    if (!filePath) {
      setImportError(t("backup.chooseFileFirst"));
      setConfirmReplace(false);
      return;
    }
    setImportBusy(true);
    setImportError(null);
    try {
      const result = await bridge.importAccounts(
        filePath,
        filePassword ? filePassword : null,
        mode,
      );
      onAccountsChange(result.accounts);
      setSummary(result.summary);
      setFilePassword("");
      onNotify("success", t("backup.imported", { ...result.summary }));
      setConfirmReplace(false);
    } catch (caught) {
      setConfirmReplace(false);
      setImportError(describeError(caught, t));
    } finally {
      setImportBusy(false);
    }
  }

  function handleImport(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setImportError(null);
    setSummary(null);
    if (!filePath) {
      setImportError(t("backup.chooseFileFirst"));
      return;
    }
    if (mode === "replace") {
      setConfirmReplace(true);
      return;
    }
    void executeImport();
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="panel" aria-labelledby="backup-export-heading">
          <div className="panel-header">
            <h2 id="backup-export-heading" className="panel-title">
              {t("backup.exportTitle")}
            </h2>
            <span className="action-icon" aria-hidden="true">
              <IconDownload size={19} />
            </span>
          </div>
          <form className="flex flex-col gap-4 p-4" onSubmit={handleExport}>
            <p className="text-sm text-muted">{t("backup.exportHint")}</p>
            {exportError ? <Notice kind="error">{exportError}</Notice> : null}
            <div className="field">
              <label className="field-label" htmlFor="backup-export-password">
                {t("backup.backupPassword")}
              </label>
              <input
                id="backup-export-password"
                className="input"
                type="password"
                value={exportPassword}
                onChange={(event) => setExportPassword(event.target.value)}
                autoComplete="new-password"
              />
            </div>
            <div className="field">
              <label className="field-label" htmlFor="backup-export-confirm">
                {t("backup.confirmPassword")}
              </label>
              <input
                id="backup-export-confirm"
                className="input"
                type="password"
                value={exportConfirm}
                onChange={(event) => setExportConfirm(event.target.value)}
                autoComplete="new-password"
              />
              <p className="field-hint">{t("backup.exportNote")}</p>
              <p className="field-hint">{t("backup.fileWarning")}</p>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              <button type="submit" className="btn btn-primary" disabled={exportBusy}>
                {exportBusy ? <Spinner /> : <IconDownload size={15} />}
                {exportBusy ? t("backup.exportWorking") : t("backup.exportButton")}
              </button>
              <span className="text-xs text-muted">
                {t("dash.vaultSummary", { count: accounts.length })}
              </span>
            </div>
          </form>
        </section>

        <section className="panel" aria-labelledby="backup-import-heading">
          <div className="panel-header">
            <h2 id="backup-import-heading" className="panel-title">
              {t("backup.importTitle")}
            </h2>
            <span className="action-icon" aria-hidden="true">
              <IconUpload size={19} />
            </span>
          </div>
          <form className="flex flex-col gap-4 p-4" onSubmit={handleImport}>
            <p className="text-sm text-muted">{t("backup.importHint")}</p>
            <p className="text-xs text-faint">{t("backup.plaintextHint")}</p>
            {importError ? <Notice kind="error">{importError}</Notice> : null}
            {summary ? (
              <Notice kind="success">
                {t("backup.importSummary", { ...summary })}
              </Notice>
            ) : null}
            <div className="field">
              <span className="field-label">{t("backup.fileLabel")}</span>
              <div className="flex items-center gap-2">
                <button type="button" className="btn" onClick={() => void pickFile()} disabled={importBusy}>
                  {t("backup.chooseFile")}
                </button>
                <span className="min-w-0 flex-1 truncate text-xs text-muted" title={filePath ?? undefined}>
                  {filePath ?? t("backup.noFile")}
                </span>
              </div>
            </div>
            <div className="field">
              <label className="field-label" htmlFor="backup-import-password">
                {t("backup.filePassword")}
              </label>
              <input
                id="backup-import-password"
                className="input"
                type="password"
                value={filePassword}
                onChange={(event) => setFilePassword(event.target.value)}
                autoComplete="off"
              />
            </div>
            <fieldset className="flex flex-col gap-1.5">
              <legend className="field-label mb-1">{t("backup.mode")}</legend>
              <label className="choice-row">
                <input
                  type="radio"
                  name="import-mode"
                  value="merge"
                  checked={mode === "merge"}
                  onChange={() => setMode("merge")}
                />
                <span>{t("backup.modeMerge")}</span>
              </label>
              <label className="choice-row">
                <input
                  type="radio"
                  name="import-mode"
                  value="replace"
                  checked={mode === "replace"}
                  onChange={() => setMode("replace")}
                />
                <span>{t("backup.modeReplace")}</span>
              </label>
            </fieldset>
            <div>
              <button type="submit" className="btn btn-primary" disabled={importBusy}>
                {importBusy ? <Spinner /> : <IconUpload size={15} />}
                {importBusy ? t("backup.importWorking") : t("backup.importButton")}
              </button>
            </div>
          </form>
        </section>
      </div>

      {confirmReplace ? (
        <ConfirmModal
          title={t("backup.replaceTitle")}
          body={t("backup.replaceBody")}
          confirmLabel={t("backup.replaceConfirm")}
          danger
          busy={importBusy}
          onConfirm={() => void executeImport()}
          onClose={() => setConfirmReplace(false)}
        />
      ) : null}
    </div>
  );
}

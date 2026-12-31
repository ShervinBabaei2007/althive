import { useEffect, useMemo, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { chooseBackupDestination, chooseImportFile } from "../dialogs";
import { IconDownload, IconUpload } from "../components/icons";
import { RecoveryKeyModal } from "../components/RecoveryKeyModal";
import { ConfirmModal, Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import { checkPassword } from "../passwordPolicy";
import type {
  AccountSummary,
  AutoBackupStatus,
  ImportPreview,
  ImportSummary,
} from "../types";

type NotifyKind = "success" | "error" | "info";

interface BackupViewProps {
  accounts: AccountSummary[];
  onAccountsChange: (accounts: AccountSummary[]) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
}

export function BackupView({ accounts, onAccountsChange, onNotify }: BackupViewProps) {
  const { t, lang } = useT();
  const [exportPassword, setExportPassword] = useState("");
  const [exportConfirm, setExportConfirm] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [backupRecoveryCode, setBackupRecoveryCode] = useState<string | null>(null);

  const [filePath, setFilePath] = useState<string | null>(null);
  const [filePassword, setFilePassword] = useState("");
  const [recoveryCode, setRecoveryCode] = useState("");
  const [mode, setMode] = useState<"merge" | "replace">("merge");
  const [previewBusy, setPreviewBusy] = useState(false);
  const [importBusy, setImportBusy] = useState(false);
  const [importError, setImportError] = useState<string | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [selectedIds, setSelectedIds] = useState<ReadonlySet<number>>(new Set());
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [confirmReplace, setConfirmReplace] = useState(false);

  const [autoStatus, setAutoStatus] = useState<AutoBackupStatus | null>(null);
  const [backupBusy, setBackupBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    bridge
      .getAutoBackupStatus()
      .then((status) => {
        if (!cancelled) {
          setAutoStatus(status);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const allSelected = useMemo(
    () => preview !== null && preview.accounts.length > 0 && selectedIds.size === preview.accounts.length,
    [preview, selectedIds],
  );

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
      const result = await bridge.exportBackup(destination, exportPassword);
      setExportPassword("");
      setExportConfirm("");
      setBackupRecoveryCode(result.recoveryCode);
      onNotify("success", t("backup.exported"));
    } catch (caught) {
      setExportError(describeError(caught, t));
    } finally {
      setExportBusy(false);
    }
  }

  async function pickFile() {
    setImportError(null);
    setPreview(null);
    setSelectedIds(new Set());
    setSummary(null);
    try {
      const selected = await chooseImportFile();
      if (selected) {
        setFilePath(selected);
      }
    } catch (caught) {
      setImportError(describeError(caught, t));
    }
  }

  async function loadPreview(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    setImportError(null);
    setSummary(null);
    if (!filePath) {
      setImportError(t("backup.chooseFileFirst"));
      return;
    }
    setPreviewBusy(true);
    try {
      const result = await bridge.previewImport(
        filePath,
        filePassword ? filePassword : null,
        recoveryCode.trim() ? recoveryCode.trim() : null,
      );
      setPreview(result);
      setSelectedIds(new Set(result.accounts.map((account) => account.userId)));
    } catch (caught) {
      setPreview(null);
      setImportError(describeError(caught, t));
    } finally {
      setPreviewBusy(false);
    }
  }

  async function executeImport() {
    if (!filePath || !preview) {
      setImportError(t("backup.chooseFileFirst"));
      setConfirmReplace(false);
      return;
    }
    if (selectedIds.size === 0) {
      setImportError(t("backup.selectAtLeastOne"));
      setConfirmReplace(false);
      return;
    }
    setImportBusy(true);
    setImportError(null);
    try {
      const result = await bridge.importAccounts(
        filePath,
        filePassword ? filePassword : null,
        recoveryCode.trim() ? recoveryCode.trim() : null,
        mode,
        [...selectedIds],
      );
      onAccountsChange(result.accounts);
      setSummary(result.summary);
      setFilePassword("");
      setRecoveryCode("");
      setPreview(null);
      setSelectedIds(new Set());
      onNotify("success", t("backup.imported", { ...result.summary }));
      setConfirmReplace(false);
    } catch (caught) {
      setConfirmReplace(false);
      setImportError(describeError(caught, t));
    } finally {
      setImportBusy(false);
    }
  }

  function startImport() {
    setImportError(null);
    if (!preview) {
      setImportError(t("backup.previewFirst"));
      return;
    }
    if (selectedIds.size === 0) {
      setImportError(t("backup.selectAtLeastOne"));
      return;
    }
    if (mode === "replace") {
      setConfirmReplace(true);
      return;
    }
    void executeImport();
  }

  function toggleSelected(userId: number) {
    setSelectedIds((previous) => {
      const next = new Set(previous);
      if (next.has(userId)) {
        next.delete(userId);
      } else {
        next.add(userId);
      }
      return next;
    });
  }

  async function backUpNow() {
    setBackupBusy(true);
    try {
      const status = await bridge.runAutoBackupNow();
      setAutoStatus(status);
      onNotify("success", t("backup.autoSaved"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setBackupBusy(false);
    }
  }

  const lastBackupText = autoStatus?.lastBackupAt
    ? t("backup.autoLast", { time: new Date(autoStatus.lastBackupAt).toLocaleString(lang) })
    : t("backup.autoNone");

  return (
    <div className="flex flex-col gap-4">
      <section className="panel" aria-labelledby="backup-auto-heading">
        <div className="panel-header">
          <h2 id="backup-auto-heading" className="panel-title">
            {t("backup.autoTitle")}
          </h2>
        </div>
        <div className="flex flex-wrap items-center gap-3 p-4">
          {autoStatus?.folder ? (
            <p className="min-w-[200px] flex-1 text-xs text-muted">
              {lastBackupText} · {t("backup.autoCount", { count: autoStatus.count })}
            </p>
          ) : (
            <p className="min-w-[200px] flex-1 text-xs text-muted">
              {t("backup.autoNotConfigured")}
            </p>
          )}
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void backUpNow()}
            disabled={backupBusy || !autoStatus?.folder}
          >
            {backupBusy ? <Spinner /> : <IconDownload size={14} />}
            {t("backup.backUpNow")}
          </button>
        </div>
      </section>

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
          <form className="flex flex-col gap-4 p-4" onSubmit={(event) => void loadPreview(event)}>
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
                <button type="button" className="btn" onClick={() => void pickFile()} disabled={previewBusy || importBusy}>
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
            <div className="field">
              <label className="field-label" htmlFor="backup-import-recovery">
                {t("backup.recoveryInput")}
              </label>
              <input
                id="backup-import-recovery"
                className="input font-mono"
                value={recoveryCode}
                onChange={(event) => setRecoveryCode(event.target.value)}
                placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
                autoComplete="off"
                spellCheck={false}
              />
              <p className="field-hint">{t("backup.recoveryInputHint")}</p>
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
            <div className="flex flex-wrap gap-2">
              <button type="submit" className="btn" disabled={previewBusy || importBusy}>
                {previewBusy ? <Spinner /> : null}
                {t("backup.previewButton")}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                disabled={!preview || importBusy || selectedIds.size === 0}
                onClick={startImport}
              >
                {importBusy ? <Spinner /> : <IconUpload size={15} />}
                {importBusy
                  ? t("backup.importWorking")
                  : t("backup.importSelected", { count: selectedIds.size })}
              </button>
            </div>
          </form>
        </section>
      </div>

      {preview ? (
        <section className="panel" aria-labelledby="backup-preview-heading">
          <div className="panel-header">
            <h2 id="backup-preview-heading" className="panel-title">
              {t("backup.previewTitle", { count: preview.accounts.length })}
            </h2>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                className="btn btn-sm"
                onClick={() =>
                  setSelectedIds(
                    allSelected
                      ? new Set()
                      : new Set(preview.accounts.map((account) => account.userId)),
                  )
                }
              >
                {allSelected ? t("accounts.selectNone") : t("accounts.selectAll")}
              </button>
            </div>
          </div>
          <div className="p-4">
            {preview.skipped > 0 ? (
              <p className="mb-3 text-xs text-muted">
                {t("backup.previewSkipped", { count: preview.skipped })}
              </p>
            ) : null}
            <div className="preview-table-wrap">
              <table className="preview-table">
                <thead>
                  <tr>
                    <th scope="col">{t("backup.previewSelect")}</th>
                    <th scope="col">{t("backup.previewAccount")}</th>
                    <th scope="col">{t("accounts.group")}</th>
                    <th scope="col">{t("backup.previewStatus")}</th>
                  </tr>
                </thead>
                <tbody>
                  {preview.accounts.map((account) => (
                    <tr key={account.userId}>
                      <td>
                        <input
                          type="checkbox"
                          checked={selectedIds.has(account.userId)}
                          onChange={() => toggleSelected(account.userId)}
                          aria-label={`${t("accounts.selectAccount")} ${account.alias || account.username}`}
                        />
                      </td>
                      <td>
                        <span className="block text-sm font-medium">
                          {account.alias || account.username}
                        </span>
                        <span className="block text-xs text-muted">@{account.username}</span>
                      </td>
                      <td className="text-xs text-muted">{account.group}</td>
                      <td>
                        <span className={`badge ${account.exists ? "badge-expired" : "badge-healthy"}`}>
                          {account.exists
                            ? t("backup.previewReplaces")
                            : t("backup.previewNew")}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>
      ) : null}

      {backupRecoveryCode ? (
        <RecoveryKeyModal
          code={backupRecoveryCode}
          title={t("backup.recoveryTitle")}
          onClose={() => setBackupRecoveryCode(null)}
        />
      ) : null}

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

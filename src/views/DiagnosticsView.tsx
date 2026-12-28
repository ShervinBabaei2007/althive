import { useCallback, useEffect, useState } from "react";

import { bridge } from "../bridge";
import { chooseDiagnosticsDestination } from "../dialogs";
import { IconCopy, IconDownload, IconRefresh } from "../components/icons";
import { Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import type { CapabilityReport } from "../types";

type NotifyKind = "success" | "error" | "info";

interface DiagnosticsViewProps {
  capabilities: CapabilityReport;
  simpleMode: boolean;
  onCapabilitiesChange: (report: CapabilityReport) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
}

export function DiagnosticsView({
  capabilities,
  simpleMode,
  onCapabilitiesChange,
  onNotify,
}: DiagnosticsViewProps) {
  const { t } = useT();
  const [report, setReport] = useState<CapabilityReport>(capabilities);
  const [text, setText] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const loadReport = useCallback(() => {
    Promise.all([bridge.getCapabilities(), bridge.getDiagnosticsText()])
      .then(([nextReport, reportText]) => {
        setReport(nextReport);
        setText(reportText);
        setError(null);
        onCapabilitiesChange(nextReport);
      })
      .catch((caught: unknown) => {
        setError(describeError(caught, t));
      })
      .finally(() => {
        setLoading(false);
      });
  }, [onCapabilitiesChange, t]);

  useEffect(() => {
    loadReport();
  }, [loadReport]);

  function refresh() {
    setLoading(true);
    setError(null);
    loadReport();
  }

  async function copyReport() {
    try {
      await navigator.clipboard.writeText(text);
      onNotify("success", t("diag.reportCopied"));
    } catch {
      onNotify("error", t("diag.copyFailed"));
    }
  }

  async function saveReport() {
    setSaving(true);
    try {
      const destination = await chooseDiagnosticsDestination();
      if (!destination) {
        return;
      }
      await bridge.exportDiagnostics(destination);
      onNotify("success", t("diag.reportSaved"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setSaving(false);
    }
  }

  const works = (value: boolean) => (
    <span className={`badge ${value ? "badge-healthy" : "badge-neutral"}`}>
      {value ? t("diag.works") : t("diag.notAvailable")}
    </span>
  );

  return (
    <div className="flex flex-col gap-4">
      {error ? <Notice kind="error">{error}</Notice> : null}

      <section className="panel" aria-labelledby="diagnostics-capabilities-heading">
        <div className="panel-header">
          <h2 id="diagnostics-capabilities-heading" className="panel-title">
            {t("diag.overview")}
          </h2>
          <button type="button" className="btn btn-sm" onClick={refresh} disabled={loading}>
            {loading ? <Spinner /> : <IconRefresh size={14} />}
            {t("diag.refresh")}
          </button>
        </div>
        <div className="flex flex-col gap-3 p-4">
          <dl className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="rounded-lg border border-line bg-surface-2 p-3">
              <dt className="text-xs text-muted">{t("diag.process")}</dt>
              <dd className="mt-1">{works(report.processMonitoring)}</dd>
            </div>
            <div className="rounded-lg border border-line bg-surface-2 p-3">
              <dt className="text-xs text-muted">{t("diag.windows")}</dt>
              <dd className="mt-1">{works(report.windowManagement)}</dd>
            </div>
            <div className="rounded-lg border border-line bg-surface-2 p-3">
              <dt className="text-xs text-muted">{t("diag.launcher")}</dt>
              <dd className="mt-1 font-medium">
                {report.launcherKind ?? (
                  <span className="text-muted">{t("diag.notDetected")}</span>
                )}
              </dd>
            </div>
            <div className="rounded-lg border border-line bg-surface-2 p-3">
              <dt className="text-xs text-muted">{t("diag.vault")}</dt>
              <dd className="mt-1">
                <span
                  className={`badge ${report.vaultInitialized ? "badge-healthy" : "badge-neutral"}`}
                >
                  {report.vaultInitialized ? t("diag.savedSafely") : t("diag.notSetUp")}
                </span>
              </dd>
            </div>
          </dl>

          <details className="more-panel">
            <summary>{t("diag.moreDetails")}</summary>
            <div className="more-panel-body">
              <dl className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <div>
                  <dt className="text-xs text-muted">{t("diag.version")}</dt>
                  <dd className="mt-0.5 text-sm font-medium">{report.appVersion}</dd>
                </div>
                <div>
                  <dt className="text-xs text-muted">{t("diag.platform")}</dt>
                  <dd className="mt-0.5 text-sm font-medium">{report.platform}</dd>
                </div>
                <div>
                  <dt className="text-xs text-muted">{t("diag.arch")}</dt>
                  <dd className="mt-0.5 text-sm font-medium">{report.arch}</dd>
                </div>
              </dl>
            </div>
          </details>
        </div>
      </section>

      {!simpleMode ? (
        <section className="panel" aria-labelledby="diagnostics-report-heading">
          <div className="panel-header">
            <h2 id="diagnostics-report-heading" className="panel-title">
              {t("diag.report")}
            </h2>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void copyReport()}
                disabled={loading || !text}
              >
                <IconCopy size={14} />
                {t("diag.copyReport")}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void saveReport()}
                disabled={loading || saving || !text}
              >
                {saving ? <Spinner /> : <IconDownload size={14} />}
                {t("diag.saveReport")}
              </button>
            </div>
          </div>
          <div className="flex flex-col gap-2 p-4">
            <p className="text-xs text-muted">{t("diag.reportHint")}</p>
            {loading ? (
              <Spinner label={t("diag.loading")} />
            ) : (
              <pre className="report-pre">{text}</pre>
            )}
          </div>
        </section>
      ) : null}
    </div>
  );
}

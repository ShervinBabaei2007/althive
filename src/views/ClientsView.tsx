import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { bridge } from "../bridge";
import { IconClients, IconClientWindow, IconRefresh } from "../components/icons";
import { EmptyState, Notice, Spinner } from "../components/ui";
import { formatCpu, formatMemory, formatTime } from "../format";
import { describeError, useT } from "../i18n";
import type {
  AppSettings,
  CapabilityReport,
  ClientWindow,
  RunningClient,
} from "../types";

type NotifyKind = "success" | "error" | "info";

interface ClientsViewProps {
  capabilities: CapabilityReport;
  settings: AppSettings;
  onNotify: (kind: NotifyKind, message: string) => void;
}

export function ClientsView({ capabilities, settings, onNotify }: ClientsViewProps) {
  const { t, lang } = useT();
  const [clients, setClients] = useState<RunningClient[]>([]);
  const [windows, setWindows] = useState<ClientWindow[]>([]);
  const [windowsFailed, setWindowsFailed] = useState(false);
  const [loading, setLoading] = useState(capabilities.processMonitoring);
  const [hasLoaded, setHasLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastScan, setLastScan] = useState<Date | null>(null);
  const inFlight = useRef(false);

  const scan = useCallback(() => {
    if (inFlight.current) {
      return;
    }
    inFlight.current = true;
    (async () => {
      const nextClients = await bridge.scanClients();
      let nextWindows: ClientWindow[] = [];
      let windowsFailed = false;
      if (capabilities.windowManagement) {
        try {
          nextWindows = await bridge.listWindows();
        } catch {
          windowsFailed = true;
        }
      }
      return { nextClients, nextWindows, windowsFailed };
    })()
      .then(({ nextClients, nextWindows, windowsFailed }) => {
        setClients(nextClients);
        setError(null);
        setLastScan(new Date());
        setWindows(nextWindows);
        setWindowsFailed(windowsFailed);
      })
      .catch((caught: unknown) => {
        setError(describeError(caught, t));
      })
      .finally(() => {
        inFlight.current = false;
        setLoading(false);
        setHasLoaded(true);
      });
  }, [capabilities.windowManagement, t]);

  useEffect(() => {
    if (!capabilities.processMonitoring) {
      return;
    }
    scan();
    const seconds = Math.max(1, Math.min(60, settings.clientRefreshSeconds));
    const timer = window.setInterval(scan, seconds * 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [capabilities.processMonitoring, scan, settings.clientRefreshSeconds]);

  function refreshNow() {
    if (!inFlight.current) {
      setLoading(true);
    }
    scan();
  }

  const windowsByPid = useMemo(() => {
    const map = new Map<number, ClientWindow[]>();
    for (const window of windows) {
      const existing = map.get(window.pid) ?? [];
      existing.push(window);
      map.set(window.pid, existing);
    }
    return map;
  }, [windows]);

  async function focusWindow(window: ClientWindow) {
    try {
      await bridge.focusWindow(window.id);
      onNotify("success", t("clients.focused"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    }
  }

  if (!capabilities.processMonitoring) {
    return <Notice kind="warning">{t("clients.unsupported")}</Notice>;
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="toolbar">
        <button type="button" className="btn btn-primary" onClick={refreshNow} disabled={loading}>
          {loading ? <Spinner /> : <IconRefresh size={15} />}
          {t("clients.scan")}
        </button>
        <span className="text-xs text-muted">
          {t("clients.auto", { seconds: settings.clientRefreshSeconds })}
        </span>
        {lastScan ? (
          <span className="text-xs text-muted">
            {t("clients.lastScan", { time: formatTime(lastScan, lang) })}
          </span>
        ) : null}
        {hasLoaded ? (
          <span className="ml-auto text-xs text-muted" role="status">
            {t("clients.summary", { count: clients.length })}
          </span>
        ) : null}
      </div>

      {(!capabilities.windowManagement || windowsFailed) ? (
        <Notice kind="info">{t("clients.windowsUnavailable")}</Notice>
      ) : null}
      {error ? <Notice kind="error">{error}</Notice> : null}

      {loading && !hasLoaded ? (
        <div className="panel flex justify-center py-10">
          <Spinner label={t("app.loadingShort")} />
        </div>
      ) : hasLoaded && clients.length === 0 ? (
        <div className="panel">
          <EmptyState
            icon={<IconClients size={26} />}
            title={t("clients.empty")}
            hint={t("clients.emptyHint")}
          />
        </div>
      ) : (
        <div className="client-grid">
          {clients.map((client) => {
            const matchedWindows = windowsByPid.get(client.pid) ?? [];
            const [primaryWindow, ...otherWindows] = matchedWindows;
            const primaryTitle =
              (primaryWindow?.title || primaryWindow?.id) ?? t("clients.windowFallback");
            return (
              <article key={client.pid} className="client-card">
                <div className="account-card-top">
                  <span className="big-action-icon">
                    <IconClients size={22} />
                  </span>
                  <div className="account-card-info">
                    <div className="client-card-title">{primaryTitle}</div>
                  </div>
                  {primaryWindow ? (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => void focusWindow(primaryWindow)}
                      aria-label={`${t("clients.focus")} ${primaryWindow.title || primaryWindow.id}`}
                    >
                      <IconClientWindow size={14} />
                      {t("clients.focus")}
                    </button>
                  ) : null}
                </div>

                {otherWindows.length > 0 ? (
                  <div className="flex flex-col gap-1.5">
                    {otherWindows.map((window) => (
                      <div key={window.id} className="client-window-row">
                        <span
                          className="min-w-0 flex-1 truncate text-sm"
                          title={window.title}
                        >
                          {window.title || window.id}
                        </span>
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => void focusWindow(window)}
                          aria-label={`${t("clients.focus")} ${window.title || window.id}`}
                        >
                          <IconClientWindow size={14} />
                          {t("clients.focus")}
                        </button>
                      </div>
                    ))}
                  </div>
                ) : null}

                {matchedWindows.length === 0 ? (
                  <p className="client-card-hint">{t("clients.windowNone")}</p>
                ) : null}

                <details className="more-panel">
                  <summary>{t("clients.moreDetails")}</summary>
                  <div className="more-panel-body">
                    <dl className="grid grid-cols-2 gap-x-4 gap-y-2 text-sm">
                      <div>
                        <dt className="text-xs text-muted">{t("clients.colProcess")}</dt>
                        <dd className="font-medium">{client.name}</dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted">{t("clients.colPid")}</dt>
                        <dd className="font-mono text-xs">{client.pid}</dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted">{t("clients.colCpu")}</dt>
                        <dd className="tabular-nums">{formatCpu(client.cpuPercent)}</dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted">{t("clients.colMemory")}</dt>
                        <dd className="tabular-nums">{formatMemory(client.memoryBytes)}</dd>
                      </div>
                    </dl>
                  </div>
                </details>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}

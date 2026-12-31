import { useEffect, useState } from "react";

import { bridge } from "../bridge";
import { ReleaseNotes } from "../components/UpdateModals";
import { IconUpdates } from "../components/icons";
import { Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import { parseChangelog, type ChangelogSection } from "../changelog";

type HistoryState =
  | { status: "loading" }
  | { status: "ready"; sections: ChangelogSection[] }
  | { status: "error"; message: string };

interface UpdatesViewProps {
  currentVersion: string;
}

/** Lists every release from the bundled changelog, so it works offline. */
export function UpdatesView({ currentVersion }: UpdatesViewProps) {
  const { t } = useT();
  const [state, setState] = useState<HistoryState>({ status: "loading" });
  const [reloadToken, setReloadToken] = useState(0);

  useEffect(() => {
    let cancelled = false;
    bridge
      .getChangelog()
      .then((text) => {
        if (!cancelled) {
          setState({ status: "ready", sections: parseChangelog(text) });
        }
      })
      .catch((caught) => {
        if (!cancelled) {
          setState({ status: "error", message: describeError(caught, t) });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [reloadToken, t]);

  const current = currentVersion.trim().replace(/^v/i, "");
  // An empty "Unreleased" section is hidden until it has notes.
  const sections = state.status === "ready" ? state.sections.filter((section) => section.notes.length > 0) : [];

  return (
    <div className="flex flex-col gap-4">
      <div className="hero-card">
        <span className="hero-icon">
          <IconUpdates size={28} />
        </span>
        <div>
          <h2 className="hero-title">{t("view.updates")}</h2>
          <p className="hero-text">{t("view.updates.subtitle")}</p>
        </div>
      </div>

      {state.status === "loading" ? (
        <div className="panel p-4">
          <Spinner label={t("app.loading")} />
        </div>
      ) : null}

      {state.status === "error" ? (
        <Notice
          kind="error"
          action={
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                setState({ status: "loading" });
                setReloadToken((value) => value + 1);
              }}
            >
              {t("app.retry")}
            </button>
          }
        >
          {state.message}
        </Notice>
      ) : null}

      {state.status === "ready" ? (
        sections.length === 0 ? (
          <p className="text-sm text-muted">{t("view.updates.empty")}</p>
        ) : (
          <div className="changelog-list">
            {sections.map((section) => {
              const headingId = `release-${section.version.replace(/[^a-zA-Z0-9-]/g, "-")}`;
              const isCurrent =
                !section.unreleased &&
                section.version.replace(/^v/i, "") === current;
              return (
                <section key={section.version} className="panel" aria-labelledby={headingId}>
                  <div className="panel-header">
                    <div className="changelog-heading">
                      <h2 id={headingId} className="panel-title">
                        {section.unreleased ? t("view.updates.unreleased") : `v${section.version}`}
                      </h2>
                      {section.date ? <span className="text-xs text-muted">{section.date}</span> : null}
                    </div>
                    {isCurrent ? (
                      <span className="changelog-current">{t("view.updates.current")}</span>
                    ) : null}
                  </div>
                  <div className="p-4">
                    <ReleaseNotes notes={section.notes} scroll={false} />
                  </div>
                </section>
              );
            })}
          </div>
        )
      ) : null}
    </div>
  );
}

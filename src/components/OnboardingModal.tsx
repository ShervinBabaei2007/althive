import { useEffect, useId, useState, type ComponentType } from "react";

import { useT, type TranslationKey } from "../i18n";
import type { ViewKey } from "../types";
import {
  IconAccounts,
  IconBackup,
  IconCheck,
  IconClients,
  IconDashboard,
  IconDiagnostics,
  IconGames,
  IconSettings,
  IconShield,
  IconX,
  type IconProps,
} from "./icons";

interface OnboardingStep {
  Icon: ComponentType<IconProps>;
  /** Page shown behind the guide while this step is open. */
  view: ViewKey;
  /** Nav label of that page, omitted on the final summary step. */
  pageKey?: TranslationKey;
  titleKey: TranslationKey;
  bodyKey: TranslationKey;
  tipKey: TranslationKey;
}

const STEPS: OnboardingStep[] = [
  {
    Icon: IconDashboard,
    view: "dashboard",
    pageKey: "nav.dashboard",
    titleKey: "onboarding.step1Title",
    bodyKey: "onboarding.step1Body",
    tipKey: "onboarding.step1Tip",
  },
  {
    Icon: IconAccounts,
    view: "accounts",
    pageKey: "nav.accounts",
    titleKey: "onboarding.step2Title",
    bodyKey: "onboarding.step2Body",
    tipKey: "onboarding.step2Tip",
  },
  {
    Icon: IconGames,
    view: "games",
    pageKey: "nav.games",
    titleKey: "onboarding.step3Title",
    bodyKey: "onboarding.step3Body",
    tipKey: "onboarding.step3Tip",
  },
  {
    Icon: IconClients,
    view: "clients",
    pageKey: "nav.clients",
    titleKey: "onboarding.step4Title",
    bodyKey: "onboarding.step4Body",
    tipKey: "onboarding.step4Tip",
  },
  {
    Icon: IconBackup,
    view: "backup",
    pageKey: "nav.backup",
    titleKey: "onboarding.step5Title",
    bodyKey: "onboarding.step5Body",
    tipKey: "onboarding.step5Tip",
  },
  {
    Icon: IconSettings,
    view: "settings",
    pageKey: "nav.settings",
    titleKey: "onboarding.step6Title",
    bodyKey: "onboarding.step6Body",
    tipKey: "onboarding.step6Tip",
  },
  {
    Icon: IconShield,
    view: "safety",
    pageKey: "nav.safety",
    titleKey: "onboarding.step7Title",
    bodyKey: "onboarding.step7Body",
    tipKey: "onboarding.step7Tip",
  },
  {
    Icon: IconDiagnostics,
    view: "diagnostics",
    pageKey: "nav.diagnostics",
    titleKey: "onboarding.step8Title",
    bodyKey: "onboarding.step8Body",
    tipKey: "onboarding.step8Tip",
  },
  {
    Icon: IconCheck,
    view: "dashboard",
    titleKey: "onboarding.step9Title",
    bodyKey: "onboarding.step9Body",
    tipKey: "onboarding.step9Tip",
  },
];

interface OnboardingModalProps {
  onClose: () => void;
  /** Switches the workspace to the page explained by the current step. */
  onNavigate: (view: ViewKey) => void;
}

/** Docked first-run guide that explains each page without covering it. */
export function OnboardingModal({ onClose, onNavigate }: OnboardingModalProps) {
  const { t } = useT();
  const titleId = useId();
  const [step, setStep] = useState(0);
  const current = STEPS[step]!;
  const Icon = current.Icon;
  const isLast = step === STEPS.length - 1;

  useEffect(() => {
    onNavigate(current.view);
  }, [current.view, onNavigate]);

  return (
    <aside
      className="onboarding-bar"
      role="region"
      aria-labelledby={titleId}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <span className="onboarding-icon" aria-hidden="true">
        <Icon size={18} />
      </span>
      <div className="onboarding-bar-body min-w-0 flex-1">
        <p className="onboarding-bar-meta">
          <span id={titleId}>{t("onboarding.title")}</span>
          {current.pageKey ? (
            <span>{t("onboarding.pageLabel", { page: t(current.pageKey) })}</span>
          ) : null}
          <span>{t("onboarding.progress", { current: step + 1, total: STEPS.length })}</span>
        </p>
        <p className="onboarding-step-title">{t(current.titleKey)}</p>
        <p className="onboarding-step-body">{t(current.bodyKey)}</p>
        <p className="onboarding-tip">
          <strong>{t("onboarding.tryIt")}</strong> {t(current.tipKey)}
        </p>
      </div>
      <div className="onboarding-bar-controls">
        <button
          type="button"
          className="btn btn-ghost btn-icon btn-sm"
          onClick={onClose}
          aria-label={t("app.close")}
        >
          <IconX size={15} />
        </button>
        <div className="onboarding-bar-nav">
          {step > 0 ? (
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => setStep((value) => Math.max(0, value - 1))}
            >
              {t("onboarding.back")}
            </button>
          ) : null}
          <button
            type="button"
            className="btn btn-sm btn-primary"
            onClick={() => (isLast ? onClose() : setStep((value) => value + 1))}
          >
            {isLast ? t("onboarding.done") : t("onboarding.next")}
          </button>
        </div>
      </div>
    </aside>
  );
}

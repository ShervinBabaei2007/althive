import { useEffect, useId, useRef, type ReactNode } from "react";

import { passwordStrength } from "../passwordPolicy";
import { comboKeycaps } from "../shortcuts";
import { useT } from "../i18n";
import { IconAlert, IconCheck, IconInfo, IconX } from "./icons";

const STRENGTH_LABEL_KEYS = [
  "lock.strengthWeak",
  "lock.strengthFair",
  "lock.strengthGood",
  "lock.strengthStrong",
  "lock.strengthBest",
] as const;

/** Local-only passphrase strength feedback; nothing leaves the computer. */
export function StrengthMeter({ password }: { password: string }) {
  const { t } = useT();
  const score = passwordStrength(password);
  if (!password) {
    return null;
  }
  return (
    <div className="strength-meter" aria-live="polite">
      <div className="strength-bars" aria-hidden="true">
        {[0, 1, 2, 3].map((index) => (
          <span
            key={index}
            className={`strength-bar ${index < score ? `strength-bar-${score}` : ""}`}
          />
        ))}
      </div>
      <span className="strength-label">
        {t(STRENGTH_LABEL_KEYS[score] ?? "lock.strengthWeak")}
      </span>
    </div>
  );
}

/** Renders a shortcut as visible key caps, for example [Ctrl] [Alt] [C]. */
export function KeyCombo({
  combo,
  platform,
  size = "md",
}: {
  combo: string;
  platform?: string;
  size?: "sm" | "md" | "lg";
}) {
  const keys = comboKeycaps(combo, platform);
  if (keys.length === 0) {
    return null;
  }
  return (
    <span className={`key-combo key-combo-${size}`}>
      {keys.map((key, index) => (
        <kbd key={`${key}-${index}`} className="shortcut-key">
          {key}
        </kbd>
      ))}
    </span>
  );
}

export function Spinner({ label }: { label?: string }) {
  return (
    <span className="inline-flex items-center gap-2 text-muted">
      <span className="spinner" aria-hidden="true" />
      {label ? <span className="text-sm">{label}</span> : null}
    </span>
  );
}

export function Notice({
  kind = "info",
  children,
  action,
}: {
  kind?: "info" | "error" | "success" | "warning";
  children: ReactNode;
  action?: ReactNode;
}) {
  const Icon = kind === "success" ? IconCheck : kind === "warning" ? IconAlert : IconInfo;
  return (
    <div className={`notice notice-${kind}`} role={kind === "error" ? "alert" : "status"}>
      <Icon size={17} className="notice-icon" />
      <div className="min-w-0 flex-1">{children}</div>
      {action}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  hint,
  action,
}: {
  icon?: ReactNode;
  title: string;
  hint?: string;
  action?: ReactNode;
}) {
  return (
    <div className="empty-state">
      {icon ? <div className="empty-icon">{icon}</div> : null}
      <p className="empty-title">{title}</p>
      {hint ? <p className="empty-hint">{hint}</p> : null}
      {action ? <div className="mt-4">{action}</div> : null}
    </div>
  );
}

interface ModalProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  size?: "default" | "wide";
}

export function Modal({ title, onClose, children, footer, size = "default" }: ModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const { t } = useT();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) {
      return;
    }
    if (typeof dialog.showModal === "function") {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else {
      dialog.setAttribute("open", "");
    }
    return () => {
      if (typeof dialog.close === "function" && dialog.open) {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    };
  }, []);

  return (
    <dialog
      ref={dialogRef}
      className={`modal ${size === "wide" ? "modal-wide" : ""}`}
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <div className="modal-body">
        <header className="modal-header">
          <h2 id={titleId} className="modal-title">
            {title}
          </h2>
          <button type="button" className="btn btn-ghost btn-icon" onClick={onClose} aria-label={t("app.close")}>
            <IconX size={17} />
          </button>
        </header>
        <div className="modal-content">{children}</div>
        {footer ? <footer className="modal-footer">{footer}</footer> : null}
      </div>
    </dialog>
  );
}

interface ConfirmModalProps {
  title: string;
  body: string;
  confirmLabel: string;
  cancelLabel?: string;
  danger?: boolean;
  busy?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

export function ConfirmModal({
  title,
  body,
  confirmLabel,
  cancelLabel,
  danger = false,
  busy = false,
  onConfirm,
  onClose,
}: ConfirmModalProps) {
  const { t } = useT();
  return (
    <Modal
      title={title}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {cancelLabel ?? t("app.cancel")}
          </button>
          <button
            type="button"
            className={`btn ${danger ? "btn-danger-solid" : "btn-primary"}`}
            onClick={onConfirm}
            disabled={busy}
          >
            {busy ? <Spinner /> : null}
            {confirmLabel}
          </button>
        </>
      }
    >
      <p className="text-sm leading-relaxed text-muted">{body}</p>
    </Modal>
  );
}

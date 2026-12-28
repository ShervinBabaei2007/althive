import {
  memo,
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
} from "react";

import { bridge } from "../bridge";
import { AccountFormModal } from "../components/modals";
import {
  IconAccounts,
  IconAlert,
  IconCheck,
  IconInfo,
  IconMoreHorizontal,
  IconPlay,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconShield,
} from "../components/icons";
import { ConfirmModal, EmptyState, Notice, Spinner } from "../components/ui";
import { displayNameOf, formatRelative, initialsOf } from "../format";
import { describeError, useT } from "../i18n";
import type { AccountSummary, ValidationBatchResult } from "../types";

type NotifyKind = "success" | "error" | "info";

interface AccountsViewProps {
  accounts: AccountSummary[];
  simpleMode: boolean;
  openAddSignal: number;
  onAccountsChange: (accounts: AccountSummary[]) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
  /** Opens the shared Play sheet with this account preselected. */
  onPlayAccount: (account: AccountSummary) => void;
  /** Opens the shared account-key update dialog. */
  onOpenKeyDialog: (account: AccountSummary) => void;
  /** No-login path; `null` opens the Roblox home. */
  onOpenInRoblox: (placeId: number | null) => void;
}

interface MoreMenuProps {
  name: string;
  showCheck: boolean;
  onEdit: () => void;
  onUpdateKey: () => void;
  onCheck: () => void;
  onRemove: () => void;
}

/** Labeled dropdown replacing the old icon-only edit and trash buttons. */
function MoreMenu({ name, showCheck, onEdit, onUpdateKey, onCheck, onRemove }: MoreMenuProps) {
  const { t } = useT();
  const [open, setOpen] = useState(false);
  const wrapper = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    function onPointerDown(event: Event) {
      if (wrapper.current && !wrapper.current.contains(event.target as Node)) {
        setOpen(false);
      }
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setOpen(false);
      }
    }
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  function run(action: () => void) {
    setOpen(false);
    action();
  }

  return (
    <div className="relative" ref={wrapper}>
      <button
        type="button"
        className="btn btn-sm"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`${t("accounts.more")} ${name}`}
        onClick={() => setOpen((value) => !value)}
      >
        <IconMoreHorizontal size={16} />
      </button>
      {open ? (
        <div className="menu-dropdown" role="menu" aria-label={`${t("accounts.more")} ${name}`}>
          <button type="button" role="menuitem" onClick={() => run(onEdit)}>
            {t("accounts.menuEdit")}
          </button>
          <button type="button" role="menuitem" onClick={() => run(onUpdateKey)}>
            {t("accounts.menuUpdateKey")}
          </button>
          {showCheck ? (
            <button type="button" role="menuitem" onClick={() => run(onCheck)}>
              {t("accounts.checkLogin")}
            </button>
          ) : null}
          <button
            type="button"
            role="menuitem"
            className="menu-item-danger"
            onClick={() => run(onRemove)}
          >
            {t("accounts.menuRemove")}
          </button>
        </div>
      ) : null}
    </div>
  );
}

interface AccountCardProps {
  account: AccountSummary;
  validating: boolean;
  language: string;
  onPlay: (account: AccountSummary) => void;
  onEdit: (account: AccountSummary) => void;
  onValidate: (account: AccountSummary) => void;
  onRemove: (account: AccountSummary) => void;
  onUpdateKey: (account: AccountSummary) => void;
}

const AccountCard = memo(function AccountCard({
  account,
  validating,
  language,
  onPlay,
  onEdit,
  onValidate,
  onRemove,
  onUpdateKey,
}: AccountCardProps) {
  const { t } = useT();
  const name = displayNameOf(account);
  const subtitle =
    account.displayName && account.displayName !== account.username
      ? `${account.username} · ${account.displayName}`
      : account.username;
  const lastPlayed = formatRelative(account.lastUsedAt, language);

  const statusBadge =
    account.health === "healthy" ? (
      <span className="badge badge-healthy">
        <IconCheck size={12} />
        {t("accounts.health.healthy")}
      </span>
    ) : account.health === "expired" ? (
      <span className="badge badge-expired">
        <IconAlert size={12} />
        {t("accounts.health.expired")}
      </span>
    ) : (
      <span className="badge badge-unchecked">
        <IconInfo size={12} />
        {t("accounts.health.unchecked")}
      </span>
    );

  return (
    <article className="account-card">
      <div className="account-card-top">
        <span className="avatar">{initialsOf(account)}</span>
        <div className="account-card-info">
          <div className="account-card-name">{name}</div>
          <div className="account-card-meta">
            @{subtitle}
            {account.group ? ` · ${account.group}` : ""}
          </div>
          <div className="account-card-badges">{statusBadge}</div>
        </div>
      </div>

      {account.description ? (
        <p className="truncate text-xs text-muted">{account.description}</p>
      ) : null}
      <p className="text-xs text-faint">
        {lastPlayed
          ? t("accounts.lastPlayed", { time: lastPlayed })
          : t("accounts.notPlayedYet")}
      </p>

      <div className="account-card-actions">
        {account.health === "expired" ? (
          <>
            <button
              type="button"
              className="btn btn-primary flex-1"
              onClick={() => onUpdateKey(account)}
              aria-label={`${t("accounts.fixLogin")} ${name}`}
            >
              <IconShield size={14} />
              {t("accounts.fixLogin")}
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => onPlay(account)}
              aria-label={`${t("accounts.launch")} ${name}`}
            >
              <IconPlay size={14} />
              {t("accounts.launch")}
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className="btn btn-primary flex-1"
              onClick={() => onPlay(account)}
              aria-label={`${t("accounts.launch")} ${name}`}
            >
              <IconPlay size={14} />
              {t("accounts.launch")}
            </button>
            {account.health === "unchecked" ? (
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onValidate(account)}
                disabled={validating}
                aria-label={`${t("accounts.checkLogin")} ${name}`}
              >
                {validating ? <Spinner /> : <IconShield size={14} />}
                {validating ? t("accounts.validating") : t("accounts.checkLogin")}
              </button>
            ) : null}
          </>
        )}
        <MoreMenu
          name={name}
          showCheck={account.health !== "unchecked"}
          onEdit={() => onEdit(account)}
          onUpdateKey={() => onUpdateKey(account)}
          onCheck={() => onValidate(account)}
          onRemove={() => onRemove(account)}
        />
      </div>
    </article>
  );
});

export function AccountsView({
  accounts,
  simpleMode,
  openAddSignal,
  onAccountsChange,
  onNotify,
  onPlayAccount,
  onOpenKeyDialog,
  onOpenInRoblox,
}: AccountsViewProps) {
  const { t, lang } = useT();
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [groupFilter, setGroupFilter] = useState("all");
  const [formModal, setFormModal] = useState<
    { mode: "add" } | { mode: "edit"; account: AccountSummary } | null
  >(() => (openAddSignal > 0 ? { mode: "add" } : null));
  const [removeTarget, setRemoveTarget] = useState<AccountSummary | null>(null);
  const [removeBusy, setRemoveBusy] = useState(false);
  const [validatingIds, setValidatingIds] = useState<ReadonlySet<number>>(new Set());
  const [validatingAll, setValidatingAll] = useState(false);

  const groups = useMemo(
    () => Array.from(new Set(accounts.map((account) => account.group).filter(Boolean))).sort(),
    [accounts],
  );

  const activeGroupFilter =
    groupFilter === "all" || groups.includes(groupFilter) ? groupFilter : "all";

  const filtered = useMemo(() => {
    const needle = deferredQuery.trim().toLowerCase();
    return accounts.filter((account) => {
      if (activeGroupFilter !== "all" && account.group !== activeGroupFilter) {
        return false;
      }
      if (!needle) {
        return true;
      }
      return (
        [account.alias, account.username, account.displayName, account.group, account.description]
          .join(" ")
          .toLowerCase()
          .includes(needle)
      );
    });
  }, [accounts, activeGroupFilter, deferredQuery]);

  const mergeValidation = useCallback(
    (result: ValidationBatchResult) => {
      if (result.accounts.length === 0) {
        return;
      }
      const updates = new Map(result.accounts.map((account) => [account.userId, account]));
      onAccountsChange(
        accounts.map((account) => updates.get(account.userId) ?? account),
      );
    },
    [accounts, onAccountsChange],
  );

  const handleValidationOutcome = useCallback(
    (result: ValidationBatchResult) => {
      const failedIds = new Set(result.failures.map((failure) => failure.userId));
      const checked = result.accounts.filter((account) => !failedIds.has(account.userId));
      const ready = checked.filter((account) => account.health === "healthy").length;
      const needsFix = checked.filter((account) => account.health === "expired").length;
      if (checked.length > 0) {
        onNotify("success", t("accounts.checkSummary", { ready, needsFix }));
      }
      if (result.failures.length === 1 && checked.length === 0) {
        onNotify(
          "error",
          t("accounts.validationSingleFailed", { message: result.failures[0]?.message ?? "" }),
        );
      } else if (result.failures.length > 0) {
        onNotify("error", t("accounts.validationFailed", { count: result.failures.length }));
      }
    },
    [onNotify, t],
  );

  const validateAll = useCallback(async () => {
    setValidatingAll(true);
    try {
      const result = await bridge.validateAccounts();
      mergeValidation(result);
      handleValidationOutcome(result);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setValidatingAll(false);
    }
  }, [handleValidationOutcome, mergeValidation, onNotify, t]);

  const validateOne = useCallback(
    async (account: AccountSummary) => {
      setValidatingIds((previous) => new Set(previous).add(account.userId));
      try {
        const result = await bridge.validateAccounts([account.userId]);
        mergeValidation(result);
        handleValidationOutcome(result);
      } catch (caught) {
        onNotify("error", describeError(caught, t));
      } finally {
        setValidatingIds((previous) => {
          const next = new Set(previous);
          next.delete(account.userId);
          return next;
        });
      }
    },
    [handleValidationOutcome, mergeValidation, onNotify, t],
  );

  const handleEditClick = useCallback(
    (account: AccountSummary) => setFormModal({ mode: "edit", account }),
    [],
  );
  const handleRemoveClick = useCallback((account: AccountSummary) => setRemoveTarget(account), []);

  async function confirmRemove() {
    if (!removeTarget) {
      return;
    }
    setRemoveBusy(true);
    try {
      await bridge.removeAccount(removeTarget.userId);
      onAccountsChange(accounts.filter((account) => account.userId !== removeTarget.userId));
      onNotify("success", t("accounts.removed"));
      setRemoveTarget(null);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setRemoveBusy(false);
    }
  }

  function handleSearchSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
  }

  const openAddModal = () => setFormModal({ mode: "add" });

  return (
    <div className="flex flex-col gap-4">
      <div className="toolbar">
        <div className="search-box min-w-[210px] flex-1">
          <IconSearch size={17} />
          <form onSubmit={handleSearchSubmit} role="search">
            <input
              className="input"
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("accounts.searchPlaceholder")}
              aria-label={t("accounts.searchPlaceholder")}
            />
          </form>
        </div>
        {groups.length > 0 ? (
          <select
            className="select w-auto min-w-[160px]"
            value={activeGroupFilter}
            onChange={(event) => setGroupFilter(event.target.value)}
            aria-label={t("accounts.groupFilter")}
          >
            <option value="all">{t("accounts.allGroups")}</option>
            {groups.map((group) => (
              <option key={group} value={group}>
                {group}
              </option>
            ))}
          </select>
        ) : null}
        <button
          type="button"
          className="btn"
          onClick={validateAll}
          disabled={validatingAll || accounts.length === 0}
        >
          {validatingAll ? <Spinner /> : <IconRefresh size={16} />}
          {t("accounts.validateAll")}
        </button>
        <button type="button" className="btn btn-primary" onClick={openAddModal}>
          <IconPlus size={17} />
          {t("accounts.add")}
        </button>
      </div>

      {validatingAll ? <Notice kind="info">{t("accounts.validating")}</Notice> : null}

      {filtered.length === 0 ? (
        <div className="panel">
          <EmptyState
            icon={<IconAccounts size={26} />}
            title={accounts.length === 0 ? t("accounts.emptyTitle") : t("accounts.empty")}
            hint={accounts.length === 0 ? t("accounts.emptyHintFirst") : t("accounts.emptyHint")}
            action={
              accounts.length === 0 ? (
                <div className="flex flex-wrap justify-center gap-2">
                  <button type="button" className="btn btn-primary" onClick={openAddModal}>
                    <IconPlus size={16} />
                    {t("accounts.add")}
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => onOpenInRoblox(null)}
                  >
                    <IconPlay size={14} />
                    {t("dash.justWantToPlay")}
                  </button>
                </div>
              ) : undefined
            }
          />
        </div>
      ) : (
        <div className="account-grid">
          {filtered.map((account) => (
            <AccountCard
              key={account.userId}
              account={account}
              validating={validatingIds.has(account.userId) || validatingAll}
              language={lang}
              onPlay={onPlayAccount}
              onEdit={handleEditClick}
              onValidate={validateOne}
              onRemove={handleRemoveClick}
              onUpdateKey={onOpenKeyDialog}
            />
          ))}
        </div>
      )}

      {formModal ? (
        <AccountFormModal
          mode={formModal.mode}
          account={formModal.mode === "edit" ? formModal.account : undefined}
          existingGroups={groups}
          simpleMode={simpleMode}
          onClose={() => setFormModal(null)}
          onOpenInRoblox={() => onOpenInRoblox(null)}
          onSaved={(saved, mode) => {
            if (mode === "add") {
              onAccountsChange([...accounts, saved]);
              onNotify("success", t("accounts.saved"));
            } else {
              onAccountsChange(
                accounts.map((account) => (account.userId === saved.userId ? saved : account)),
              );
              onNotify("success", t("accounts.updated"));
            }
          }}
        />
      ) : null}

      {removeTarget ? (
        <ConfirmModal
          title={t("accounts.removeTitle")}
          body={t("accounts.removeBody", { name: displayNameOf(removeTarget) })}
          confirmLabel={t("accounts.removeConfirm")}
          danger
          busy={removeBusy}
          onConfirm={() => {
            void confirmRemove();
          }}
          onClose={() => setRemoveTarget(null)}
        />
      ) : null}
    </div>
  );
}
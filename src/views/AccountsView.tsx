import {
  memo,
  useCallback,
  useDeferredValue,
  useMemo,
  useState,
  type FormEvent,
} from "react";

import { bridge } from "../bridge";
import { AccountFormModal, LaunchTargetModal } from "../components/modals";
import {
  IconAccounts,
  IconEdit,
  IconPlay,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconShield,
  IconTrash,
} from "../components/icons";
import { ConfirmModal, EmptyState, Notice, Spinner } from "../components/ui";
import { displayNameOf, formatDateTime, initialsOf } from "../format";
import { describeError, useT } from "../i18n";
import type {
  AccountSummary,
  GameLibraryData,
  LaunchRequest,
  ValidationBatchResult,
} from "../types";

type NotifyKind = "success" | "error" | "info";

interface AccountsViewProps {
  accounts: AccountSummary[];
  library: GameLibraryData;
  openAddSignal: number;
  onAccountsChange: (accounts: AccountSummary[]) => void;
  onLibraryChange: (library: GameLibraryData) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
  onLaunch: (request: LaunchRequest) => void;
}

interface AccountRowProps {
  account: AccountSummary;
  validating: boolean;
  language: string;
  onLaunch: (account: AccountSummary) => void;
  onEdit: (account: AccountSummary) => void;
  onValidate: (account: AccountSummary) => void;
  onRemove: (account: AccountSummary) => void;
}

const AccountRow = memo(function AccountRow({
  account,
  validating,
  language,
  onLaunch,
  onEdit,
  onValidate,
  onRemove,
}: AccountRowProps) {
  const { t } = useT();
  const name = displayNameOf(account);
  const healthClass =
    account.health === "healthy"
      ? "badge-healthy"
      : account.health === "expired"
        ? "badge-expired"
        : "badge-unchecked";

  return (
    <tr className="account-row">
      <td>
        <div className="flex items-center gap-2.5">
          <span className="avatar">{initialsOf(account)}</span>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="truncate text-sm font-medium text-ink">{name}</span>
              {account.stale ? (
                <span className="badge badge-neutral" title={t("accounts.staleHint")}>
                  {t("accounts.stale")}
                </span>
              ) : null}
            </div>
            <div className="truncate text-xs text-muted">
              @{account.username}
              {account.displayName && account.displayName !== account.username
                ? ` · ${account.displayName}`
                : ""}
              {account.description ? ` · ${account.description}` : ""}
            </div>
          </div>
        </div>
      </td>
      <td>
        <span className="badge badge-neutral">{account.group || t("accounts.groupPlaceholder")}</span>
      </td>
      <td>
        <span className={`badge ${healthClass}`}>{t(`accounts.health.${account.health}`)}</span>
      </td>
      <td className="whitespace-nowrap text-xs text-muted">
        {account.lastUsedAt ? formatDateTime(account.lastUsedAt, language) : t("app.never")}
      </td>
      <td>
        <div className="row-actions">
          <button
            type="button"
            className="btn btn-sm btn-primary"
            onClick={() => onLaunch(account)}
            aria-label={`${t("accounts.launch")} ${name}`}
          >
            <IconPlay size={13} />
            {t("accounts.launch")}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => onValidate(account)}
            disabled={validating}
            aria-label={`${t("accounts.validate")} ${name}`}
          >
            {validating ? <Spinner /> : <IconShield size={14} />}
            {t("accounts.validate")}
          </button>
          <button
            type="button"
            className="btn btn-sm btn-ghost btn-icon"
            onClick={() => onEdit(account)}
            aria-label={`${t("accounts.edit")} ${name}`}
            title={t("accounts.edit")}
          >
            <IconEdit size={15} />
          </button>
          <button
            type="button"
            className="btn btn-sm btn-ghost btn-icon"
            onClick={() => onRemove(account)}
            aria-label={`${t("accounts.remove")} ${name}`}
            title={t("accounts.remove")}
          >
            <IconTrash size={15} />
          </button>
        </div>
      </td>
    </tr>
  );
});

export function AccountsView({
  accounts,
  library,
  openAddSignal,
  onAccountsChange,
  onLibraryChange,
  onNotify,
  onLaunch,
}: AccountsViewProps) {
  const { t, lang } = useT();
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [groupFilter, setGroupFilter] = useState("all");
  const [formModal, setFormModal] = useState<
    { mode: "add" } | { mode: "edit"; account: AccountSummary } | null
  >(() => (openAddSignal > 0 ? { mode: "add" } : null));
  const [launchAccount, setLaunchAccount] = useState<AccountSummary | null>(null);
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
      return [account.alias, account.username, account.displayName, account.group, account.description]
        .join(" ")
        .toLowerCase()
        .includes(needle);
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
      const validatedCount = result.accounts.filter(
        (account) => !failedIds.has(account.userId),
      ).length;
      if (validatedCount > 0) {
        onNotify("success", t("accounts.validationDone", { ok: validatedCount }));
      }
      if (result.failures.length === 1 && validatedCount === 0) {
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

  const handleLaunchClick = useCallback((account: AccountSummary) => setLaunchAccount(account), []);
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

  return (
    <div className="flex flex-col gap-4">
      <div className="toolbar">
        <div className="search-box min-w-[210px] flex-1">
          <IconSearch size={16} />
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
        <select
          className="select w-auto min-w-[150px]"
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
        <button
          type="button"
          className="btn"
          onClick={validateAll}
          disabled={validatingAll || accounts.length === 0}
        >
          {validatingAll ? <Spinner /> : <IconRefresh size={15} />}
          {t("accounts.validateAll")}
        </button>
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => setFormModal({ mode: "add" })}
        >
          <IconPlus size={16} />
          {t("accounts.add")}
        </button>
      </div>

      {validatingAll ? (
        <Notice kind="info">{t("accounts.validating")}</Notice>
      ) : null}

      <div className="panel table-scroll">
        {filtered.length === 0 ? (
          <EmptyState
            icon={<IconAccounts size={20} />}
            title={accounts.length === 0 ? t("accounts.emptyHint") : t("accounts.empty")}
            action={
              accounts.length === 0 ? (
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => setFormModal({ mode: "add" })}
                >
                  <IconPlus size={16} />
                  {t("accounts.add")}
                </button>
              ) : undefined
            }
          />
        ) : (
          <table className="data-table min-w-[760px]">
            <thead>
              <tr>
                <th>{t("accounts.colAccount")}</th>
                <th>{t("accounts.colGroup")}</th>
                <th>{t("accounts.colHealth")}</th>
                <th>{t("accounts.colLastUsed")}</th>
                <th className="text-right">{t("accounts.colActions")}</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((account) => (
                <AccountRow
                  key={account.userId}
                  account={account}
                  validating={validatingIds.has(account.userId) || validatingAll}
                  language={lang}
                  onLaunch={handleLaunchClick}
                  onEdit={handleEditClick}
                  onValidate={validateOne}
                  onRemove={handleRemoveClick}
                />
              ))}
            </tbody>
          </table>
        )}
      </div>

      {formModal ? (
        <AccountFormModal
          mode={formModal.mode}
          account={formModal.mode === "edit" ? formModal.account : undefined}
          existingGroups={groups}
          onClose={() => setFormModal(null)}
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

      {launchAccount ? (
        <LaunchTargetModal
          account={launchAccount}
          library={library}
          onClose={() => setLaunchAccount(null)}
          onLibraryChange={onLibraryChange}
          onLaunch={onLaunch}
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

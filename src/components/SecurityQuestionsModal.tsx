import { useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { describeError, useT } from "../i18n";
import { SECURITY_QUESTIONS } from "../securityQuestions";
import { Modal, Notice, Spinner } from "./ui";

interface SecurityQuestionsModalProps {
  /** True when questions already exist, which changes the submit label. */
  configured: boolean;
  /** Verified passphrase from unlock; hides the current-passphrase field. */
  password?: string;
  /** Shown automatically right after unlock or vault creation. */
  onboarding?: boolean;
  onClose: () => void;
  onDone: () => void;
}

export function SecurityQuestionsModal({
  configured,
  password,
  onboarding = false,
  onClose,
  onDone,
}: SecurityQuestionsModalProps) {
  const { t } = useT();
  const [current, setCurrent] = useState("");
  const [selections, setSelections] = useState<string[]>(["", "", ""]);
  const [answers, setAnswers] = useState<string[]>(["", "", ""]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function updateAt(
    index: number,
    value: string,
    setter: (updater: (previous: string[]) => string[]) => void,
  ) {
    setter((previous) => previous.map((item, itemIndex) => (itemIndex === index ? value : item)));
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    const passphrase = password ?? current;
    if (!passphrase) {
      setError(t("lock.passwordRequired"));
      return;
    }
    if (selections.some((id) => !id)) {
      setError(t("security.pickQuestion"));
      return;
    }
    if (new Set(selections).size !== selections.length) {
      setError(t("security.duplicateQuestion"));
      return;
    }
    for (const answer of answers) {
      const trimmed = answer.trim();
      if (!trimmed) {
        setError(t("security.answersRequired"));
        return;
      }
      if (trimmed.length < 2) {
        setError(t("security.answerTooShort"));
        return;
      }
    }
    setBusy(true);
    try {
      await bridge.setSecurityQuestions(
        passphrase,
        selections.map((questionId, index) => ({ questionId, answer: answers[index] ?? "" })),
      );
      onDone();
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title={t("security.modalTitle")}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {onboarding ? t("security.skip") : t("app.cancel")}
          </button>
          <button
            type="submit"
            form="security-questions-form"
            className="btn btn-primary"
            disabled={busy}
          >
            {busy ? <Spinner /> : null}
            {configured ? t("security.change") : t("security.setup")}
          </button>
        </>
      }
    >
      <form
        id="security-questions-form"
        className="flex flex-col gap-4"
        onSubmit={handleSubmit}
        noValidate
      >
        {error ? <Notice kind="error">{error}</Notice> : null}
        {onboarding ? <Notice kind="warning">{t("security.onboardingWarning")}</Notice> : null}
        <p className="text-xs text-muted">
          {onboarding ? t("security.onboardingHint") : t("security.modalHint")}
        </p>
        {password === undefined ? (
          <div className="field">
            <label className="field-label" htmlFor="security-current-password">
              {t("security.currentPassword")}
            </label>
            <input
              id="security-current-password"
              className="input"
              type="password"
              value={current}
              onChange={(event) => {
                setCurrent(event.target.value);
                if (error) {
                  setError(null);
                }
              }}
              autoComplete="current-password"
              autoFocus
            />
          </div>
        ) : null}
        {selections.map((selected, index) => (
          <div key={index} className="flex flex-col gap-2">
            <div className="field">
              <label className="field-label" htmlFor={`security-question-${index}`}>
                {t("security.questionLabel", { n: index + 1 })}
              </label>
              <select
                id={`security-question-${index}`}
                className="select"
                value={selected}
                autoFocus={password !== undefined && index === 0}
                onChange={(event) => updateAt(index, event.target.value, setSelections)}
              >
                <option value="">{t("security.pickQuestion")}</option>
                {SECURITY_QUESTIONS.filter(
                  (question) => question.id === selected || !selections.includes(question.id),
                ).map((question) => (
                  <option key={question.id} value={question.id}>
                    {t(question.labelKey)}
                  </option>
                ))}
              </select>
            </div>
            <div className="field">
              <label className="field-label" htmlFor={`security-answer-${index}`}>
                {t("security.answerLabel")}
              </label>
              <input
                id={`security-answer-${index}`}
                className="input"
                value={answers[index] ?? ""}
                onChange={(event) => updateAt(index, event.target.value, setAnswers)}
                autoComplete="off"
                spellCheck={false}
              />
            </div>
          </div>
        ))}
      </form>
    </Modal>
  );
}

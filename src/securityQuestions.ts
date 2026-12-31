import type { TranslationKey } from "./i18n";

export interface SecurityQuestionDef {
  id: string;
  labelKey: TranslationKey;
}

/** Question pool; IDs match `crates/althive-core/src/security_questions.rs`. */
export const SECURITY_QUESTIONS: SecurityQuestionDef[] = [
  { id: "first_pet", labelKey: "security.question.first_pet" },
  { id: "childhood_street", labelKey: "security.question.childhood_street" },
  { id: "favorite_teacher", labelKey: "security.question.favorite_teacher" },
  { id: "first_job", labelKey: "security.question.first_job" },
  { id: "favorite_food", labelKey: "security.question.favorite_food" },
  { id: "childhood_nickname", labelKey: "security.question.childhood_nickname" },
  { id: "first_car", labelKey: "security.question.first_car" },
  { id: "favorite_book", labelKey: "security.question.favorite_book" },
];

export function questionLabelKey(id: string): TranslationKey {
  return (
    SECURITY_QUESTIONS.find((question) => question.id === id)?.labelKey ??
    "security.question.first_pet"
  );
}

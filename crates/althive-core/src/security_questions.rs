//! Bank-style security questions used to reset a forgotten vault passphrase.
//!
//! Only question IDs are stored in the vault envelope; answers are never stored.
//! The answers derive a key that unwraps a copy of the vault data key.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Question IDs offered by the app; wording lives in the frontend translations.
pub const QUESTIONS: &[&str] = &[
    "first_pet",
    "childhood_street",
    "favorite_teacher",
    "first_job",
    "favorite_food",
    "childhood_nickname",
    "first_car",
    "favorite_book",
];

pub const REQUIRED_QUESTIONS: usize = 3;
const MIN_ANSWER_CHARS: usize = 2;
const MAX_ANSWER_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityAnswer {
    pub question_id: String,
    pub answer: String,
}

/// Validates the chosen question IDs and returns them in a stable sorted order.
pub fn validate_question_ids(ids: &[String]) -> Result<Vec<String>, CoreError> {
    if ids.len() != REQUIRED_QUESTIONS {
        return Err(CoreError::InvalidInput(
            "Choose three security questions".into(),
        ));
    }
    let mut sorted = ids.to_vec();
    sorted.sort();
    sorted.dedup();
    if sorted.len() != ids.len() {
        return Err(CoreError::InvalidInput(
            "Choose three different security questions".into(),
        ));
    }
    for id in &sorted {
        if !QUESTIONS.contains(&id.as_str()) {
            return Err(CoreError::InvalidInput(
                "One of the security questions is not supported".into(),
            ));
        }
    }
    Ok(sorted)
}

/// Trims, collapses whitespace, and lowercases an answer for comparison.
pub fn normalize_answer(raw: &str) -> Result<String, CoreError> {
    if raw
        .chars()
        .any(|character| character.is_control() && !character.is_whitespace())
    {
        return Err(CoreError::InvalidInput(
            "The answer contains unsupported characters".into(),
        ));
    }
    let normalized = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let count = normalized.chars().count();
    if !(MIN_ANSWER_CHARS..=MAX_ANSWER_CHARS).contains(&count) {
        return Err(CoreError::InvalidInput(format!(
            "Answers must be between {MIN_ANSWER_CHARS} and {MAX_ANSWER_CHARS} characters"
        )));
    }
    Ok(normalized)
}

/// A validated set of exactly three answers in canonical form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedAnswers {
    /// Question IDs in sorted order.
    pub question_ids: Vec<String>,
    /// Canonical text used to derive the recovery key.
    pub canonical: String,
}

pub fn normalize_answers(answers: &[SecurityAnswer]) -> Result<NormalizedAnswers, CoreError> {
    let ids: Vec<String> = answers
        .iter()
        .map(|answer| answer.question_id.clone())
        .collect();
    let question_ids = validate_question_ids(&ids)?;

    let mut pairs: Vec<(String, String)> = Vec::with_capacity(answers.len());
    for answer in answers {
        pairs.push((
            answer.question_id.clone(),
            normalize_answer(&answer.answer)?,
        ));
    }
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    let canonical = pairs
        .iter()
        .map(|(id, answer)| format!("{id}={answer}"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(NormalizedAnswers {
        question_ids,
        canonical,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(id: &str, value: &str) -> SecurityAnswer {
        SecurityAnswer {
            question_id: id.into(),
            answer: value.into(),
        }
    }

    #[test]
    fn answers_are_normalized_for_comparison() {
        assert_eq!(normalize_answer("  My   Dog  ").unwrap(), "my dog");
        assert_eq!(normalize_answer("blue house").unwrap(), "blue house");
        assert!(normalize_answer("a").is_err());
        assert!(normalize_answer("").is_err());
        assert!(normalize_answer(&"a".repeat(MAX_ANSWER_CHARS + 1)).is_err());
        assert!(normalize_answer("bad\u{0007}answer").is_err());
    }

    #[test]
    fn exactly_three_distinct_supported_questions_are_required() {
        assert!(validate_question_ids(&["first_pet".into(), "first_job".into()]).is_err());
        assert!(validate_question_ids(&[
            "first_pet".into(),
            "first_pet".into(),
            "first_job".into()
        ])
        .is_err());
        assert!(validate_question_ids(&[
            "first_pet".into(),
            "first_job".into(),
            "not_a_question".into()
        ])
        .is_err());
        let sorted = validate_question_ids(&[
            "first_job".into(),
            "first_pet".into(),
            "favorite_food".into(),
        ])
        .unwrap();
        assert_eq!(sorted, vec!["favorite_food", "first_job", "first_pet"]);
    }

    #[test]
    fn canonical_form_ignores_order_case_and_spacing() {
        let left = normalize_answers(&[
            answer("first_pet", "  Rex "),
            answer("first_job", "Bakery"),
            answer("favorite_food", "Pizza"),
        ])
        .unwrap();
        let right = normalize_answers(&[
            answer("favorite_food", "pizza"),
            answer("first_pet", "rex"),
            answer("first_job", "  bakery  "),
        ])
        .unwrap();
        assert_eq!(left, right);
        assert_eq!(
            left.canonical,
            "favorite_food=pizza\nfirst_job=bakery\nfirst_pet=rex"
        );
    }
}

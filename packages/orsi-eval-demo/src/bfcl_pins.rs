//! Single home for the documented BFCL v3 simple dataset identity.
//!
//! `bfcl_fetch` (download) and `tool_suite` (verification) must agree on the
//! same revision, file names and SHA-256 values. Defining them once here keeps
//! a pin update from silently changing only one side.

/// Documented BFCL v3 simple pin: Hugging Face revision plus both file hashes.
pub const PINNED_REVISION: &str = "61fc0608cfd831fcfbbaa676ebdfef0ed963eeda";
pub const PINNED_QUESTIONS_SHA256: &str =
    "fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158";
pub const PINNED_POSSIBLE_ANSWER_SHA256: &str =
    "2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee";

pub const QUESTIONS_FILE: &str = "BFCL_v3_simple.json";
pub const ANSWERS_FILE: &str = "possible_answer/BFCL_v3_simple.json";
pub const SHA256SUMS_FILE: &str = "SHA256SUMS";
pub const REVISION_FILE: &str = "REVISION";

/// The two dataset files, in report order.
pub const FILES: [&str; 2] = [QUESTIONS_FILE, ANSWERS_FILE];

/// Hugging Face dataset base URL; the pinned revision is appended per fetch.
pub const HF_DATASET_URL: &str =
    "https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard";

/// A Hugging Face revision is a 40-character hexadecimal commit id. The fetch
/// URL embeds it directly, so non-hex input is rejected before it reaches curl.
pub fn is_pinned_revision(revision: &str) -> bool {
    revision.len() == 40
        && revision
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_constants_are_documented_hex() {
        assert!(is_pinned_revision(PINNED_REVISION));
        assert_eq!(PINNED_QUESTIONS_SHA256.len(), 64);
        assert_eq!(PINNED_POSSIBLE_ANSWER_SHA256.len(), 64);
        assert!(
            PINNED_QUESTIONS_SHA256
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        );
        assert!(
            PINNED_POSSIBLE_ANSWER_SHA256
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        );
        assert!(!is_pinned_revision("main"));
        assert!(!is_pinned_revision("../../etc/passwd"));
    }

    #[test]
    fn file_names_are_relative_and_distinct() {
        assert_eq!(FILES, [QUESTIONS_FILE, ANSWERS_FILE]);
        assert_ne!(QUESTIONS_FILE, ANSWERS_FILE);
        assert!(!SHA256SUMS_FILE.contains('/'));
        assert!(!REVISION_FILE.contains('/'));
    }
}

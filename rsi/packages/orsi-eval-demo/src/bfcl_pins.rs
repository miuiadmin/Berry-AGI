//! Single home for the documented BFCL v3 dataset identities.
//!
//! `bfcl_fetch` (download) and `tool_suite` (verification) agree on the same
//! revision, file names and SHA-256 values. The bundled dataset catalog repeats
//! the `multiple`/`live-simple` values for acquisition metadata; the
//! `catalog_bfcl_entries_match_bfcl_pins` integration test asserts every
//! catalog revision, file path and SHA-256 equals [`BfclCategory::pin`], so a
//! one-sided update fails the test suite instead of silently making
//! catalog-fetched bytes report `pin_verified=false`.
//!
//! Four categories are pinned: the builtin `simple` split, the `multiple`
//! split (2-4 candidate functions per question, one expected call in
//! `possible_answer`), the `live-simple` split (single function per question,
//! like `simple` but a different file name and content pin) and the `parallel`
//! split (one question function and 2-8 expected calls in `possible_answer`).

use serde::{Deserialize, Serialize};

/// Documented BFCL v3 simple pin: Hugging Face revision plus both file hashes.
pub const PINNED_REVISION: &str = "61fc0608cfd831fcfbbaa676ebdfef0ed963eeda";
pub const PINNED_QUESTIONS_SHA256: &str =
    "fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158";
pub const PINNED_POSSIBLE_ANSWER_SHA256: &str =
    "2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee";

pub const QUESTIONS_FILE: &str = "BFCL_v3_simple.json";
pub const ANSWERS_FILE: &str = "possible_answer/BFCL_v3_simple.json";
pub const MULTIPLE_QUESTIONS_FILE: &str = "BFCL_v3_multiple.json";
pub const MULTIPLE_ANSWERS_FILE: &str = "possible_answer/BFCL_v3_multiple.json";
pub const LIVE_SIMPLE_QUESTIONS_FILE: &str = "BFCL_v3_live_simple.json";
pub const LIVE_SIMPLE_ANSWERS_FILE: &str = "possible_answer/BFCL_v3_live_simple.json";
pub const PARALLEL_QUESTIONS_FILE: &str = "BFCL_v3_parallel.json";
pub const PARALLEL_ANSWERS_FILE: &str = "possible_answer/BFCL_v3_parallel.json";

pub const MULTIPLE_QUESTIONS_SHA256: &str =
    "aef168155ebd74b7ac2401198b201343bc7d16d7a3d7e0d4e6d8ee82c6969b2a";
pub const MULTIPLE_POSSIBLE_ANSWER_SHA256: &str =
    "244e00ce9395df948bcafc7bee64e8f9c87ef70887587d83cae45b13699f3047";
pub const LIVE_SIMPLE_QUESTIONS_SHA256: &str =
    "b398743e6c0dfd2a87cee97a3bc1b9b90b81edc228c3153a820a93b51186fc00";
pub const LIVE_SIMPLE_POSSIBLE_ANSWER_SHA256: &str =
    "4a1988780cdd8a723967587614cb84a9f53aa5d6fd37f83c78a0dd7acc2f3d15";
pub const PARALLEL_QUESTIONS_SHA256: &str =
    "fad375d68295776efb63e5aa331dd884f8635e7bb50e05908113c74f14281c3c";
pub const PARALLEL_POSSIBLE_ANSWER_SHA256: &str =
    "3af54bf04e5b7640b03a9b6a82440f52474feb24b398f94435fd2b155c7727de";

pub const SHA256SUMS_FILE: &str = "SHA256SUMS";
pub const REVISION_FILE: &str = "REVISION";

/// The two dataset files, in report order.
pub const FILES: [&str; 2] = [QUESTIONS_FILE, ANSWERS_FILE];

/// Hugging Face dataset base URL; the pinned revision is appended per fetch.
pub const HF_DATASET_URL: &str =
    "https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard";

/// Selectable BFCL v3 tool-suite category. The serialized form is the CLI
/// value: `simple`, `multiple`, `live-simple`, `parallel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BfclCategory {
    #[default]
    Simple,
    Multiple,
    LiveSimple,
    Parallel,
}

impl BfclCategory {
    /// Parse a CLI value or a serialized category. Unknown values are `None`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "simple" => Some(Self::Simple),
            "multiple" => Some(Self::Multiple),
            "live-simple" => Some(Self::LiveSimple),
            "parallel" => Some(Self::Parallel),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Multiple => "multiple",
            Self::LiveSimple => "live-simple",
            Self::Parallel => "parallel",
        }
    }

    /// Human-readable dataset name recorded in the tool report.
    pub fn dataset_name(self) -> &'static str {
        match self {
            Self::Simple => "BFCL v3 simple",
            Self::Multiple => "BFCL v3 multiple",
            Self::LiveSimple => "BFCL v3 live simple",
            Self::Parallel => "BFCL v3 parallel",
        }
    }

    /// Scope of the derived matcher for this category. Official BFCL v3
    /// `multiple` carries exactly one expected call and selects one expected
    /// function from the 2-4 question functions; distractors are never matched.
    /// `expected_function_only` therefore names the official selection scope,
    /// not a narrowing of it. `parallel` carries 2-8 expected calls and the
    /// matcher follows the official `parallel_function_checker_no_order`
    /// greedy, order-insensitive selection.
    pub fn matching_scope(self) -> &'static str {
        match self {
            Self::Simple => "single_function",
            Self::Multiple => "expected_function_only",
            Self::LiveSimple => "single_function_live",
            Self::Parallel => "parallel_no_order_greedy",
        }
    }

    /// Dataset catalog id whose direct acquisition feeds this category.
    pub fn catalog_id(self) -> &'static str {
        match self {
            Self::Simple => "bfcl-v3-simple",
            Self::Multiple => "bfcl-v3-multiple",
            Self::LiveSimple => "bfcl-v3-live-simple",
            Self::Parallel => "bfcl-v3-parallel",
        }
    }

    /// Reverse of [`Self::catalog_id`]. Unknown catalog ids are `None`.
    pub fn from_catalog_id(id: &str) -> Option<Self> {
        [
            Self::Simple,
            Self::Multiple,
            Self::LiveSimple,
            Self::Parallel,
        ]
        .into_iter()
        .find(|category| category.catalog_id() == id)
    }

    /// Revision, file names and SHA-256 pins for this category.
    pub fn pin(self) -> BfclPin {
        match self {
            Self::Simple => SIMPLE_PIN,
            Self::Multiple => MULTIPLE_PIN,
            Self::LiveSimple => LIVE_SIMPLE_PIN,
            Self::Parallel => PARALLEL_PIN,
        }
    }

    /// Functions a question must declare for this category, as an inclusive
    /// `(minimum, maximum)` range.
    pub fn function_count_range(self) -> (usize, usize) {
        match self {
            Self::Simple | Self::LiveSimple | Self::Parallel => (1, 1),
            Self::Multiple => (2, 4),
        }
    }
}

impl std::fmt::Display for BfclCategory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One category's dataset identity: revision, both file paths and both hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BfclPin {
    pub revision: &'static str,
    pub questions_file: &'static str,
    pub answers_file: &'static str,
    pub questions_sha256: &'static str,
    pub answers_sha256: &'static str,
}

pub const SIMPLE_PIN: BfclPin = BfclPin {
    revision: PINNED_REVISION,
    questions_file: QUESTIONS_FILE,
    answers_file: ANSWERS_FILE,
    questions_sha256: PINNED_QUESTIONS_SHA256,
    answers_sha256: PINNED_POSSIBLE_ANSWER_SHA256,
};

pub const MULTIPLE_PIN: BfclPin = BfclPin {
    revision: PINNED_REVISION,
    questions_file: MULTIPLE_QUESTIONS_FILE,
    answers_file: MULTIPLE_ANSWERS_FILE,
    questions_sha256: MULTIPLE_QUESTIONS_SHA256,
    answers_sha256: MULTIPLE_POSSIBLE_ANSWER_SHA256,
};

pub const LIVE_SIMPLE_PIN: BfclPin = BfclPin {
    revision: PINNED_REVISION,
    questions_file: LIVE_SIMPLE_QUESTIONS_FILE,
    answers_file: LIVE_SIMPLE_ANSWERS_FILE,
    questions_sha256: LIVE_SIMPLE_QUESTIONS_SHA256,
    answers_sha256: LIVE_SIMPLE_POSSIBLE_ANSWER_SHA256,
};

pub const PARALLEL_PIN: BfclPin = BfclPin {
    revision: PINNED_REVISION,
    questions_file: PARALLEL_QUESTIONS_FILE,
    answers_file: PARALLEL_ANSWERS_FILE,
    questions_sha256: PARALLEL_QUESTIONS_SHA256,
    answers_sha256: PARALLEL_POSSIBLE_ANSWER_SHA256,
};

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

    #[test]
    fn category_round_trips_through_cli_and_json_strings() {
        for (category, text) in [
            (BfclCategory::Simple, "simple"),
            (BfclCategory::Multiple, "multiple"),
            (BfclCategory::LiveSimple, "live-simple"),
            (BfclCategory::Parallel, "parallel"),
        ] {
            assert_eq!(category.as_str(), text);
            assert_eq!(category.to_string(), text);
            assert_eq!(BfclCategory::parse(text), Some(category));
            let json = serde_json::to_string(&category).expect("serialize category");
            assert_eq!(json, format!("\"{text}\""));
            assert_eq!(
                serde_json::from_str::<BfclCategory>(&json).expect("deserialize category"),
                category
            );
        }
        assert_eq!(BfclCategory::default(), BfclCategory::Simple);
        assert_eq!(BfclCategory::parse("Parallel"), None);
        assert_eq!(BfclCategory::parse("Simple"), None);
    }

    #[test]
    fn category_catalog_ids_round_trip() {
        for category in [
            BfclCategory::Simple,
            BfclCategory::Multiple,
            BfclCategory::LiveSimple,
            BfclCategory::Parallel,
        ] {
            let id = category.catalog_id();
            assert_eq!(BfclCategory::from_catalog_id(id), Some(category));
        }
        assert_eq!(BfclCategory::from_catalog_id("synthetic"), None);
    }

    #[test]
    fn every_category_pin_is_distinct_and_hex() {
        let pins = [
            BfclCategory::Simple.pin(),
            BfclCategory::Multiple.pin(),
            BfclCategory::LiveSimple.pin(),
            BfclCategory::Parallel.pin(),
        ];
        for pin in pins {
            assert_eq!(pin.revision, PINNED_REVISION);
            assert_eq!(pin.questions_sha256.len(), 64);
            assert_eq!(pin.answers_sha256.len(), 64);
            assert!(
                pin.questions_sha256
                    .chars()
                    .all(|character| character.is_ascii_hexdigit())
            );
            assert!(
                pin.answers_sha256
                    .chars()
                    .all(|character| character.is_ascii_hexdigit())
            );
            assert!(pin.questions_file.ends_with(".json"));
            assert!(pin.answers_file.starts_with("possible_answer/"));
        }
        assert_ne!(
            BfclCategory::Simple.pin().questions_sha256,
            BfclCategory::Multiple.pin().questions_sha256
        );
        assert_ne!(
            BfclCategory::Multiple.pin().questions_sha256,
            BfclCategory::LiveSimple.pin().questions_sha256
        );
        assert_ne!(
            BfclCategory::LiveSimple.pin().questions_sha256,
            BfclCategory::Parallel.pin().questions_sha256
        );
        assert_eq!(BfclCategory::Simple.function_count_range(), (1, 1));
        assert_eq!(BfclCategory::Multiple.function_count_range(), (2, 4));
        assert_eq!(BfclCategory::LiveSimple.function_count_range(), (1, 1));
        assert_eq!(BfclCategory::Parallel.function_count_range(), (1, 1));
        assert_eq!(
            BfclCategory::Parallel.matching_scope(),
            "parallel_no_order_greedy"
        );
        assert_eq!(BfclCategory::Parallel.catalog_id(), "bfcl-v3-parallel");
        assert_eq!(BfclCategory::Parallel.dataset_name(), "BFCL v3 parallel");
    }
}

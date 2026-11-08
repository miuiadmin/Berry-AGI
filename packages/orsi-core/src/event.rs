//! Event envelope hashing. The hash covers every persisted field except `hash`
//! itself, plus the previous hash and a domain separator.

use crate::canonical::{canonical_json, sha256_hex};
use crate::error::Result;
use crate::types::{Event, EventDraft};
use serde_json::{Map, Value};

pub const EVENT_HASH_DOMAIN: &str = "orsi.event.v1";
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn compute_event_hash(seq: u64, prev_hash: &str, draft: &EventDraft) -> Result<String> {
    let mut map = Map::new();
    map.insert("seq".to_string(), Value::from(seq));
    map.insert("event_id".to_string(), Value::from(draft.event_id.clone()));
    map.insert(
        "event_type".to_string(),
        Value::from(draft.event_type.clone()),
    );
    map.insert("actor".to_string(), serde_json::to_value(&draft.actor)?);
    if let Some(task_id) = &draft.task_id {
        map.insert("task_id".to_string(), Value::from(task_id.clone()));
    }
    if let Some(run_id) = &draft.run_id {
        map.insert("run_id".to_string(), Value::from(run_id.clone()));
    }
    if let Some(attempt_id) = &draft.attempt_id {
        map.insert("attempt_id".to_string(), Value::from(attempt_id.clone()));
    }
    if let Some(step_id) = &draft.step_id {
        map.insert("step_id".to_string(), Value::from(step_id.clone()));
    }
    map.insert("payload".to_string(), draft.payload.clone());
    map.insert("prev_hash".to_string(), Value::from(prev_hash));
    map.insert(
        "recorded_at".to_string(),
        Value::from(draft.recorded_at.clone()),
    );
    let canonical = canonical_json(&Value::Object(map))?;
    Ok(sha256_hex(
        format!("{EVENT_HASH_DOMAIN}\n{canonical}").as_bytes(),
    ))
}

pub fn verify_event_hash(event: &Event) -> Result<bool> {
    let computed = compute_event_hash(event.seq, &event.prev_hash, &event.draft())?;
    Ok(computed == event.hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Actor;

    #[test]
    fn hash_is_stable_and_domain_separated() {
        let draft = EventDraft::new(
            "task/created",
            Actor::kernel(),
            serde_json::json!({"goal": "test"}),
        );
        let first = compute_event_hash(1, GENESIS_HASH, &draft).unwrap();
        let second = compute_event_hash(1, GENESIS_HASH, &draft).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        let other = compute_event_hash(2, GENESIS_HASH, &draft).unwrap();
        assert_ne!(first, other);
    }
}

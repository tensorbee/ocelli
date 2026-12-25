//! Merge committed annotation group operations. The consumer admits source
//! ordinals and validates the SR group before asking the replica to merge it.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::shared_presentation::{MAX_CLOCK, valid_actor};

const MAX_OPERATION_BYTES: usize = 32 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    file: u32,
    frame: u32,
    id: String,
    clock: u64,
    actor: String,
    #[serde(deserialize_with = "required_group")]
    group: Option<String>,
}

fn required_group<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::deserialize(deserializer)
}

impl Record {
    fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
            && self.clock != 0
            && self.clock <= MAX_CLOCK
            && valid_actor(&self.actor)
            && self.group.as_ref().is_none_or(|group| {
                serde_json::from_str::<serde_json::Value>(group)
                    .is_ok_and(|value| value.is_object())
            })
    }

    fn supersedes(&self, before: &Self) -> bool {
        self.file == before.file
            && self.frame == before.frame
            && match (self.group.is_none(), before.group.is_none()) {
                (true, false) => true,
                (false, true) => false,
                _ => (self.clock, &self.actor) > (before.clock, &before.actor),
            }
    }
}

/// Annotation registers keyed by tracking UID. Removal is terminal for that
/// UID for the lifetime of the replica.
#[derive(Debug)]
pub struct SharedAnnotations {
    actor: String,
    clock: u64,
    records: BTreeMap<String, Record>,
}

impl SharedAnnotations {
    /// Start an empty annotation replica with the caller's actor identity.
    #[must_use]
    pub fn new(actor: &str) -> Option<Self> {
        valid_actor(actor).then(|| Self {
            actor: actor.to_string(),
            clock: 0,
            records: BTreeMap::new(),
        })
    }

    /// Publish a local group, or a deletion, for this admitted source frame.
    /// The resulting bounded wire record can be delivered to peers.
    pub fn publish(
        &mut self,
        file: u32,
        frame: u32,
        id: &str,
        group: Option<&str>,
    ) -> Option<String> {
        if group.is_some_and(|value| value.len() > MAX_OPERATION_BYTES) {
            return None;
        }
        let record = Record {
            file,
            frame,
            id: id.to_string(),
            clock: self.clock + 1,
            actor: self.actor.clone(),
            group: group.map(ToString::to_string),
        };
        if !record.valid() {
            return None;
        }
        let encoded = serde_json::to_string(&record).ok()?;
        if encoded.len() > MAX_OPERATION_BYTES {
            return None;
        }
        self.apply(record).then_some(encoded)
    }

    /// Merge one validated, size-bounded operation. Returns whether it won.
    pub fn merge(&mut self, encoded: &str) -> bool {
        if encoded.len() > MAX_OPERATION_BYTES {
            return false;
        }
        let Ok(record) = serde_json::from_str::<Record>(encoded) else {
            return false;
        };
        record.valid() && self.apply(record)
    }

    /// Export the ordered replica state, including removals.
    #[must_use]
    pub fn snapshot(&self) -> Option<String> {
        let records: Vec<&Record> = self.records.values().collect();
        serde_json::to_string(&records).ok()
    }

    fn apply(&mut self, record: Record) -> bool {
        if self
            .records
            .get(&record.id)
            .is_some_and(|before| !record.supersedes(before))
        {
            return false;
        }
        self.clock = self.clock.max(record.clock);
        self.records.insert(record.id.clone(), record);
        true
    }
}

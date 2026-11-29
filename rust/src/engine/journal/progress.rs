//! Bounded latest-value telemetry; lifecycle facts never enter this queue.
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};

pub(super) const INTERVAL: Duration = Duration::from_millis(250);
const MAX_ENTRIES: usize = 512;
const MAX_BYTES: usize = 2 * 1024 * 1024;

pub(super) fn coalescible(kind: &str) -> bool {
    matches!(
        kind,
        "task_progress" | "program_progress" | "thread_allocations"
    )
}

pub(super) struct Entry {
    pub kind: String,
    pub data: Value,
    key: String,
    bytes: usize,
}

#[derive(Default)]
pub(super) struct Pending {
    entries: BTreeMap<String, Entry>,
    bytes: usize,
}
impl Pending {
    pub fn insert(&mut self, kind: &str, data: Value) {
        let key = format!(
            "{kind}/{}/{}/{}/{}",
            data["study"], data["member_run"], data["replicate"], data["identity"]
        );
        let bytes = serde_json::to_vec(&data)
            .map_or(MAX_BYTES + 1, |v| v.len())
            .saturating_add(key.len())
            .saturating_add(kind.len());
        if bytes > MAX_BYTES {
            return;
        }
        if let Some(previous) = self.entries.remove(&key) {
            self.bytes -= previous.bytes;
        }
        self.make_room(bytes);
        self.bytes += bytes;
        self.entries.insert(
            key.clone(),
            Entry {
                kind: kind.into(),
                data,
                key,
                bytes,
            },
        );
    }
    fn make_room(&mut self, bytes: usize) {
        while self.entries.len() >= MAX_ENTRIES || self.bytes + bytes > MAX_BYTES {
            let Some((_, previous)) = self.entries.pop_first() else {
                break;
            };
            self.bytes -= previous.bytes;
        }
    }
    pub fn take(&mut self) -> Vec<Entry> {
        self.bytes = 0;
        std::mem::take(&mut self.entries).into_values().collect()
    }
    pub fn restore(&mut self, entry: Entry) {
        // Fresh observations take precedence over a failed older write batch.
        if self.entries.contains_key(&entry.key)
            || self.entries.len() >= MAX_ENTRIES
            || self.bytes + entry.bytes > MAX_BYTES
        {
            return;
        }
        self.bytes += entry.bytes;
        self.entries.insert(entry.key.clone(), entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn latest_values_are_bounded_and_retries_cannot_replace_newer_observations() {
        let mut pending = Pending::default();
        for identity in 0..10_000 {
            pending.insert(
                "task_progress",
                json!({"identity":identity.to_string(),"replicate":0,"iteration":1}),
            );
        }
        assert!(pending.entries.len() <= MAX_ENTRIES);
        assert!(pending.bytes <= MAX_BYTES);
        let old = pending.take();
        pending.insert(
            "task_progress",
            json!({"identity":"9999","replicate":0,"iteration":2}),
        );
        for entry in old {
            pending.restore(entry);
        }
        let entries = pending.take();
        let latest = entries
            .iter()
            .find(|e| e.data["identity"] == "9999")
            .unwrap();
        assert_eq!(latest.data["iteration"], 2);
        pending.insert(
            "program_progress",
            json!({"identity":"big","stage":"x".repeat(MAX_BYTES)}),
        );
        assert!(pending.take().is_empty());
        for identity in 0..MAX_ENTRIES {
            pending.insert(
                "task_progress",
                json!({"identity":identity.to_string(),"iteration":1}),
            );
        }
        let old = pending.take();
        for identity in 0..MAX_ENTRIES {
            pending.insert(
                "task_progress",
                json!({"identity":format!("fresh-{identity}"),"iteration":2}),
            );
        }
        for entry in old {
            pending.restore(entry);
        }
        let restored = pending.take();
        assert_eq!(restored.len(), MAX_ENTRIES);
        assert!(restored.iter().all(|entry| entry.data["iteration"] == 2));
    }
}

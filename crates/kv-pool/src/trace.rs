//! Opt-in JSON-lines operation trace with checked deterministic replay.
//! Each operation records inputs, outcome and full pre/post state for auditing.
use crate::PageCache;
use radix_core::node::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    Allocate {
        request: u64,
        count: usize,
    },
    Free {
        request: u64,
        pages: Vec<u32>,
    },
    Insert {
        request: u64,
        key: Vec<u32>,
        pages: Vec<u32>,
    },
    Match {
        key: Vec<u32>,
    },
    Lock {
        node: u32,
    },
    Unlock {
        node: u32,
    },
    Evict {
        count: usize,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    version: u32,
    capacity: u32,
    sequence: usize,
    command: Command,
    outcome: String,
    before: String,
    after: String,
    /// Newly created middle nodes identify split events separately from insertion.
    splits: Vec<u32>,
}
/// Tracing owns its cache so unrecorded mutations cannot bypass the log.
/// Full snapshots prioritize auditability over log size; tracing is opt-in.
pub struct TracedCache {
    cache: PageCache,
    records: Vec<Record>,
    capacity: u32,
}
impl TracedCache {
    pub fn new(capacity: u32) -> Self {
        Self {
            cache: PageCache::new(capacity),
            records: vec![],
            capacity,
        }
    }
    pub fn cache(&self) -> &PageCache {
        &self.cache
    }
    /// Read-only validation and ownership queries do not change recency.
    pub fn execute(&mut self, command: Command) -> Result<String, String> {
        let before = format!("{:?}", self.cache);
        let old_nodes = self.cache.tree().nodes.len();
        let outcome = match &command {
            Command::Allocate { request, count } => {
                format!("{:?}", self.cache.allocate(*request, *count))
            }
            Command::Free { request, pages } => {
                format!("{:?}", self.cache.free_request(*request, pages))
            }
            Command::Insert {
                request,
                key,
                pages,
            } => format!("{:?}", self.cache.insert(*request, key, pages)),
            Command::Match { key } => format!("{:?}", self.cache.match_prefix(key)),
            Command::Lock { node } => format!("{:?}", self.cache.inc_lock(NodeId(*node))),
            Command::Unlock { node } => format!("{:?}", self.cache.dec_lock(NodeId(*node))),
            Command::Evict { count } => format!("{:?}", self.cache.evict(*count)),
        };
        self.cache.check().map_err(|e| format!("{e:?}"))?;
        let splits = (old_nodes..self.cache.tree().nodes.len())
            .filter(|&i| !self.cache.tree().nodes[i].children.is_empty())
            .map(|i| i as u32)
            .collect();
        self.records.push(Record {
            version: 1,
            capacity: self.capacity,
            sequence: self.records.len(),
            command,
            outcome: outcome.clone(),
            before,
            after: format!("{:?}", self.cache),
            splits,
        });
        Ok(outcome)
    }
    /// One operation per line, plus a separate line for every split.
    /// The operation's pre-state contains leaf pages, locks and last-access values;
    /// eviction chooses unlocked leaves by (last_access, node ID).
    pub fn json_lines(&self) -> Result<String, String> {
        let mut lines = vec![serde_json::json!({"version":1,"capacity":self.capacity}).to_string()];
        for record in &self.records {
            lines.push(serde_json::to_string(record).map_err(|e| e.to_string())?);
            for node in &record.splits {
                lines
                    .push(serde_json::json!({"split":node,"sequence":record.sequence}).to_string());
            }
        }
        lines.push(
            serde_json::json!({"end":self.records.len(),"state":format!("{:?}",self.cache)})
                .to_string(),
        );
        Ok(lines.join("\n") + "\n")
    }
    /// Replays operations and compares every outcome, split and complete state.
    /// Unknown, missing, reordered or edited records fail validation.
    pub fn replay(input: &str) -> Result<Self, String> {
        let mut lines = input.lines();
        let header: serde_json::Value = serde_json::from_str(lines.next().ok_or("missing header")?)
            .map_err(|e| e.to_string())?;
        if header["version"] != 1 {
            return Err("unsupported version".into());
        }
        let capacity = header["capacity"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("invalid capacity")?;
        let mut replay = Self::new(capacity);
        while let Some(line) = lines.next() {
            let value: serde_json::Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
            if value.get("end").is_some() {
                if value
                    != serde_json::json!({"end":replay.records.len(),"state":format!("{:?}",replay.cache)})
                    || lines.next().is_some()
                {
                    return Err("invalid trace footer".into());
                }
                return Ok(replay);
            }
            let expected: Record = serde_json::from_str(line).map_err(|e| e.to_string())?;
            if expected.version != 1
                || expected.capacity != capacity
                || expected.sequence != replay.records.len()
            {
                return Err("invalid record header".into());
            }
            replay.execute(expected.command.clone())?;
            let actual = replay.records.last().expect("operation recorded");
            if actual.before != expected.before
                || actual.after != expected.after
                || actual.outcome != expected.outcome
                || actual.splits != expected.splits
            {
                return Err(format!(
                    "replay mismatch at operation {}",
                    expected.sequence
                ));
            }
            for node in &actual.splits {
                let split: serde_json::Value =
                    serde_json::from_str(lines.next().ok_or("missing split event")?)
                        .map_err(|e| e.to_string())?;
                if split != serde_json::json!({"split":node,"sequence":actual.sequence}) {
                    return Err("split event mismatch".into());
                }
            }
        }
        Err("missing trace footer".into())
    }
}

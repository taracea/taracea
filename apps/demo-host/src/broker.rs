//! A minimal, real `fs.list` broker for the demo embedder.
//!
//! The broker is intentionally small: one operation, JSON payloads and a root
//! directory it refuses to leave. It is embedder code, not framework code:
//! operation names, payload schemas and grants never enter `taracea-core`.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};

use serde::Serialize;
use serde_json::{Value, json};
use taracea_core::prelude::*;
use taracea_host_core::Broker;

/// Maximum entries in one listing.
pub const MAX_ENTRIES: usize = 4096;

/// Maximum accepted parameter payload.
pub const MAX_PARAMS: usize = 64 * 1024;

/// Maximum audit entries kept in memory.
pub const MAX_AUDIT: usize = 256;

/// Concurrent calls the demo broker allows by default.
pub const DEFAULT_MAX_IN_FLIGHT: usize = 32;

/// A non-blocking concurrent-call budget.
///
/// The guard releases its slot on drop, so an early return or a panic in the
/// operation cannot leak the budget.
#[derive(Debug)]
pub struct CallBudget {
    max: usize,
    in_flight: AtomicUsize,
}

impl CallBudget {
    /// Creates a budget for `max` simultaneous calls.
    #[must_use]
    pub const fn new(max: usize) -> Self {
        Self {
            max,
            in_flight: AtomicUsize::new(0),
        }
    }

    /// The maximum number of simultaneous calls.
    #[must_use]
    pub const fn max(&self) -> usize {
        self.max
    }

    /// The slots currently in use.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::Relaxed)
    }

    /// Reserves one slot, or returns `None` when the budget is exhausted.
    #[must_use]
    pub fn try_acquire(&self) -> Option<CallGuard<'_>> {
        let mut current = self.in_flight.load(Ordering::Relaxed);
        loop {
            if current >= self.max {
                return None;
            }
            match self.in_flight.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(CallGuard { budget: self }),
                Err(next) => current = next,
            }
        }
    }
}

/// A reserved call slot; released on drop.
#[derive(Debug)]
pub struct CallGuard<'a> {
    budget: &'a CallBudget,
}

impl Drop for CallGuard<'_> {
    fn drop(&mut self) {
        self.budget.in_flight.fetch_sub(1, Ordering::AcqRel);
    }
}

/// One broker call as seen by the operator.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AuditEntry {
    /// Correlation id sent by the app.
    pub request: u32,
    /// Operation name.
    pub op: String,
    /// Parameter bytes received.
    pub params: usize,
    /// Result payload bytes; zero on failure.
    pub payload: usize,
    /// Stable error code, or `None` when the call succeeded.
    pub code: Option<&'static str>,
}

impl AuditEntry {
    /// Whether the call was refused or failed.
    #[must_use]
    pub const fn failed(&self) -> bool {
        self.code.is_some()
    }
}

/// A filesystem broker rooted at one directory.
#[derive(Debug)]
pub struct FilesBroker {
    root: RwLock<PathBuf>,
    audit: Mutex<VecDeque<AuditEntry>>,
    budget: CallBudget,
}

impl FilesBroker {
    /// Creates a broker over an existing directory with the default budget.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the root cannot be resolved or is not a
    /// directory.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        Self::with_budget(root, DEFAULT_MAX_IN_FLIGHT)
    }

    /// Creates a broker with an explicit concurrent-call budget.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the root cannot be resolved or is not a
    /// directory.
    pub fn with_budget(root: impl AsRef<Path>, max_in_flight: usize) -> io::Result<Self> {
        let root = root.as_ref().canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "broker root is not a directory",
            ));
        }
        Ok(Self {
            root: RwLock::new(root),
            audit: Mutex::new(VecDeque::new()),
            budget: CallBudget::new(max_in_flight),
        })
    }

    /// The concurrent-call budget.
    #[must_use]
    pub const fn budget(&self) -> &CallBudget {
        &self.budget
    }

    /// The canonical root the broker cannot leave.
    #[must_use]
    pub fn root(&self) -> PathBuf {
        self.root
            .read()
            .map(|root| root.clone())
            .unwrap_or_default()
    }

    /// Points the broker at a new root directory.
    ///
    /// The audit trail and the call budget stay with the broker.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the path cannot be resolved or is not a
    /// directory.
    pub fn set_root(&self, root: impl AsRef<Path>) -> io::Result<PathBuf> {
        let root = root.as_ref().canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "broker root is not a directory",
            ));
        }
        let mut guard = self
            .root
            .write()
            .map_err(|_| io::Error::other("broker root lock poisoned"))?;
        *guard = root.clone();
        Ok(root)
    }

    /// The recorded calls, oldest first.
    ///
    /// The trail is bounded to [`MAX_AUDIT`] entries; old calls are dropped.
    #[must_use]
    pub fn audit(&self) -> Vec<AuditEntry> {
        self.audit
            .lock()
            .map(|audit| audit.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Drops the recorded calls.
    pub fn clear_audit(&self) {
        if let Ok(mut audit) = self.audit.lock() {
            audit.clear();
        }
    }

    fn record(&self, request: &CallRequest, outcome: &Outcome) {
        let entry = AuditEntry {
            request: request.request,
            op: request.op.clone(),
            params: request.params.len(),
            payload: match outcome {
                Outcome::Ok(payload) => payload.len(),
                Outcome::Err { .. } => 0,
            },
            code: match outcome {
                Outcome::Ok(_) => None,
                Outcome::Err { code, .. } => Some(code.as_str()),
            },
        };
        if let Ok(mut audit) = self.audit.lock() {
            if audit.len() >= MAX_AUDIT {
                audit.pop_front();
            }
            audit.push_back(entry);
        }
    }

    fn list(&self, params: &[u8]) -> Outcome {
        if params.len() > MAX_PARAMS {
            return Outcome::error(ErrorCode::Invalid, "params exceed the broker limit");
        }
        let value: Value = match serde_json::from_slice(params) {
            Ok(value) => value,
            Err(error) => {
                return Outcome::error(ErrorCode::Invalid, format!("params json: {error}"));
            }
        };
        let path = match value.get("path") {
            None => ".".to_owned(),
            Some(Value::String(path)) => path.clone(),
            Some(_) => {
                return Outcome::error(ErrorCode::Invalid, "path must be a string");
            }
        };
        if path.len() > 4096 {
            return Outcome::error(ErrorCode::Invalid, "path is too long");
        }

        let root = match self.root.read() {
            Ok(root) => root.clone(),
            Err(_) => return Outcome::error(ErrorCode::Failed, "broker root lock poisoned"),
        };
        let requested = Path::new(&path);
        let candidate = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            root.join(requested)
        };
        let resolved = match candidate.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Outcome::error(ErrorCode::NotFound, format!("{path} does not exist"));
            }
            Err(error) => {
                return Outcome::error(ErrorCode::Failed, format!("resolve {path}: {error}"));
            }
        };
        if !resolved.starts_with(&root) {
            return Outcome::error(ErrorCode::Denied, format!("{path} escapes the broker root"));
        }
        if !resolved.is_dir() {
            return Outcome::error(ErrorCode::Invalid, format!("{path} is not a directory"));
        }

        let read = match std::fs::read_dir(&resolved) {
            Ok(read) => read,
            Err(error) => {
                return Outcome::error(ErrorCode::Failed, format!("read {path}: {error}"));
            }
        };
        let mut entries = Vec::new();
        for entry in read {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    return Outcome::error(ErrorCode::Failed, format!("read {path}: {error}"));
                }
            };
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) => {
                    return Outcome::error(
                        ErrorCode::Failed,
                        format!("stat {}: {error}", entry.path().display()),
                    );
                }
            };
            let dir = file_type.is_dir();
            let size = if dir {
                0
            } else {
                entry.metadata().map(|meta| meta.len()).unwrap_or(0)
            };
            entries.push(json!({
                "name": entry.file_name().to_string_lossy(),
                "size": size,
                "dir": dir,
            }));
        }
        entries.sort_by(|left, right| {
            left.get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .cmp(
                    right
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                )
        });
        let truncated = entries.len() > MAX_ENTRIES;
        entries.truncate(MAX_ENTRIES);
        let payload = json!({
            "path": path,
            "entries": entries,
            "truncated": truncated,
        });
        match serde_json::to_vec(&payload) {
            Ok(payload) => Outcome::Ok(payload),
            Err(error) => Outcome::error(ErrorCode::Failed, format!("encode listing: {error}")),
        }
    }
}

impl Broker for FilesBroker {
    fn call(&self, request: &CallRequest) -> Outcome {
        let Some(_guard) = self.budget.try_acquire() else {
            let outcome = Outcome::error(
                ErrorCode::Denied,
                format!(
                    "call budget exhausted ({} simultaneous calls)",
                    self.budget.max()
                ),
            );
            self.record(request, &outcome);
            return outcome;
        };
        let outcome = match request.op.as_str() {
            "fs.list" => self.list(&request.params),
            _ => Outcome::error(
                ErrorCode::NotFound,
                format!("unknown operation: {}", request.op),
            ),
        };
        self.record(request, &outcome);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "taracea-broker-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn request(op: &str, params: Value) -> CallRequest {
        CallRequest {
            request: 1,
            op: op.to_owned(),
            params: params.to_string().into_bytes(),
        }
    }

    fn payload(outcome: Outcome) -> Value {
        match outcome {
            Outcome::Ok(payload) => serde_json::from_slice(&payload).unwrap(),
            Outcome::Err { code, message } => panic!("{code}: {message}"),
        }
    }

    #[test]
    fn set_root_moves_the_workspace_and_keeps_the_audit() {
        let first = TempDir::new();
        let second = TempDir::new();
        std::fs::write(first.0.join("one.txt"), b"1").unwrap();
        std::fs::write(second.0.join("two.txt"), b"2").unwrap();
        let broker = FilesBroker::new(&first.0).unwrap();
        let _ = broker.call(&request("fs.list", json!({"path": "."})));
        assert_eq!(broker.audit().len(), 1);

        broker.set_root(&second.0).unwrap();
        assert_eq!(broker.root(), second.0.canonicalize().unwrap());
        let value = payload(broker.call(&request("fs.list", json!({"path": "."}))));
        let entries = value["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["name"], "two.txt");
        assert_eq!(broker.audit().len(), 2);

        let old = first.0.canonicalize().unwrap();
        let denied = broker.call(&request(
            "fs.list",
            json!({"path": old.display().to_string()}),
        ));
        assert!(
            matches!(denied, Outcome::Err { .. }),
            "the previous root is outside the new one"
        );
    }

    #[test]
    fn lists_a_directory_in_name_order() {
        let dir = TempDir::new();
        std::fs::write(dir.0.join("b.txt"), b"bb").unwrap();
        std::fs::write(dir.0.join("a.txt"), b"a").unwrap();
        std::fs::create_dir(dir.0.join("logs")).unwrap();
        let broker = FilesBroker::new(&dir.0).unwrap();

        let value = payload(broker.call(&request("fs.list", json!({"path":"."}))));
        let entries = value["entries"].as_array().unwrap();
        assert_eq!(entries[0]["name"], "a.txt");
        assert_eq!(entries[0]["size"], 1);
        assert_eq!(entries[1]["name"], "b.txt");
        assert_eq!(entries[2]["name"], "logs");
        assert_eq!(entries[2]["dir"], true);
        assert_eq!(value["truncated"], false);
    }

    #[test]
    fn unknown_operations_are_not_found() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        assert!(matches!(
            broker.call(&request("fs.remove", json!({}))),
            Outcome::Err {
                code: ErrorCode::NotFound,
                ..
            }
        ));
    }

    #[test]
    fn paths_cannot_escape_the_root() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        assert!(matches!(
            broker.call(&request("fs.list", json!({"path":".."}))),
            Outcome::Err {
                code: ErrorCode::Denied,
                ..
            }
        ));
    }

    #[test]
    fn invalid_params_and_missing_paths_fail_explicitly() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        assert!(matches!(
            broker.call(&request("fs.list", json!({"path": 7}))),
            Outcome::Err {
                code: ErrorCode::Invalid | ErrorCode::NotFound,
                ..
            }
        ));
        assert!(matches!(
            broker.call(&request("fs.list", json!({"path":"missing"}))),
            Outcome::Err {
                code: ErrorCode::NotFound,
                ..
            }
        ));
        assert!(matches!(
            broker.call(&CallRequest {
                request: 1,
                op: "fs.list".to_owned(),
                params: b"not json".to_vec(),
            }),
            Outcome::Err {
                code: ErrorCode::Invalid,
                ..
            }
        ));
    }

    #[test]
    fn calls_are_audited_with_their_outcome() {
        let dir = TempDir::new();
        std::fs::write(dir.0.join("a.txt"), b"a").unwrap();
        let broker = FilesBroker::new(&dir.0).unwrap();
        let value = payload(broker.call(&request("fs.list", json!({"path":"."}))));

        let audit = broker.audit();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].request, 1);
        assert_eq!(audit[0].op, "fs.list");
        assert!(audit[0].params > 0);
        assert_eq!(audit[0].code, None);
        assert!(!audit[0].failed());
        assert!(audit[0].payload >= value.to_string().len());
    }

    #[test]
    fn denials_and_unknown_operations_are_audited() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        let _ = broker.call(&request("fs.list", json!({"path":".."})));
        let _ = broker.call(&request("fs.remove", json!({})));

        let audit = broker.audit();
        assert_eq!(audit.len(), 2);
        assert_eq!(audit[0].code, Some("denied"));
        assert_eq!(audit[1].code, Some("not-found"));
        assert_eq!(audit[1].op, "fs.remove");
        assert!(audit.iter().all(AuditEntry::failed));
    }

    #[test]
    fn oversized_params_are_refused_before_parsing() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        let request = CallRequest {
            request: 7,
            op: "fs.list".to_owned(),
            params: vec![b' '; MAX_PARAMS + 1],
        };
        assert!(matches!(
            broker.call(&request),
            Outcome::Err {
                code: ErrorCode::Invalid,
                ..
            }
        ));

        let audit = broker.audit();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].request, 7);
        assert_eq!(audit[0].params, MAX_PARAMS + 1);
        assert_eq!(audit[0].code, Some("invalid"));
    }

    #[test]
    fn the_audit_trail_is_bounded() {
        let dir = TempDir::new();
        let broker = FilesBroker::new(&dir.0).unwrap();
        for _ in 0..(MAX_AUDIT + 5) {
            let _ = broker.call(&request("fs.remove", json!({})));
        }
        let audit = broker.audit();
        assert_eq!(audit.len(), MAX_AUDIT);
        assert_eq!(audit.last().unwrap().op, "fs.remove");

        broker.clear_audit();
        assert!(broker.audit().is_empty());
    }

    #[test]
    fn the_call_budget_is_released_on_drop() {
        let budget = CallBudget::new(2);
        let first = budget.try_acquire().unwrap();
        let second = budget.try_acquire().unwrap();
        assert_eq!(budget.in_flight(), 2);
        assert!(budget.try_acquire().is_none());

        drop(first);
        assert_eq!(budget.in_flight(), 1);
        let third = budget.try_acquire().unwrap();
        drop(second);
        drop(third);
        assert_eq!(budget.in_flight(), 0);
        assert!(budget.try_acquire().is_some());
    }

    #[test]
    fn an_exhausted_budget_denies_and_audits() {
        let dir = TempDir::new();
        std::fs::write(dir.0.join("a.txt"), b"a").unwrap();
        let broker = FilesBroker::with_budget(&dir.0, 0).unwrap();

        assert!(matches!(
            broker.call(&request("fs.list", json!({"path":"."}))),
            Outcome::Err {
                code: ErrorCode::Denied,
                ..
            }
        ));
        let audit = broker.audit();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].code, Some("denied"));
        assert!(audit[0].failed());
        assert_eq!(broker.budget().max(), 0);
    }

    #[test]
    fn a_budget_of_one_serves_and_releases() {
        let dir = TempDir::new();
        std::fs::write(dir.0.join("a.txt"), b"a").unwrap();
        let broker = FilesBroker::with_budget(&dir.0, 1).unwrap();
        assert!(matches!(
            broker.call(&request("fs.list", json!({"path":"."}))),
            Outcome::Ok(_)
        ));
        assert_eq!(broker.budget().in_flight(), 0);
    }
}

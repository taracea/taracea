//! A minimal, real `fs.list` broker for the demo embedder.
//!
//! The broker is intentionally small: one operation, JSON payloads and a root
//! directory it refuses to leave. It is embedder code, not framework code:
//! operation names, payload schemas and grants never enter `taracea-core`.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
    root: PathBuf,
    audit: Mutex<VecDeque<AuditEntry>>,
}

impl FilesBroker {
    /// Creates a broker over an existing directory.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the root cannot be resolved or is not a
    /// directory.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "broker root is not a directory",
            ));
        }
        Ok(Self {
            root,
            audit: Mutex::new(VecDeque::new()),
        })
    }

    /// The canonical root the broker cannot leave.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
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

        let requested = Path::new(&path);
        let candidate = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            self.root.join(requested)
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
        if !resolved.starts_with(&self.root) {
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
}

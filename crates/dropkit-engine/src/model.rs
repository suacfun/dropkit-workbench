use crate::registry::Step;
use crate::{Code, Problem, Result};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::SystemTime};

pub fn millis(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn now() -> u64 {
    millis(SystemTime::now())
}

#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Image,
    Video,
    Audio,
    Pdf,
    Other,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub kind: Kind,
    pub mime: String,
    pub extension: String,
    pub created: Option<u64>,
    pub modified: Option<u64>,
    pub readable: bool,
    pub symlink: bool,
    pub supported: bool,
    pub properties: serde_json::Value,
    pub recommended: Vec<String>,
    pub problem: Option<Problem>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Copy, Default)]
#[serde(rename_all = "camelCase")]
pub enum Policy {
    #[default]
    Number,
    Skip,
    Ask,
    Overwrite,
}
#[derive(
    schemars::JsonSchema, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Copy, Default,
)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    #[default]
    Continue,
    StopBatch,
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub failure: Failure,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub files: Vec<PathBuf>,
    pub plan: Plan,
    #[serde(default)]
    pub directory: Option<PathBuf>,
    #[serde(default)]
    pub policy: Policy,
    #[serde(default)]
    pub priority: i8,
    #[serde(default)]
    pub suffix: String,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Status {
    Pending,
    Preparing,
    Running,
    Cancelling,
    Cancelled,
    Completed,
    Failed,
    Interrupted,
}
impl Status {
    pub fn done(self) -> bool {
        matches!(
            self,
            Self::Cancelled | Self::Completed | Self::Failed | Self::Interrupted
        )
    }
    pub fn permits(self, next: Self) -> bool {
        use Status::*;
        matches!(
            (self, next),
            (Pending, Preparing | Cancelling | Interrupted)
                | (Preparing, Running | Cancelling | Failed | Interrupted)
                | (Running, Completed | Cancelling | Failed | Interrupted)
                | (Cancelling, Cancelled | Failed | Interrupted)
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub output_files: Vec<PathBuf>,
    pub output_bytes: u64,
    pub warnings: Vec<String>,
    pub data: serde_json::Value,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resources {
    pub cpu: bool,
    pub memory_mb: u32,
    pub external: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub batch_id: String,
    pub tool_id: String,
    pub request: Request,
    pub status: Status,
    pub progress: Option<f64>,
    pub stage: String,
    pub step: usize,
    pub created_at: u64,
    pub started_at: Option<u64>,
    pub finished_at: Option<u64>,
    pub error: Option<Problem>,
    pub outcome: Outcome,
    pub input_bytes: u64,
    pub resources: Resources,
    pub retry_of: Option<String>,
}
impl Task {
    pub fn transition(&mut self, next: Status) -> Result<()> {
        if !self.status.permits(next) {
            return Err(Problem::new(
                Code::InternalError,
                format!("illegal transition {:?} -> {:?}", self.status, next),
            ));
        }
        if next == Status::Preparing {
            self.started_at = Some(now())
        }
        if next.done() {
            self.finished_at = Some(now());
            self.progress = if next == Status::Completed {
                Some(1.)
            } else {
                None
            };
        }
        self.status = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Status::*;
    #[test]
    fn transitions_are_terminal() {
        for s in [Cancelled, Completed, Failed, Interrupted] {
            for to in [
                Pending,
                Preparing,
                Running,
                Cancelling,
                Cancelled,
                Completed,
                Failed,
                Interrupted,
            ] {
                assert!(!s.permits(to))
            }
        }
        assert!(!Pending.permits(Completed));
        assert!(Running.permits(Cancelling));
        assert!(Cancelling.permits(Cancelled));
    }
}

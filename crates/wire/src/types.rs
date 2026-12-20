use branchraft_domain::*;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct V1;
impl TryFrom<u8> for V1 {
    type Error = &'static str;
    fn try_from(n: u8) -> Result<Self, Self::Error> {
        if n == 1 {
            Ok(Self)
        } else {
            Err("unsupported envelope")
        }
    }
}
impl From<V1> for u8 {
    fn from(_: V1) -> Self {
        1
    }
}
impl JsonSchema for V1 {
    fn schema_name() -> Cow<'static, str> {
        "V1".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"const":1})
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(untagged)]
pub enum Frame {
    Request(Request),
    Success(Success),
    Error(ErrorReply),
    Event(Event),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields, tag = "method")]
pub enum Request {
    #[serde(rename = "hello")]
    Hello { v: V1, id: RequestId, params: Hello },
    #[serde(rename = "project.snapshot")]
    Snapshot {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Empty,
    },
    #[serde(rename = "task.submit")]
    Submit {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: Submit,
    },
    #[serde(rename = "run.start")]
    Launch {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: Launch,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

#[derive(Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub versions: Vec<u16>,
    pub credential: String,
}

impl std::fmt::Debug for Hello {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hello")
            .field("versions", &self.versions)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    pub plan: PlanId,
    pub revision: Revision,
    pub task: TaskId,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Managed,
    Interactive,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub task: TaskId,
    pub revision: Revision,
    pub agent: AgentId,
    pub mode: Mode,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Success {
    pub v: V1,
    pub id: RequestId,
    pub result: ResultBody,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(untagged)]
pub enum ResultBody {
    Negotiated(Negotiated),
    Snapshot(Snapshot),
    Task(TaskView),
    Run(RunView),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Negotiated {
    pub version: V1,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub project: ProjectId,
    pub cursor: Sequence,
    pub tasks: Vec<TaskView>,
    pub runs: Vec<RunView>,
    pub candidates: Vec<CandidateView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TaskView {
    pub task: TaskId,
    pub state: TaskState,
    pub revision: Revision,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RunView {
    pub run: RunId,
    pub task: TaskId,
    pub agent: AgentId,
    pub generation: Generation,
    pub state: RunState,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CandidateView {
    pub candidate: CandidateId,
    pub state: CandidateState,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ErrorReply {
    pub v: V1,
    pub id: RequestId,
    pub error: ErrorInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ErrorInfo {
    pub code: Failure,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_revision: Option<Revision>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "event", deny_unknown_fields)]
pub enum Event {
    #[serde(rename = "task.changed")]
    Task {
        v: V1,
        project: ProjectId,
        seq: Sequence,
        data: TaskView,
    },
    #[serde(rename = "run.changed")]
    Run {
        v: V1,
        project: ProjectId,
        seq: Sequence,
        data: Assignment,
    },
    #[serde(rename = "usage.recorded")]
    Usage {
        v: V1,
        project: ProjectId,
        seq: Sequence,
        data: Usage,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Usage {
    pub run: RunId,
    pub generation: Generation,
    pub usage_id: UsageId,
    pub input_tokens: Option<TokenCount>,
    pub output_tokens: Option<TokenCount>,
    pub cost: Option<Cost>,
}

/// A single assignment changes both projections at the same sequence number.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub task: TaskView,
    pub run: RunView,
}

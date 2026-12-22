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
    #[serde(rename = "plan.action")]
    Plan {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: Box<crate::PlanAction>,
    },
    #[serde(rename = "tool.call")]
    Tool {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Box<crate::Tool>,
    },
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
    #[serde(rename = "project.open")]
    Open {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Empty,
    },
    #[serde(rename = "project.watch")]
    Watch {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Watch,
    },
    #[serde(rename = "doctor")]
    Doctor {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Empty,
    },
    #[serde(rename = "daemon.shutdown")]
    Shutdown {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Empty,
    },
    #[serde(rename = "agent.list")]
    List {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Empty,
    },
    #[serde(rename = "agent.create")]
    Create {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: NewAgent,
    },
    #[serde(rename = "agent.rename")]
    Rename {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: RenameAgent,
    },
    #[serde(rename = "agent.pin")]
    Pin {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: PinAgent,
    },
    #[serde(rename = "run.stop")]
    Stop {
        v: V1,
        id: RequestId,
        project: ProjectId,
        key: MutationKey,
        params: Target,
    },
    #[serde(rename = "run.usage")]
    Usage {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Target,
    },
    #[serde(rename = "run.output")]
    Output {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Target,
    },
    #[serde(rename = "term.attach")]
    Attach {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Target,
    },
    #[serde(rename = "term.focus")]
    Focus {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: View,
    },
    #[serde(rename = "term.blur")]
    Blur {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: View,
    },
    #[serde(rename = "term.detach")]
    Detach {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: View,
    },
    #[serde(rename = "term.poll")]
    Poll {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: View,
    },
    #[serde(rename = "term.resize")]
    Resize {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Resize,
    },
    #[serde(rename = "term.input")]
    Input {
        v: V1,
        id: RequestId,
        project: ProjectId,
        params: Input,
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
    Coordination(crate::Coordination),
    Negotiated(Negotiated),
    Project(ProjectState),
    Agent(AgentView),
    Agents(AgentList),
    Watching(Watching),
    Doctor(Diagnostics),
    Output(ManagedOutput),
    Measured(ObservedUsage),
    Terminal(Terminal),
    Shutdown(Shutdown),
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
    #[serde(rename = "agent.changed")]
    Agent {
        v: V1,
        project: ProjectId,
        seq: Sequence,
        data: AgentView,
    },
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

impl Request {
    pub fn id(&self) -> &RequestId {
        match self {
            Self::Plan { id, .. }
            | Self::Tool { id, .. }
            | Self::Hello { id, .. }
            | Self::Snapshot { id, .. }
            | Self::Submit { id, .. }
            | Self::Launch { id, .. }
            | Self::Open { id, .. }
            | Self::Watch { id, .. }
            | Self::Doctor { id, .. }
            | Self::Shutdown { id, .. }
            | Self::List { id, .. }
            | Self::Create { id, .. }
            | Self::Rename { id, .. }
            | Self::Pin { id, .. }
            | Self::Stop { id, .. }
            | Self::Usage { id, .. }
            | Self::Output { id, .. }
            | Self::Attach { id, .. }
            | Self::Focus { id, .. }
            | Self::Blur { id, .. }
            | Self::Detach { id, .. }
            | Self::Poll { id, .. }
            | Self::Resize { id, .. }
            | Self::Input { id, .. } => id,
        }
    }
    pub fn project(&self) -> Option<&ProjectId> {
        match self {
            Self::Hello { .. } => None,
            Self::Plan { project, .. }
            | Self::Tool { project, .. }
            | Self::Snapshot { project, .. }
            | Self::Submit { project, .. }
            | Self::Launch { project, .. }
            | Self::Open { project, .. }
            | Self::Watch { project, .. }
            | Self::Doctor { project, .. }
            | Self::Shutdown { project, .. }
            | Self::List { project, .. }
            | Self::Create { project, .. }
            | Self::Rename { project, .. }
            | Self::Pin { project, .. }
            | Self::Stop { project, .. }
            | Self::Usage { project, .. }
            | Self::Output { project, .. }
            | Self::Attach { project, .. }
            | Self::Focus { project, .. }
            | Self::Blur { project, .. }
            | Self::Detach { project, .. }
            | Self::Poll { project, .. }
            | Self::Resize { project, .. }
            | Self::Input { project, .. } => Some(project),
        }
    }
}

macro_rules! record {
    ($name:ident { $($field:ident:$ty:ty),+ $(,)? })=>{
        #[derive(Debug,Clone,Serialize,Deserialize,JsonSchema,PartialEq,Eq)]
        #[serde(deny_unknown_fields,rename_all="camelCase")]
        pub struct $name { $(pub $field:$ty),+ }
    }
}

record!(ObservedUsage{
    run:RunId,generation:Generation,records:u16,source:Option<String>,incomplete:bool,
    input_tokens:Option<TokenCount>,cached_input_tokens:Option<TokenCount>,cache_write_tokens:Option<TokenCount>,
    output_tokens:Option<TokenCount>,reasoning_output_tokens:Option<TokenCount>,estimate_usd_micros:Option<MicroUnits>
});
record!(ManagedOutput {lines: Vec<String>});
record!(Watch { after: Sequence });
record!(Watching { watching: Sequence });
record!(Shutdown { shutdown: bool });
record!(Target {
    run: RunId,
    generation: Generation
});
record!(NewAgent {
    agent: AgentId,
    name: String
});
record!(RenameAgent {
    agent: AgentId,
    name: String,
    revision: Revision
});
record!(PinAgent {
    agent: AgentId,
    pinned: bool,
    revision: Revision
});
record!(AgentView {
    agent: AgentId,
    name: String,
    pinned: bool,
    revision: Revision
});
record!(AgentList {agents:Vec<AgentView>});
record!(LiveRun {
    run: RunId,
    agent: AgentId,
    task: TaskId,
    generation: Generation,
    state: RunState,
    mode: Mode,
    released: bool,
    revision: Revision
});
record!(ProjectState {project:ProjectId,cursor:Sequence,agents:Vec<AgentView>,tasks:Vec<TaskView>,runs:Vec<LiveRun>,needs_recovery:bool});
record!(Diagnostics {
    instance: RequestId,
    version: String,
    arch: String,
    schema: u16,
    free_bytes: Sequence,
    fixture_available: bool,
    project_trusted: bool,
    needs_recovery: bool,
    active: u16,
    live_providers: bool
});
record!(View { viewer: RequestId });
record!(Input {
    viewer: RequestId,
    lease: RequestId,
    seq: Sequence,
    bytes: String
});
record!(Resize {
    viewer: RequestId,
    lease: RequestId,
    cols: u16,
    rows: u16
});

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum Terminal {
    Redraw {
        viewer: RequestId,
        seq: Sequence,
        text: String,
        partial: bool,
        cols: u16,
        rows: u16,
        alternate: bool,
        row: u16,
        col: u16,
    },
    Output {
        seq: Sequence,
        bytes: String,
    },
    Focus {
        lease: RequestId,
    },
    Written {
        accepted: u16,
    },
    Idle {
        closed: bool,
    },
    Ack,
}

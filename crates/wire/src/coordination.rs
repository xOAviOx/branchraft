use branchraft_domain::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "snake_case")]
pub enum PlanAction {
    Delivery {
        command: delivery::DeliveryAction,
    },
    Route {
        task: TaskId,
        preference: Option<Box<accounting::Preference>>,
    },
    Configure {
        task: TaskId,
        preference: Box<accounting::Preference>,
    },
    RouteReceipt {
        run: RunId,
    },
    Costs {
        period: accounting::Interval,
    },
    Charge {
        charge: Box<accounting::Charge>,
    },
    PurgePreview,
    Suggest {
        task: TaskId,
        draft: Box<memory::Draft>,
    },
    Decide {
        name: String,
        revision: Revision,
        verdict: memory::Verdict,
    },
    ReviewMemory {
        offset: u32,
    },
    Briefing {
        task: TaskId,
        page: u16,
    },
    Handoff {
        task: TaskId,
    },
    Shipping,
    Propose {
        plan: PlanSpec,
    },
    Approve {
        plan: PlanId,
        revision: Revision,
    },
    Status,
    Dispatch,
    Pause,
    Resume,
    Cancel {
        task: TaskId,
    },
    ApproveChild {
        task: TaskId,
    },
    Freeze {
        task: TaskId,
    },
    Grant {
        task: TaskId,
        reader: bool,
    },
    Revoke {
        task: TaskId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    deny_unknown_fields,
    tag = "name",
    content = "arguments",
    rename_all = "snake_case"
)]
pub enum Tool {
    ListTeammates {},
    ReadInbox {},
    SendMessage {
        recipient: AgentId,
        text: String,
        key: MutationKey,
    },
    AckMessage {
        message: String,
        key: MutationKey,
    },
    RequestTask {
        task: Work,
        key: MutationKey,
    },
    ReadBriefing {
        page: u16,
    },
    AckBriefing {
        page: u16,
        digest: String,
        key: MutationKey,
    },
    SearchMemory {
        query: String,
    },
    ProposeMemory {
        content: String,
        key: MutationKey,
    },
    ReportResult {
        summary: String,
        evidence: Vec<String>,
        key: MutationKey,
    },
    Heartbeat {},
    Quota {
        key: MutationKey,
    },
}

impl Tool {
    pub fn reader(&self) -> bool {
        matches!(
            self,
            Self::ListTeammates {}
                | Self::ReadInbox {}
                | Self::SearchMemory { .. }
                | Self::ReadBriefing { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueRow {
    pub task: TaskId,
    pub agent: AgentId,
    pub state: String,
    pub reason: Option<String>,
    pub base: Option<String>,
    pub frozen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueView {
    pub plan: PlanSpec,
    pub approved: bool,
    pub paused: bool,
    pub attempts: u16,
    pub tasks: Vec<QueueRow>,
    pub proposals: Vec<Work>,
    pub reports: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Letter {
    pub id: String,
    pub sender: AgentId,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, tag = "coordination", rename_all = "snake_case")]
pub enum Coordination {
    Delivery {
        view: Box<delivery::DeliveryView>,
    },
    Route {
        decision: Box<accounting::Decision>,
    },
    Costs {
        report: Box<accounting::Report>,
    },
    Retention {
        revisions: u32,
        artifacts: u32,
        database_backups: u32,
        retained_snapshots: Vec<RunId>,
        dirty_or_unverified: Vec<RunId>,
        worktrees: Vec<RunId>,
    },
    Changed {
        receipt: String,
    },
    Queue {
        view: Box<QueueView>,
    },
    Grant {
        credential: String,
    },
    Team {
        members: Vec<String>,
    },
    Inbox {
        messages: Vec<Letter>,
    },
    Memory {
        facts: Vec<String>,
    },
    Review {
        revisions: Vec<memory::Fact>,
    },
    Briefing {
        briefing: Box<memory::Briefing>,
    },
    Handoff {
        markdown: String,
    },
}

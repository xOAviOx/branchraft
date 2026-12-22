//! Closed data shared by the coordination protocol and the durable journal.
use crate::{AgentId, PlanId, Revision, TaskId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PlanSpec {
    pub id: PlanId,
    pub revision: Revision,
    pub tasks: Vec<Work>,
    pub max_parallel: u8,
    pub combined_checks: Vec<String>,
    pub limits: Limits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Limits {
    pub max_wall_seconds: u32,
    pub max_repairs: u8,
    pub external_inference: bool,
    pub max_attempts: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Work {
    pub id: TaskId,
    pub agent: AgentId,
    pub kind: String,
    pub goal: String,
    pub needs: Vec<TaskId>,
    pub writes: Vec<String>,
    pub checks: Vec<String>,
}

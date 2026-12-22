//! Closed records for reviewed task context. Fact identity is project-local.
use crate::{Revision, RunId, TaskId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Decision,
    BusinessRule,
    Convention,
    Architecture,
    Question,
    Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    Reject,
    Supersede,
    Forget,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Draft {
    pub name: String,
    pub kind: Kind,
    pub paths: Vec<String>,
    pub content: String,
    pub replaces: Option<Revision>,
    pub symbol: Option<String>,
    pub check: Option<String>,
    pub expires_at: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Fact {
    pub draft: Draft,
    pub revision: Revision,
    pub status: String,
    pub task: Option<TaskId>,
    pub class: String,
    pub author: String,
    pub reviewer: Option<String>,
    pub source: String,
    pub base: String,
    pub created_at: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Briefing {
    pub run: RunId,
    pub task: TaskId,
    pub base: String,
    pub goal: String,
    pub paths: Vec<String>,
    pub checks: Vec<String>,
    pub restrictions: String,
    pub facts: Vec<Fact>,
    pub page: u16,
    pub pages: u16,
    pub digest: String,
    pub stale: bool,
    pub acknowledged: bool,
}

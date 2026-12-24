use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Set by the trusted caller after authorization, never decoded from a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    Human,
    Scheduler,
    Runtime,
    Verifier,
    Integrator,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Draft,
    Approved,
    Queued,
    Assigned,
    Checking,
    Review,
    Accepted,
    Blocked,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Preparing,
    Starting,
    Running,
    Waiting,
    Stopping,
    Frozen,
    /// Fixture child exited without producing a verified Git snapshot.
    Exited,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CandidateState {
    Building,
    Checking,
    Eligible,
    Approved,
    Promoted,
    Rejected,
    Stale,
    Inconclusive,
}

/// Only topology and authority. Revision, proof, scope and budget checks also apply.
pub trait Transition: Sized {
    fn permits(self, actor: Authority, next: Self) -> bool;
}

impl Transition for TaskState {
    fn permits(self, actor: Authority, next: Self) -> bool {
        use Authority::*;
        use TaskState::*;
        matches!(
            (self, actor, next),
            (Draft, Human, Approved)
                | (Approved | Blocked, Scheduler, Queued)
                | (Queued, Scheduler, Assigned)
                | (Assigned, Scheduler, Checking)
                | (Checking, Verifier, Review)
                | (Review, Integrator, Accepted)
                | (
                    Approved | Queued | Assigned | Checking | Review,
                    Scheduler,
                    Blocked
                )
                | (
                    Draft | Approved | Queued | Assigned | Checking | Review | Blocked,
                    Human | Scheduler,
                    Cancelled
                )
                | (Assigned | Checking | Blocked, Scheduler, Failed)
        )
    }
}

impl Transition for RunState {
    fn permits(self, actor: Authority, next: Self) -> bool {
        use Authority::*;
        use RunState::*;
        matches!(
            (self, actor, next),
            (Preparing, Runtime, Starting)
                | (Starting | Waiting, Runtime, Running)
                | (Running, Runtime, Waiting)
                | (
                    Starting | Running | Waiting,
                    Runtime | Scheduler | Human,
                    Stopping
                )
                | (Stopping, Integrator, Frozen)
                | (Running, Runtime, Exited)
                | (Stopping, Runtime, Cancelled)
                | (Preparing | Stopping, Scheduler, Cancelled)
                | (
                    Preparing | Starting | Running | Waiting | Stopping,
                    Runtime,
                    Failed | Interrupted
                )
        )
    }
}

impl Transition for CandidateState {
    fn permits(self, actor: Authority, next: Self) -> bool {
        use Authority::*;
        use CandidateState::*;
        matches!(
            (self, actor, next),
            (Building, Integrator, Checking)
                | (Checking, Verifier, Eligible | Inconclusive | Rejected)
                | (Eligible, Human, Approved | Rejected)
                | (Approved, Integrator, Promoted)
                | (Building | Checking | Eligible | Approved, Integrator, Stale)
                | (Building, Integrator, Rejected)
        )
    }
}

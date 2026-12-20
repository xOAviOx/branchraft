// Generated from branchraft-wire by npm run generate. Do not edit.

export type AgentId = string;

export type Assignment = {
  readonly "run": RunView;
  readonly "task": TaskView;
};

export type CandidateId = string;

export type CandidateState = "building" | "checking" | "eligible" | "approved" | "promoted" | "rejected" | "stale" | "inconclusive";

export type CandidateView = {
  readonly "candidate": CandidateId;
  readonly "state": CandidateState;
};

export type Cost = {
  readonly "amountMicros": MicroUnits;
  readonly "basis": CostBasis;
  readonly "currency": Currency;
  readonly "source": UsageId;
};

export type CostBasis = "estimate" | "confirmed";

export type Currency = string;

export type Empty = Record<string, never>;

export type ErrorInfo = {
  readonly "code": Failure;
  readonly "currentRevision"?: Revision | null;
  readonly "message": string;
  readonly "retryable": boolean;
};

export type ErrorReply = {
  readonly "error": ErrorInfo;
  readonly "id": RequestId;
  readonly "v": V1;
};

export type Event = {
  readonly "data": TaskView;
  readonly "event": "task.changed";
  readonly "project": ProjectId;
  readonly "seq": Sequence;
  readonly "v": V1;
} | {
  readonly "data": Assignment;
  readonly "event": "run.changed";
  readonly "project": ProjectId;
  readonly "seq": Sequence;
  readonly "v": V1;
} | {
  readonly "data": Usage;
  readonly "event": "usage.recorded";
  readonly "project": ProjectId;
  readonly "seq": Sequence;
  readonly "v": V1;
};

export type Failure = "version_mismatch" | "unauthorized" | "invalid_params" | "stale_revision" | "scope_busy" | "budget_unknown" | "limit_reached" | "provider_unavailable" | "check_inconclusive" | "candidate_stale" | "key_conflict" | "resync_required" | "interrupted" | "timeout" | "internal";

export type Generation = number;

export type Hello = {
  readonly "credential": string;
  readonly "versions": ReadonlyArray<number>;
};

export type Launch = {
  readonly "agent": AgentId;
  readonly "mode": Mode;
  readonly "revision": Revision;
  readonly "task": TaskId;
};

export type MicroUnits = string;

export type Mode = "managed" | "interactive";

export type MutationKey = string;

export type Negotiated = {
  readonly "capabilities": ReadonlyArray<string>;
  readonly "version": V1;
};

export type PlanId = string;

export type ProjectId = string;

export type Request = {
  readonly "id": RequestId;
  readonly "method": "hello";
  readonly "params": Hello;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "project.snapshot";
  readonly "params": Empty;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "task.submit";
  readonly "params": Submit;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "run.start";
  readonly "params": Launch;
  readonly "project": ProjectId;
  readonly "v": V1;
};

export type RequestId = string;

export type ResultBody = Negotiated | Snapshot | TaskView | RunView;

export type Revision = number;

export type RunId = string;

export type RunState = "preparing" | "starting" | "running" | "waiting" | "stopping" | "frozen" | "failed" | "cancelled" | "interrupted";

export type RunView = {
  readonly "agent": AgentId;
  readonly "generation": Generation;
  readonly "run": RunId;
  readonly "state": RunState;
  readonly "task": TaskId;
};

export type Sequence = string;

export type Snapshot = {
  readonly "candidates": ReadonlyArray<CandidateView>;
  readonly "cursor": Sequence;
  readonly "project": ProjectId;
  readonly "runs": ReadonlyArray<RunView>;
  readonly "tasks": ReadonlyArray<TaskView>;
};

export type Submit = {
  readonly "plan": PlanId;
  readonly "revision": Revision;
  readonly "task": TaskId;
};

export type Success = {
  readonly "id": RequestId;
  readonly "result": ResultBody;
  readonly "v": V1;
};

export type TaskId = string;

export type TaskState = "draft" | "approved" | "queued" | "assigned" | "checking" | "review" | "accepted" | "blocked" | "cancelled" | "failed";

export type TaskView = {
  readonly "revision": Revision;
  readonly "state": TaskState;
  readonly "task": TaskId;
};

export type TokenCount = string;

export type Usage = {
  readonly "cost"?: Cost | null;
  readonly "generation": Generation;
  readonly "inputTokens"?: TokenCount | null;
  readonly "outputTokens"?: TokenCount | null;
  readonly "run": RunId;
  readonly "usageId": UsageId;
};

export type UsageId = string;

export type V1 = 1;

export type Frame = Request | Success | ErrorReply | Event;

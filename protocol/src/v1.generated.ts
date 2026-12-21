// Generated from branchraft-wire by npm run generate. Do not edit.

export type AgentId = string;

export type AgentList = {
  readonly "agents": ReadonlyArray<AgentView>;
};

export type AgentView = {
  readonly "agent": AgentId;
  readonly "name": string;
  readonly "pinned": boolean;
  readonly "revision": Revision;
};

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

export type Diagnostics = {
  readonly "active": number;
  readonly "arch": string;
  readonly "fixtureAvailable": boolean;
  readonly "freeBytes": Sequence;
  readonly "instance": RequestId;
  readonly "liveProviders": boolean;
  readonly "needsRecovery": boolean;
  readonly "projectTrusted": boolean;
  readonly "schema": number;
  readonly "version": string;
};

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
  readonly "data": AgentView;
  readonly "event": "agent.changed";
  readonly "project": ProjectId;
  readonly "seq": Sequence;
  readonly "v": V1;
} | {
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

export type Input = {
  readonly "bytes": string;
  readonly "lease": RequestId;
  readonly "seq": Sequence;
  readonly "viewer": RequestId;
};

export type Launch = {
  readonly "agent": AgentId;
  readonly "mode": Mode;
  readonly "revision": Revision;
  readonly "task": TaskId;
};

export type LiveRun = {
  readonly "agent": AgentId;
  readonly "generation": Generation;
  readonly "mode": Mode;
  readonly "released": boolean;
  readonly "revision": Revision;
  readonly "run": RunId;
  readonly "state": RunState;
  readonly "task": TaskId;
};

export type ManagedOutput = {
  readonly "lines": ReadonlyArray<string>;
};

export type MicroUnits = string;

export type Mode = "managed" | "interactive";

export type MutationKey = string;

export type Negotiated = {
  readonly "capabilities": ReadonlyArray<string>;
  readonly "version": V1;
};

export type NewAgent = {
  readonly "agent": AgentId;
  readonly "name": string;
};

export type PinAgent = {
  readonly "agent": AgentId;
  readonly "pinned": boolean;
  readonly "revision": Revision;
};

export type PlanId = string;

export type ProjectId = string;

export type ProjectState = {
  readonly "agents": ReadonlyArray<AgentView>;
  readonly "cursor": Sequence;
  readonly "needsRecovery": boolean;
  readonly "project": ProjectId;
  readonly "runs": ReadonlyArray<LiveRun>;
  readonly "tasks": ReadonlyArray<TaskView>;
};

export type RenameAgent = {
  readonly "agent": AgentId;
  readonly "name": string;
  readonly "revision": Revision;
};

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
} | {
  readonly "id": RequestId;
  readonly "method": "project.open";
  readonly "params": Empty;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "project.watch";
  readonly "params": Watch;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "doctor";
  readonly "params": Empty;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "daemon.shutdown";
  readonly "params": Empty;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "agent.list";
  readonly "params": Empty;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "agent.create";
  readonly "params": NewAgent;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "agent.rename";
  readonly "params": RenameAgent;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "agent.pin";
  readonly "params": PinAgent;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "run.stop";
  readonly "params": Target;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "run.output";
  readonly "params": Target;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.attach";
  readonly "params": Target;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.focus";
  readonly "params": View;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.blur";
  readonly "params": View;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.detach";
  readonly "params": View;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.poll";
  readonly "params": View;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.resize";
  readonly "params": Resize;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "term.input";
  readonly "params": Input;
  readonly "project": ProjectId;
  readonly "v": V1;
};

export type RequestId = string;

export type Resize = {
  readonly "cols": number;
  readonly "lease": RequestId;
  readonly "rows": number;
  readonly "viewer": RequestId;
};

export type ResultBody = Negotiated | ProjectState | AgentView | AgentList | Watching | Diagnostics | ManagedOutput | Terminal | Shutdown | Snapshot | TaskView | RunView;

export type Revision = number;

export type RunId = string;

export type RunState = "preparing" | "starting" | "running" | "waiting" | "stopping" | "frozen" | "failed" | "cancelled" | "interrupted" | "exited";

export type RunView = {
  readonly "agent": AgentId;
  readonly "generation": Generation;
  readonly "run": RunId;
  readonly "state": RunState;
  readonly "task": TaskId;
};

export type Sequence = string;

export type Shutdown = {
  readonly "shutdown": boolean;
};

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

export type Target = {
  readonly "generation": Generation;
  readonly "run": RunId;
};

export type TaskId = string;

export type TaskState = "draft" | "approved" | "queued" | "assigned" | "checking" | "review" | "accepted" | "blocked" | "cancelled" | "failed";

export type TaskView = {
  readonly "revision": Revision;
  readonly "state": TaskState;
  readonly "task": TaskId;
};

export type Terminal = {
  readonly "alternate": boolean;
  readonly "col": number;
  readonly "cols": number;
  readonly "kind": "redraw";
  readonly "partial": boolean;
  readonly "row": number;
  readonly "rows": number;
  readonly "seq": Sequence;
  readonly "text": string;
  readonly "viewer": RequestId;
} | {
  readonly "bytes": string;
  readonly "kind": "output";
  readonly "seq": Sequence;
} | {
  readonly "kind": "focus";
  readonly "lease": RequestId;
} | {
  readonly "accepted": number;
  readonly "kind": "written";
} | {
  readonly "closed": boolean;
  readonly "kind": "idle";
} | {
  readonly "kind": "ack";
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

export type View = {
  readonly "viewer": RequestId;
};

export type Watch = {
  readonly "after": Sequence;
};

export type Watching = {
  readonly "watching": Sequence;
};

export type Frame = Request | Success | ErrorReply | Event;

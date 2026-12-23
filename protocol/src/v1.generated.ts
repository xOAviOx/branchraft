// Generated from branchraft-wire by npm run generate. Do not edit.

export type Account = "fixture" | "subscription" | "metered";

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

export type Attempt = {
  readonly "agent": AgentId;
  readonly "attempt": number;
  readonly "class": string;
  readonly "elapsedSeconds"?: number | null;
  readonly "humanDecisions": number;
  readonly "mode": string;
  readonly "model": string;
  readonly "outcome": Outcome;
  readonly "profile": UsageId;
  readonly "provider": string;
  readonly "queueSeconds"?: number | null;
  readonly "review": boolean;
  readonly "run": RunId;
  readonly "started": number;
  readonly "task": TaskId;
  readonly "usage": Observation;
};

export type Basis = "history" | "rate_card" | "unknown";

export type Breakdown = {
  readonly "agent": AgentId;
  readonly "class": string;
  readonly "metrics": Productivity;
  readonly "mode": string;
  readonly "model": string;
  readonly "profile": UsageId;
  readonly "provider": string;
};

export type Briefing = {
  readonly "acknowledged": boolean;
  readonly "base": string;
  readonly "checks": ReadonlyArray<string>;
  readonly "digest": string;
  readonly "facts": ReadonlyArray<Fact>;
  readonly "goal": string;
  readonly "page": number;
  readonly "pages": number;
  readonly "paths": ReadonlyArray<string>;
  readonly "restrictions": string;
  readonly "run": RunId;
  readonly "stale": boolean;
  readonly "task": TaskId;
};

export type CandidateId = string;

export type CandidateState = "building" | "checking" | "eligible" | "approved" | "promoted" | "rejected" | "stale" | "inconclusive";

export type CandidateView = {
  readonly "candidate": CandidateId;
  readonly "state": CandidateState;
};

export type Capability = "structured" | "tools" | "resume";

export type Charge = {
  readonly "amountMicros": MicroUnits;
  readonly "corrects"?: UsageId | null;
  readonly "currency": Currency;
  readonly "reference": UsageId;
  readonly "run"?: RunId | null;
  readonly "source": UsageId;
};

export type CheckResult = {
  readonly "detail": string;
  readonly "name": string;
  readonly "status": string;
};

export type Coordination = {
  readonly "coordination": "delivery";
  readonly "view": DeliveryView;
} | {
  readonly "coordination": "route";
  readonly "decision": Decision;
} | {
  readonly "coordination": "costs";
  readonly "report": Report;
} | {
  readonly "artifacts": number;
  readonly "coordination": "retention";
  readonly "database_backups": number;
  readonly "dirty_or_unverified": ReadonlyArray<RunId>;
  readonly "retained_snapshots": ReadonlyArray<RunId>;
  readonly "revisions": number;
  readonly "worktrees": ReadonlyArray<RunId>;
} | {
  readonly "coordination": "changed";
  readonly "receipt": string;
} | {
  readonly "coordination": "queue";
  readonly "view": QueueView;
} | {
  readonly "coordination": "grant";
  readonly "credential": string;
} | {
  readonly "coordination": "team";
  readonly "members": ReadonlyArray<string>;
} | {
  readonly "coordination": "inbox";
  readonly "messages": ReadonlyArray<Letter>;
} | {
  readonly "coordination": "memory";
  readonly "facts": ReadonlyArray<string>;
} | {
  readonly "coordination": "review";
  readonly "revisions": ReadonlyArray<Fact>;
} | {
  readonly "briefing": Briefing;
  readonly "coordination": "briefing";
} | {
  readonly "coordination": "handoff";
  readonly "markdown": string;
};

export type Cost = {
  readonly "amountMicros": MicroUnits;
  readonly "basis": CostBasis;
  readonly "currency": Currency;
  readonly "source": UsageId;
};

export type CostBasis = "estimate" | "confirmed";

export type Currency = string;

export type Decision = {
  readonly "class": string;
  readonly "excluded": ReadonlyArray<Excluded>;
  readonly "preference": Preference;
  readonly "ranked": ReadonlyArray<Ranked>;
  readonly "referenceUsdMicros": MicroUnits;
  readonly "selected"?: UsageId | null;
  readonly "selection": Selection;
  readonly "targetSeconds": number;
  readonly "task": TaskId;
  readonly "version": string;
  readonly "weights": Weights;
};

export type DeliveryAction = {
  readonly "op": "inspect";
} | {
  readonly "op": "initialize";
} | {
  readonly "op": "sample";
} | {
  readonly "op": "verify";
} | {
  readonly "candidate": string;
  readonly "digest": string;
  readonly "op": "choose";
  readonly "policy": ShippingPolicy;
} | {
  readonly "candidate": string;
  readonly "digest": string;
  readonly "op": "repair";
} | {
  readonly "candidate": string;
  readonly "digest": string;
  readonly "op": "approve";
} | {
  readonly "candidate": string;
  readonly "digest": string;
  readonly "op": "promote";
} | {
  readonly "enabled": boolean;
  readonly "op": "automation";
} | {
  readonly "candidate": string;
  readonly "digest": string;
  readonly "op": "automate";
};

export type DeliveryView = {
  readonly "automation": boolean;
  readonly "head"?: string | null;
  readonly "paused": boolean;
  readonly "policy"?: ShippingPolicy | null;
  readonly "policyRevision": number;
  readonly "proof"?: Proof | null;
  readonly "target": string;
};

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

export type Draft = {
  readonly "check"?: string | null;
  readonly "content": string;
  readonly "expiresAt"?: number | null;
  readonly "kind": Kind;
  readonly "name": string;
  readonly "paths": ReadonlyArray<string>;
  readonly "replaces"?: Revision | null;
  readonly "symbol"?: string | null;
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

export type Excluded = {
  readonly "profile": UsageId;
  readonly "reason": Reason;
};

export type Fact = {
  readonly "author": string;
  readonly "base": string;
  readonly "class": string;
  readonly "createdAt": number;
  readonly "draft": Draft;
  readonly "reviewer"?: string | null;
  readonly "revision": Revision;
  readonly "source": string;
  readonly "status": string;
  readonly "task"?: TaskId | null;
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

export type Interval = {
  readonly "from": number;
  readonly "until": number;
};

export type Kind = "decision" | "business_rule" | "convention" | "architecture" | "question" | "evidence";

export type Launch = {
  readonly "agent": AgentId;
  readonly "mode": Mode;
  readonly "revision": Revision;
  readonly "task": TaskId;
};

export type Letter = {
  readonly "id": string;
  readonly "sender": AgentId;
  readonly "text": string;
};

export type Limits = {
  readonly "externalInference": boolean;
  readonly "maxAttempts": number;
  readonly "maxRepairs": number;
  readonly "maxWallSeconds": number;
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

export type Money = {
  readonly "currency": Currency;
  readonly "micros": MicroUnits;
};

export type MutationKey = string;

export type Negotiated = {
  readonly "capabilities": ReadonlyArray<string>;
  readonly "version": V1;
};

export type NewAgent = {
  readonly "agent": AgentId;
  readonly "name": string;
};

export type Observation = {
  readonly "cacheWrite"?: TokenCount | null;
  readonly "cached"?: TokenCount | null;
  readonly "estimateSource"?: string | null;
  readonly "estimateUsdMicros"?: MicroUnits | null;
  readonly "incomplete": boolean;
  readonly "input"?: TokenCount | null;
  readonly "output"?: TokenCount | null;
  readonly "reasoning"?: TokenCount | null;
  readonly "records": number;
  readonly "source"?: string | null;
};

export type ObservedUsage = {
  readonly "cacheWriteTokens"?: TokenCount | null;
  readonly "cachedInputTokens"?: TokenCount | null;
  readonly "estimateUsdMicros"?: MicroUnits | null;
  readonly "generation": Generation;
  readonly "incomplete": boolean;
  readonly "inputTokens"?: TokenCount | null;
  readonly "outputTokens"?: TokenCount | null;
  readonly "reasoningOutputTokens"?: TokenCount | null;
  readonly "records": number;
  readonly "run": RunId;
  readonly "source"?: string | null;
};

export type Outcome = "active" | "frozen" | "accepted" | "failed" | "abandoned" | "cancelled" | "quota" | "interrupted";

export type PinAgent = {
  readonly "agent": AgentId;
  readonly "pinned": boolean;
  readonly "revision": Revision;
};

export type PlanAction = {
  readonly "action": "delivery";
  readonly "command": DeliveryAction;
} | {
  readonly "action": "route";
  readonly "preference"?: Preference | null;
  readonly "task": TaskId;
} | {
  readonly "action": "configure";
  readonly "preference": Preference;
  readonly "task": TaskId;
} | {
  readonly "action": "route_receipt";
  readonly "run": RunId;
} | {
  readonly "action": "costs";
  readonly "period": Interval;
} | {
  readonly "action": "charge";
  readonly "charge": Charge;
} | {
  readonly "action": "purge_preview";
} | {
  readonly "action": "suggest";
  readonly "draft": Draft;
  readonly "task": TaskId;
} | {
  readonly "action": "decide";
  readonly "name": string;
  readonly "revision": Revision;
  readonly "verdict": Verdict;
} | {
  readonly "action": "review_memory";
  readonly "offset": number;
} | {
  readonly "action": "briefing";
  readonly "page": number;
  readonly "task": TaskId;
} | {
  readonly "action": "handoff";
  readonly "task": TaskId;
} | {
  readonly "action": "shipping";
} | {
  readonly "action": "propose";
  readonly "plan": PlanSpec;
} | {
  readonly "action": "approve";
  readonly "plan": PlanId;
  readonly "revision": Revision;
} | {
  readonly "action": "status";
} | {
  readonly "action": "dispatch";
} | {
  readonly "action": "pause";
} | {
  readonly "action": "resume";
} | {
  readonly "action": "cancel";
  readonly "task": TaskId;
} | {
  readonly "action": "approve_child";
  readonly "task": TaskId;
} | {
  readonly "action": "freeze";
  readonly "task": TaskId;
} | {
  readonly "action": "grant";
  readonly "reader": boolean;
  readonly "task": TaskId;
} | {
  readonly "action": "revoke";
  readonly "task": TaskId;
};

export type PlanId = string;

export type PlanSpec = {
  readonly "combinedChecks": ReadonlyArray<string>;
  readonly "id": PlanId;
  readonly "limits": Limits;
  readonly "maxParallel": number;
  readonly "revision": Revision;
  readonly "tasks": ReadonlyArray<Work>;
};

export type Policy = "economy" | "balanced" | "quality";

export type Preference = {
  readonly "capUsdMicros"?: MicroUnits | null;
  readonly "context": number;
  readonly "pin"?: UsageId | null;
  readonly "policy": Policy;
  readonly "predicted": Volume;
  readonly "requires": ReadonlyArray<Capability>;
};

export type Productivity = {
  readonly "abandoned": number;
  readonly "abandonedSpend": Spend;
  readonly "accepted": number;
  readonly "acceptedSpend": Spend;
  readonly "assigned": number;
  readonly "attempts": number;
  readonly "costPerAccepted"?: Money | null;
  readonly "failed": number;
  readonly "firstPass": number;
  readonly "humanDecisions": number;
  readonly "medianElapsedSeconds"?: number | null;
  readonly "medianQueueSeconds"?: number | null;
  readonly "repairs": number;
  readonly "reviews": number;
  readonly "spend": Spend;
};

export type Profile = {
  readonly "account": Account;
  readonly "accountConfirmed": boolean;
  readonly "authorized": boolean;
  readonly "available": boolean;
  readonly "boundUsdMicros"?: MicroUnits | null;
  readonly "capabilities": ReadonlyArray<Capability>;
  readonly "capacity": number;
  readonly "cliVersion": string;
  readonly "context"?: number | null;
  readonly "enabled": boolean;
  readonly "id": UsageId;
  readonly "medianSeconds"?: number | null;
  readonly "meteredFallback": boolean;
  readonly "mode": string;
  readonly "model": string;
  readonly "priorPpm"?: number | null;
  readonly "provider": string;
  readonly "rates"?: Rates | null;
  readonly "trusted": boolean;
};

export type ProjectId = string;

export type ProjectState = {
  readonly "agents": ReadonlyArray<AgentView>;
  readonly "cursor": Sequence;
  readonly "needsRecovery": boolean;
  readonly "project": ProjectId;
  readonly "runs": ReadonlyArray<LiveRun>;
  readonly "tasks": ReadonlyArray<TaskView>;
};

export type Proof = {
  readonly "candidate": string;
  readonly "cartFailures"?: number | null;
  readonly "cases": number;
  readonly "checks": ReadonlyArray<CheckResult>;
  readonly "diff": string;
  readonly "digest": string;
  readonly "disagreements": number;
  readonly "head": string;
  readonly "oid": string;
  readonly "quoteFailures"?: number | null;
  readonly "reason": string;
  readonly "state": string;
  readonly "witness"?: string | null;
};

export type QueueRow = {
  readonly "agent": AgentId;
  readonly "base"?: string | null;
  readonly "frozen"?: string | null;
  readonly "reason"?: string | null;
  readonly "state": string;
  readonly "task": TaskId;
};

export type QueueView = {
  readonly "approved": boolean;
  readonly "attempts": number;
  readonly "paused": boolean;
  readonly "plan": PlanSpec;
  readonly "proposals": ReadonlyArray<Work>;
  readonly "reports": ReadonlyArray<string>;
  readonly "tasks": ReadonlyArray<QueueRow>;
};

export type Ranked = {
  readonly "medianSeconds"?: number | null;
  readonly "predictedUsdMicros"?: MicroUnits | null;
  readonly "prediction": Basis;
  readonly "profile": Profile;
  readonly "provisional": boolean;
  readonly "samples": number;
  readonly "scores": Scores;
};

export type Rates = {
  readonly "cacheWrite"?: number | null;
  readonly "cached"?: number | null;
  readonly "currency": Currency;
  readonly "effective": string;
  readonly "input": number;
  readonly "output": number;
  readonly "source": string;
  readonly "version": string;
};

export type Reason = "disabled" | "incompatible" | "capacity" | "quota" | "untrusted" | "unauthorized" | "external_inference" | "account_unconfirmed" | "context_unknown" | "context_too_small" | "missing_capability" | "unknown_price" | "unknown_bound" | "over_budget";

export type RenameAgent = {
  readonly "agent": AgentId;
  readonly "name": string;
  readonly "revision": Revision;
};

export type Report = {
  readonly "attempts": ReadonlyArray<Attempt>;
  readonly "byAgent": ReadonlyArray<Breakdown>;
  readonly "charges": ReadonlyArray<Charge>;
  readonly "period": Interval;
  readonly "totals": Productivity;
  readonly "unallocated": ReadonlyArray<Money>;
};

export type Request = {
  readonly "id": RequestId;
  readonly "key": MutationKey;
  readonly "method": "plan.action";
  readonly "params": PlanAction;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
  readonly "id": RequestId;
  readonly "method": "tool.call";
  readonly "params": Tool;
  readonly "project": ProjectId;
  readonly "v": V1;
} | {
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
  readonly "method": "run.usage";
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

export type ResultBody = Coordination | Negotiated | ProjectState | AgentView | AgentList | Watching | Diagnostics | ManagedOutput | ObservedUsage | Terminal | Shutdown | Snapshot | TaskView | RunView;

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

export type Scores = {
  readonly "cost": number;
  readonly "quality": number;
  readonly "speed": number;
  readonly "total": number;
};

export type Selection = "ranked" | "pinned" | "override_ineligible" | "no_eligible_profile";

export type Sequence = string;

export type ShippingPolicy = "before" | "after";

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

export type Spend = {
  readonly "actual"?: Money | null;
  readonly "estimatedUsdMicros"?: MicroUnits | null;
  readonly "known": ReadonlyArray<Money>;
  readonly "missing": number;
  readonly "missingEstimates": number;
  readonly "partial": number;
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

export type Tool = {
  readonly "arguments": Record<string, never>;
  readonly "name": "list_teammates";
} | {
  readonly "arguments": Record<string, never>;
  readonly "name": "read_inbox";
} | {
  readonly "arguments": {
  readonly "key": MutationKey;
  readonly "recipient": AgentId;
  readonly "text": string;
};
  readonly "name": "send_message";
} | {
  readonly "arguments": {
  readonly "key": MutationKey;
  readonly "message": string;
};
  readonly "name": "ack_message";
} | {
  readonly "arguments": {
  readonly "key": MutationKey;
  readonly "task": Work;
};
  readonly "name": "request_task";
} | {
  readonly "arguments": {
  readonly "page": number;
};
  readonly "name": "read_briefing";
} | {
  readonly "arguments": {
  readonly "digest": string;
  readonly "key": MutationKey;
  readonly "page": number;
};
  readonly "name": "ack_briefing";
} | {
  readonly "arguments": {
  readonly "query": string;
};
  readonly "name": "search_memory";
} | {
  readonly "arguments": {
  readonly "content": string;
  readonly "key": MutationKey;
};
  readonly "name": "propose_memory";
} | {
  readonly "arguments": {
  readonly "evidence": ReadonlyArray<string>;
  readonly "key": MutationKey;
  readonly "summary": string;
};
  readonly "name": "report_result";
} | {
  readonly "arguments": Record<string, never>;
  readonly "name": "heartbeat";
} | {
  readonly "arguments": {
  readonly "key": MutationKey;
};
  readonly "name": "quota";
};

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

export type Verdict = "approve" | "reject" | "supersede" | "forget";

export type View = {
  readonly "viewer": RequestId;
};

export type Volume = {
  readonly "cacheWrite": number;
  readonly "cached": number;
  readonly "input": number;
  readonly "output": number;
};

export type Watch = {
  readonly "after": Sequence;
};

export type Watching = {
  readonly "watching": Sequence;
};

export type Weights = {
  readonly "cost": number;
  readonly "quality": number;
  readonly "speed": number;
};

export type Work = {
  readonly "agent": AgentId;
  readonly "checks": ReadonlyArray<string>;
  readonly "goal": string;
  readonly "id": TaskId;
  readonly "kind": string;
  readonly "needs": ReadonlyArray<TaskId>;
  readonly "writes": ReadonlyArray<string>;
};

export type Frame = Request | Success | ErrorReply | Event;

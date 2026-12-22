# Task planning, scheduling and coordination

The [BR-07 walkthrough](PLANS.md) covers the current CLI and MCP fixture. The wider scheduling policy below includes future routing, verification, repair and promotion.

A plan is a versioned directed acyclic graph. A lead can propose a breakdown through MCP or a human can enter tasks directly. There is no mandatory planner API. A fixture planner builds the shipping scenario. If an enabled lead suggests tasks, treat its output as untrusted structured data, display changes and require approval before resources are reserved.

~~~json
{
  "id": "shipping-v1",
  "revision": 1,
  "maxParallel": 2,
  "tasks": [
    {"id":"cart","agent":"auto","kind":"ui","needs":[],"writes":["src/cart.ts"],"checks":["cart-unit"],"goal":"Show shipping eligibility"},
    {"id":"quote","agent":"auto","kind":"logic","needs":[],"writes":["src/quote.ts"],"checks":["quote-unit"],"goal":"Return the shipping price"}
  ],
  "combinedChecks":["shipping-parity","shipping-policy"],
  "limits":{"maxRepairs":1,"maxWallSeconds":900,"maxAttempts":4,"externalInference":false}
}
~~~

All task IDs are unique within the approved plan. Check IDs resolve to trusted local definitions. Missing dependencies, cycles, open-ended scopes, unavailable checks, a missing budget policy or impossible capabilities fail validation. Defaults come from the local profile. Revisions require reapproval. The fixture may deliberately pause at the missing policy decision.

## Three related lifecycles

| Entity | Allowed progression | Pauses and final states |
| --- | --- | --- |
| Task | draft → approved → queued → assigned → checking → review → accepted | blocked with reason at any admission or check step. Repair requeues a new attempt. Cancelled or failed ends scheduling. |
| Run | preparing → starting → running ↔ waiting → stopping → frozen | failed, cancelled or interrupted are distinct. A frozen run cannot write again. |
| Candidate | building → checking → eligible → approved → promoted | rejected, stale or inconclusive never promote. A changed manifest requires a new candidate. |

A task can have several run attempts. One run belongs to one task. Creation of an interactive agent includes a draft task and a user-approved work scope. Only a frozen submission can join a candidate. “Accepted” means the exact candidate reached the owned integration branch. “Finished” on a provider stream has no such meaning.

## Scheduling algorithm

1. Take the oldest approved ready task, tie-breaking by stable task ID. A dependency must have been promoted or explicitly frozen into the chosen dependency base. Record that base digest. Replacing a dependency invalidates downstream work until retested.
2. Ask [routing](ROUTING.md) for eligible profiles. Route after dependency readiness and re-evaluate when the selected provider is no longer usable. Freeze the plan revision, caps, allowed paths, baseline OID and approved fact IDs at admission.
3. In one transaction reserve all write paths, project/global capacity and attempt budget. On any overlap reserve nothing. Surface holder, contested scope and next action. Preserve queue age, allowing independent jobs past the hold.
4. Start the owned worker through a durable operation. Heartbeat every five seconds. Four missed heartbeats flag a suspect worker. Fence the old generation, preserve data and verify termination before reallocating. A missing heartbeat alone does not release write access.
5. When a writer stops, freeze and validate the diff. Release the worker slot. Transfer pending path holds to its integration group until promotion, explicit abandonment with work preserved, or a repair by the same task. Combine declared parallel siblings in one candidate. If planned siblings overlap, split the plan into consecutive groups before dispatch to avoid deadlock.
6. Evaluate isolated and combined checks. On failure attach the shortest available reproducer, bounded logs and target paths. Repairs require a new run ID, a fresh reservation and confirmed remaining budget. Default to one fixture repair, zero automatic live repairs. Stop if no progress, approval is needed or a quota is reached.

## Delegation and limits

Default child request depth one, fan-out two, maximum two active managed jobs per project. A child inherits a subset of parent authority. Parent and child cannot both own overlapping write paths. Split or transfer authority only after the earlier writer stops. Read-only review can use a separate snapshot. No self-approval or unbounded recursion.

A cancelled parent cancels queued children and requests graceful stop for active children. Preserve evidence and wait for verified exits. If a provider reaches a usage limit, pause and export a handoff. Do not silently switch accounts. Continue on a newly authorized provider from the frozen patch, current checks and allowed facts. Never attempt to transfer private model state.

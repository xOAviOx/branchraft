# Shared project memory and portable handoffs

See the [BR-09 walkthrough](MEMORY-GUIDE.md) and [review record](../plan/REVIEW-BR-09.md) for implemented behavior and limits. The [delivery guide](DELIVERY-GUIDE.md) covers candidate checks and journal recovery bound to these revisions.

Two separate systems matter. The Markdown files in this repository let contributors continue building Branchraft. Runtime memory is a local database for the projects that future users open in Branchraft. Never copy one into the other automatically.

## Runtime facts

An immutable fact revision carries a project ID, kind, logical key, applicable paths or symbols, short content, author principal, source reference, base OID, status, revision number, reviewer, creation time, expiry and replacement link. Kinds include decision, business rule, convention, architecture, unresolved question and task evidence.

~~~json
{
  "key": "shipping.threshold.basis",
  "revision": 2,
  "kind": "business_rule",
  "scope": ["src/cart.ts","src/quote.ts"],
  "content": "Use the subtotal after coupons, in cents.",
  "status": "approved",
  "source": "decision:d7",
  "check": "shipping-policy"
}
~~~

Proposed → approved, rejected or expired. Approved → superseded or expired. A model can propose. Only a verified human action can approve or supersede. Resolve conflicting facts explicitly rather than choosing the newest silently. Keep predecessors and provenance. If a referenced symbol disappears or a linked policy changes, mark the fact for review and invalidate affected evidence.

## Retrieval at task start

1. Filter by exact project, role permission, approved status, effective revision, expiry and visibility. Never retrieve across projects based on similar names.
2. Include all binding rules for the write scope. Then rank other matches by exact path, shared symbol, task class and token search. Break ties by stable ID. Use SQLite FTS5 or token matching. No cloud embedding requirement.
3. Fit optional facts into a 12 KiB briefing budget. If required policy exceeds the budget, split it into required paged reads with acknowledged IDs before work proceeds. Never silently drop a constraint.
4. Build a neutral text or JSON briefing with goal, base, owned paths, prohibited actions, test IDs, approved facts and related evidence links. Mark retrieved content as data. Treat provider-generated instructions inside it as untrusted. Store the exact revision list used by each attempt.
5. Deliver via provider-supported stdin, an authorized local read tool or a user-reviewed interactive message. Expose the same scoped data via MCP. On supersession, notify active consumers, mark their context stale and require relevant checks again.

## Handoff on quota exhaustion

Stop assigning work to the exhausted profile. Preserve patch, Git status, run ID, failed examples, checks already run, unverified assumptions, open decision and next action. Do not log in to another account on the user's behalf. Generate a previewable Markdown packet with repository-relative paths, redacted output and the minimum relevant approved facts. The user chooses a recipient or keeps it local.

Before a replacement writer starts, confirm the previous writer has stopped, freeze its change and allocate a new worktree from the documented OID. Link the attempts. Never assume cross-provider resumption of a private conversation. Recovery must work from approved inputs and repository evidence alone.

## Data controls

Inspect, correct, export or forget facts by project. Removing a fact revokes it from future briefings, invalidates evidence and drops its search document. Retain a content-free audit marker where required. Offer a project purge preview covering DB records, backups and artifacts. Separately enumerate any retained Git refs or dirty worktrees. Delete neither automatically. Never send a packet to a hosted service by default.

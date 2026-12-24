# Local state and recovery

See the [BR-02 store guide](STORE.md) for the implemented surface, checks and deferred integrations.

Use bundled SQLite via rusqlite with foreign keys enabled, WAL on a local filesystem, synchronous FULL for durable transitions and a bounded busy timeout. Only the daemon opens the application database. Use parameterized statements and one writer. Store UTC timestamps for display and monotonic elapsed time for durations. Separate operational records, private artifacts and in-memory PTY content.

## Schema contract

Names below are logical migration targets. Each durable entity has an opaque ID, creation time and, when mutable, a revision and updated time. Require project-scoped foreign keys for every project record. Use uniqueness constraints with project ID to prevent cross-project edges. Text enums have explicit allowed values. Nullable costs mean unknown.

| Tables | Required data and constraints |
| --- | --- |
| `projects`, `workspaces` | Canonical common Git directory plus local device identity unique. Root checkout, baseline OID, owned integration ref and workspace IDs. |
| `agents`, `profiles` | Display name, role, pin rank, provider preference. Approved binary path, version, model and capabilities. Never store provider credentials. |
| `plans`, `tasks`, `task_edges` | Plan revision and approval digest. Task outcome, class, scope, requirements, limits, state. Unique edges, no self-edge, validate DAG before approval. |
| `runs`, `worktrees` | Task ID, attempt number, agent ID, parent run, mode, provider, session reference, base OID, generation, state, timestamps, frozen commit. Unique task/attempt, canonical owned path and owner token. [Migration 007](../crates/store/migrations/007_worktree_ownership.sql) adds the source dirty flag, directory identity, phase and hold reason. |
| `claims`, `operations` | Canonical scope, access mode, holder, lease generation, heartbeat, release evidence. Durable operation key, request digest, state, result, expected Git OIDs. Unique project/principal/key. |
| `messages` | Sender, recipient, run, safe summary, body artifact ID, delivery sequence, receipt time and expiry. Unique sender/client message ID. |
| `facts`, `fact_revisions`, `run_context` | Logical key, typed status, scope, provenance, immutable revisions, predecessor, policy digest, approved actor, exact revisions consumed by each run. One active revision per key and scope. |
| `routes`, `usage_events`, `charges` | Policy version, eligible set, scores and rejection reasons. Unique run/source/event key, integer token categories, price source, quantity basis, currency, actual or estimate and reconciliation reference. |
| `candidates`, `candidate_runs` | Integration head, exact candidate commit, ordered run inputs, check and policy digests, lifecycle. Enforce immutable manifest after creation. |
| `checks`, `observations`, `approvals` | Candidate or run, command ID, input digest, status, duration, artifact, observer versions, sample seed, canonical values, actor and digest of approved evidence. |
| `events`, `artifacts` | Primary key project + increasing sequence. Typed event payload, subject and revision. Private relative artifact path, digest, size, expiry and owner. |

Index tasks by project/state/ready time, runs by task and generation, active claims by project, messages by recipient/sequence and facts by scope/key. Use SQLite FTS5 for approved searchable text if available, with a tested token-match fallback. Keep raw messages, worktree files and credentials out of the search index.

[Migration 008](../crates/store/migrations/008_plans.sql) records the immutable plan definition, approval time, pause flag, parent requests, stop reason, last heartbeat, scoped message target and delivery status, and result reports. The [coordination store](../crates/store/src/plans.rs) binds each approved task to a revision, its dependencies and its checked base. The CLI fixture permits one approved plan per private project.

[Migration 009](../crates/store/migrations/009_measurements.sql) adds a bounded `measurement` JSON column to `usage_events`. The [typed observation](../crates/domain/src/meter.rs) preserves raw counts, basis and optional estimate for each source and event ID. The session baseline is local. The client receives only [aggregate usage](PROVIDERS.md). Missing evidence stays unknown and the charges table is independent.

[Migration 010](../crates/store/migrations/010_memory.sql) adds private metadata, reviewer and expiry to fact revisions. `run_context` pins the current set, `context_history` retains the per-version dependencies and `briefing_pages` records exact acknowledgements. A changed page resets the acknowledgement gate and invalidates linked candidates in the same transaction. The [memory store](../crates/store/src/memory.rs) excludes older untyped facts from the reviewed index. On first planning open, earlier runs receive one initial briefing. Forgetting clears revision content and leaves audit metadata. Backups remain separate.

[Migration 011](../crates/store/migrations/011_routing.sql) adds project and task preferences, a receipt and decision count per assignment, and a finish record that survives subsequent edits. Earlier planning runs retain a legacy profile with unknown model and price. [The store](../crates/store/src/accounting.rs) checks capabilities, capacity and caps in the path reservation transaction. A held selection rolls back the assignment, claims, receipt and attempt number. Each human invoice line is unique by project, source and reference. A correction has a new reference, names the current line and preserves its run, currency and original time. Confirmed amounts must fit a nonnegative signed SQLite integer.

[Migration 012](../crates/store/migrations/012_delivery.sql) adds immutable proof payloads, exact per-candidate memory versions, durable delivery responses, initialization ownership and pending Git promotion records. The [delivery store](../crates/store/src/delivery.rs) links task checks to their verified context versions and retains the observations separately. A completed observed Git update can be finalized after a policy change. It cannot authorize another update.

## Atomic changes and restart

Every durable mutation follows a transaction. Validate principal, idempotency key and expected revision. Update the record, write any pending side-effect operation and append the new event. Commit, then notify subscribers. Record operation completion in a second transaction after observing its external effect. Never launch Git or a provider inside a SQL transaction.

On restart reconcile incomplete intents before new admissions. A [private snapshot](WORKTREES.md) uses the same run operation for the all-zero expected OID and proposed commit. Only the Git integrator can finalize the exact published snapshot and release that run’s claims. If the owned worktree exists, check its owner and expected commit before reuse. If a start may have succeeded, mark it interrupted and hold its claims until the old writer is confirmed stopped. For a promotion compare the actual ref against both expected and proposed OIDs. Never rerun a paid request merely because its response was lost.

Version migrations with ordered SQL, checksum and schema version. Before upgrading, stop writers, use SQLite's online backup API, verify integrity and free space, then migrate transactionally. Refuse newer schemas and preserve the previous backup on failure. Restore to a new directory first. Never copy just a live WAL database file.

## Retention defaults

Keep approved decisions and accepted change identities until explicit deletion. Expire sanitized diagnostic artifacts and raw message bodies after seven days and replay events after 30 days. Preserve unresolved evidence and idempotency records for unfinished operations. Keep a 100 MiB per-project artifact budget and alert before discarding needed evidence. If a required proof disappears, invalidate the candidate. Never delete user edits to reclaim space. [Portability and deletion](MEMORY.md) apply to context exports.

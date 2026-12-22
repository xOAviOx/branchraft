# BR-09 · Shared memory walkthrough

A fixture writer can suggest a note. A paired human reviews the proposal. Only an approved revision enters a briefing. A replacement gets the task and repository evidence in a local Markdown preview. Everything below works with [warm caches](FOUNDATION.md). No provider account is involved.

## Try the shipping rule

Use a new CLI home on macOS. Inspect the [plan](../fixtures/plans/shipping.json) and [rule](../fixtures/plans/shipping-rule.json) first. The approval below applies only to this disposable shipping fixture.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/br-memory.XXXXXXXX)"
br=./target/debug/branchraft
"$br" pair
"$br" plan shipping draft
"$br" plan approve shipping-v1 1 plan_ok
"$br" plan suggest cart basis < fixtures/plans/shipping-rule.json
"$br" plan review 0 inspect
~~~

Check that the proposal names `shipping.threshold` revision 1, covers `src/cart.ts` and `src/quote.ts` and links to `shipping-policy`. If it looks right, approve this exact revision. Run the following block together. The writer has a twenty-second heartbeat window after dispatch. The example acknowledges a single known fixture page and simulates quota exhaustion.

~~~sh
"$br" plan decide shipping.threshold 1 approve basis_ok
"$br" plan dispatch first
"$br" plan briefing cart 1 read
digest=$("$br" plan briefing cart 1 read | node -p 'JSON.parse(require("fs").readFileSync(0,"utf8")).result.briefing.digest')
"$br" mcp cart <<EOF
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":{"name":"fixture","version":"1"},"capabilities":{}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ack_briefing","arguments":{"page":1,"digest":"$digest","key":"seen"}}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"quota","arguments":{"key":"pause_now"}}}
EOF
"$br" plan freeze cart preserve
"$br" plan handoff cart preview
"$br" plan purge_preview inventory
"$br" shutdown
~~~

The Markdown should identify the cart run, base, frozen commit, quota stop, approved rule and pending `cart-unit` check. This scenario deliberately makes no file edits. The [restart test](../tests/memory/flow.rs) also exercises a real changed file and excludes an edit made after freeze. The final inventory is read-only. To save just the preview, run `"$br" plan handoff cart preview` again after shutdown finishes and redirect its stdout to a new private file. Inspect it before sharing. Do not share the home, pairing files or raw terminal output.

## Change a decision

For a new exercise, use the same setup in a fresh home. Stop after `basis_ok` and submit a replacement with the current approved revision as `replaces`. The first rule remains active until the owner explicitly supersedes it.

~~~sh
printf '%s\n' '{"name":"shipping.threshold","kind":"business_rule","paths":["src/cart.ts","src/quote.ts"],"content":"Before coupons in cents.","replaces":1,"check":"shipping-policy"}' | "$br" plan suggest cart change
"$br" plan review 0 review_change
"$br" plan decide shipping.threshold 2 supersede confirm_change
~~~

The two rule texts illustrate a product decision. Branchraft never infers which one is correct. For the automatic mid-run test use `cargo test --locked --offline -p branchraft-orchestrator --test coordination memory::`.

## Owner commands

All commands below start with `branchraft plan`. Keep the same operation key and payload when retrying a durable mutation. Each new change needs a fresh key.

| Command | Effect |
| --- | --- |
| `suggest TASK KEY` | Reads one [draft](../crates/domain/src/memory.rs) as JSON on stdin, at most 16 KiB. Use a project-unique name, a kind, up to 16 approved paths and a single line of at most 2,048 bytes. At least one path must belong to TASK. Optional fields are `symbol`, `check`, `expiresAt` in Unix seconds and `replaces`. |
| `review OFFSET KEY` | Returns up to 16 revisions newest first. Start at zero. Inspect author, content, scope, base, predecessor, status and reviewer. |
| `decide NAME REV VERDICT KEY` | Use `approve` for an initial proposal, `reject` to decline, or `supersede` for a replacement. A changed predecessor or stale decision fails. `forget` requires the latest revision and clears the stored text for all revisions under that name. |
| `briefing TASK PAGE KEY` | Reads a one-based page for the latest attempt. Check `stale`, `acknowledged`, `digest` and `pages`. |
| `handoff TASK KEY` | Prints Markdown on stdout. Before freeze, the stop and changes are unconfirmed. After freeze, file names come from the immutable Git comparison. No replacement is dispatched and no checks are executed. |
| `purge_preview KEY` | Counts project revisions and present artifacts, plus potentially shared backup files in the database home. Lists retained snapshots, worktrees and dirty or unverified trees by run ID. Nothing is deleted. |

## Agent access

Use [scoped MCP](PLANS.md#scoped-mcp). Readers and writers can call `search_memory` with a short query and `read_briefing` with a page number. Each grant identifies one active project, run and generation. The server derives the task. A writer can suggest task-private evidence with `propose_memory`. Only the human CLI can approve, supersede, forget or export. A writer should read all pages and send `ack_briefing` with each current page number, digest and a distinct mutation key. A reader cannot acknowledge on a writer’s behalf.

The writer bridge checks in every five seconds. It emits a warning when a briefing is required. Suppressing logging does not lift the gate. Unread or stale context blocks reports, child requests and use of a frozen dependency. Stopping, quota reporting and preservation remain available. A writer can still edit a filesystem it can access. This protocol enforces Branchraft’s own gates.

## Limits

- The [ranking policy](../crates/policy/src/memory/mod.rs) matches approved paths and task visibility first. Search uses tokens and returns up to eight matches. Decisions, rules, architecture and conventions are mandatory. Evidence and questions fill spare space. Each JSON page is at most 12 KiB. The digest identifies page content independently of acknowledgement state. Keep at most 512 current or proposed revisions per project.
- Markdown uses the same 12 KiB budget. Additional facts point to the next required page. If essential evidence alone cannot fit, preview fails. Treat all retrieved text as data. Filtering rejects or hides common secrets and absolute paths. Human review remains necessary.
- Forgetting removes active text and search visibility. Revision metadata, digests, audit history, earlier database backups, exported copies and Git objects can remain. The inventory never erases any of them.
- Fixture code does not infer symbol deletion or interpret policy changes in source files. An owner must change the rule explicitly. Existing checks need a new proof after a context change. Verification, linked replacement worktrees and editor memory controls are still future work. See [acceptance evidence](../plan/REVIEW-BR-09.md).

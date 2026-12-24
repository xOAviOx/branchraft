# BR-08 · Provider replay and usage

The [provider library](../crates/providers/src/lib.rs) runs two synthetic profiles. Both use the [same local shell fixture](../fixtures/providers/shim.sh) in a disposable directory. The daemon and VS Code still launch only the bundled Branchraft fixture. **Every live version of Codex and Claude Code remains unverified and disabled.** No account, sign-in or model access is needed.

## Replay a session

From a checkout with [warm caches](FOUNDATION.md), run the example and the adapter tests.

~~~sh
cargo run --locked --offline -p branchraft-providers --example provider_replay
cargo test --locked --offline -p branchraft-providers --test adapters
~~~

The [example](../crates/providers/examples/provider_replay.rs) deliberately repeats a result and resumes one session. Each row below shows the amount attributed to that attempt. All quantities are synthetic.

| Attempt | Input | Uncached | Cache read | Cache write | Output | Estimated micro-USD |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Codex initial | 50 | 38 | 12 | 0 | 15 | Unknown |
| Claude initial | 17 | 10 | 4 | 3 | 6 | 12,345 |
| Claude resumed | 8 | 6 | 1 | 1 | 3 | 7,656 |

The second Claude result reports 25 input tokens and a session estimate of 20,001 micro-USD. Subtracting the first result assigns only 8 tokens and 7,656 micro-USD to the new attempt. Without a reliable starting total the allocation stays unknown. These runs create no billing entries.

## Inspect a durable run

To try the [daemon](DAEMON.md) independently, start a single managed fixture job in a fresh private home on macOS. This uses the built-in fixture so the numbers differ from the replay above.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/br-usage.XXXXXXXX)"
br=./target/debug/branchraft
"$br" pair
"$br" agent create a Test agent
"$br" submit t submit
"$br" run t a managed once
run_id=$("$br" snapshot | node -p 'JSON.parse(require("fs").readFileSync(0,"utf8")).result.runs[0].run')
"$br" usage "$run_id" 1
~~~

The [v1 response](../fixtures/protocol/measured.jsonl) can initially be incomplete. Repeat the read after the run exits. Expect one record, 8 input tokens, 3 output tokens and a null estimate. To check persistence, issue `"$br" shutdown`, allow the daemon to finish closing its socket, then repeat the usage read with the same home and run ID. The CLI starts a new daemon. Shut it down again when done. Keep the private home out of Git.

## Launch boundary

[Profile detection](../crates/providers/src/profile.rs) parses version strings and complete flags. Inspecting supplied help alone can never enable a profile. Only a canonical, executable copy of the checked-in shim with the expected basename, byte content and synthetic version `0.0.0-branchraft` is admitted. Place the copy in a private directory outside the working tree. The examples never search PATH for a provider.

- The [Codex fixture](../crates/providers/src/codex/mod.rs) models a single `exec --json --sandbox workspace-write -` turn. It checks separate help for exec and resume. The protocol references are [non-interactive mode](https://developers.openai.com/codex/noninteractive/) and the [CLI reference](https://developers.openai.com/codex/cli/reference/).
- The [Claude fixture](../crates/providers/src/claude/mod.rs) models `-p --output-format stream-json --verbose` with an optional explicit `--resume` ID. See [the CLI reference](https://code.claude.com/docs/en/cli-reference) and [programmatic use](https://code.claude.com/docs/en/headless).
- Fresh interactive profiles take no prompt arguments and use a PTY. Managed profiles send at most 64 KiB including the newline through stdin. The child receives only a scratch HOME, TERM, LANG and SHELL. No API-key fallback, permission bypass or implicit selection of the last provider session is available.
- Resume requires a closed process group, a reported or interrupted predecessor, the same provider and project, an explicit provider-issued ID and a different run ID. The parser checks the resumed session. This path requires the prior in-memory session handle. It does not restore provider sessions after daemon restart.

## Handling output

The [runtime](RUNTIME.md) frames split lines and bounds the history. The [decoder](../crates/providers/src/stream.rs) ignores consecutive byte-identical lines, validates event order and retains normalized facts. Only a valid terminal success with a successful process exit and closed group can report completion. A permission request, auth failure or quota condition stops progress for human intervention. Malformed data, missing success or conflicting terminal records cannot approve work. Raw responses, tool arguments and stderr text stay out of the usage table.

The [meter](../crates/domain/src/meter.rs) counts cache reads and writes inside input and reasoning inside output. Codex turn counters are deltas. The Claude fixture treats the final result as cumulative and converts decimal estimates to integer micro-USD, rounding half up. See [Claude cost tracking](https://code.claude.com/docs/en/agent-sdk/cost-tracking). When interruption or a malformed line ends the stream before a final result, the latest valid counts per assistant response can still be retained. A cumulative result supersedes those fragments. A failed run can have measurable usage.

The daemon writes the observed records on process exit before retirement. A daemon crash before this write can leave missing evidence. [Migration 009](../crates/store/migrations/009_measurements.sql) keeps the normalized source, event ID, basis, counters, optional estimate and applicable session baseline private. [Storage](../crates/store/src/usage.rs) validates run generation and accepts at most 256 distinct records per run. Identical retries are safe. Conflicting IDs, mixed bases and decreasing cumulative counters roll back the batch. The paired client reads aggregates only. Routing, reconciliation and confirmed charges belong to [BR-10](../plan/COORDINATED-WORK.md#br-10).

## Dependencies

This change reuses locked workspace packages. `sha2` fingerprints consecutive lines without retaining text. `serde_json` raw values preserve decimal precision. `tempfile` isolates the tests and example. Each is available under MIT or Apache-2.0. Alternatives include retaining raw bytes for comparison, writing a separate decimal JSON reader and managing temporary directories manually. The offline commands above cover the selected dependencies. The store is a local test dependency only.

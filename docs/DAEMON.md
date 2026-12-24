# Local daemon and CLI · BR-04

For the separate Git-backed planning fixture, see the [BR-07 CLI and scoped MCP walkthrough](PLANS.md).

The [daemon](../crates/daemon/src/main.rs) owns one SQLite store and the terminal runtime per paired home. The [CLI](../crates/cli/src/main.rs) connects to it. Both use [protocol v1](PROTOCOL.md). The only project is `p1` and the only executable it can launch is the bundled fixture. Work happens under `scratch/<run>`. There is no checkout, AI account or billable call in this exercise.

## Try a terminal

On macOS, use the [pinned tools and warm caches](FOUNDATION.md). Build the three binaries together. Choose a new, short private directory outside the checkout. The canonical socket path must fit in 103 bytes.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/branchraft-demo.XXXXXXXX)"
br=./target/debug/branchraft
"$br" pair
"$br" doctor
"$br" agent create a1 Alpha create_alpha
"$br" agent rename a1 1 "Alpha UI" rename_alpha
"$br" agent pin a1 2 true pin_alpha
"$br" agent list
"$br" submit t1 queue_t1
"$br" run t1 a1 interactive launch_t1
"$br" snapshot
~~~

`pair` explicitly trusts the local build. `doctor` starts the daemon if needed. It shows the instance, package version, architecture, schema, free bytes, fixture availability, project trust, recovery status, active count and `liveProviders: false`. Trust here applies only to the built-in fixture. No workspace discovery or external provider probing takes place.

The submission uses the fixed `fixture` plan at revision 1. The store creates, approves and queues that synthetic task atomically at revision 3. The optional final argument to `run` is the task revision and defaults to 3. Each mutation has its own key. Retry an ambiguous request with the identical key and body. A different body under the same key fails with `key_conflict`. After a stale revision, refresh and choose a new key for the revised operation.

`run` returns the durable `preparing` receipt even on replay. Use the snapshot to check the current state. For this one-run example the following command reads its ID from the snapshot.

~~~sh
run_id=$("$br" snapshot | node -p 'JSON.parse(require("fs").readFileSync(0,"utf8")).result.runs[0].run')
"$br" console "$run_id" 1
~~~

Wait for `ready`. Type `size`, then a line of Unicode text. Press **Ctrl+]** to detach. Reopen the console to see a partial redraw. Detaching leaves the session running. The second argument is the generation. To end it, detach again and use the same ID and generation.

~~~sh
"$br" stop "$run_id" 1 stop_t1
"$br" snapshot
"$br" doctor
~~~

A stop acknowledges `stopping`. Wait until `active` reaches zero before launching the next task on this agent. Try a one-shot structured job and repeat the exact command to see the saved admission.

~~~sh
"$br" submit t2 queue_t2
"$br" run t2 a1 managed launch_t2
"$br" run t2 a1 managed launch_t2
"$br" snapshot
"$br" doctor
~~~

A completed job appears once as `exited`. A stopped session becomes `cancelled`. The task ends `blocked` because the fixture provides no verified candidate. Failures also leave the task blocked. Once there are no active or uncertain writers, use `"$br" shutdown`. An idle instance without clients exits after 60 seconds. The private home persists. Do not commit, share or reuse its pairing file for another build.

## Read managed usage

Use `"$br" usage "$run_id" 1` with the **managed** run ID and generation from the snapshot. The example above first assigned `run_id` to an interactive session. For a self-contained example, follow the [BR-08 walkthrough](PROVIDERS.md#inspect-a-durable-run). Results survive a completed shutdown. Wait for the old daemon to exit before reconnecting. A null price means no estimate is available.

## Connect an editor client

Use the [33 example frames](../fixtures/protocol/daemon.jsonl) as post-authentication examples. They combine two connections, substitute stable sample identifiers and include replies and events. They are not an input script. The [Rust tests](../crates/wire/tests/codec.rs) and [TypeScript tests](../protocol/test/codec.test.mjs) check the same bytes. The original in-memory BR-01 example uses a different synthetic plan and snapshot.

- Start with `project.open` or `project.snapshot`, project `p1` and empty parameters. Keep decimal string cursors lossless. The snapshot includes agents, tasks, runs and `needsRecovery`. `agent.list` puts pinned entries first. Names have a 96-byte limit. A fixture home accepts up to 256 agents and 512 tasks.
- Open a separate connection for `project.watch` with `after` equal to the last applied cursor. The first result echoes `watching`. Apply subsequent events in order, including the task and run in a single assignment event. Refresh the snapshot for mode, release and recovery details. On a gap, disconnect with uncertain progress or `resync_required`, take a new snapshot and resubscribe. A cursor outside retained history, ahead of the head or more than 256 events behind requires resynchronization.
- Bind one interactive viewer per connection with `term.attach` and the exact run and generation. Render the initial partial redraw, then use `term.poll` for output, redraw or idle. Decode base64 output with a streaming UTF-8 decoder. Back off on idle and finish when closed. Terminal sequences are separate from project cursors.
- On focus request `term.focus`, keep the returned lease private and start the input sequence at `"1"`. Send `term.resize` and `term.input` only from that foreground viewer. Limit input to 16 KiB before base64 encoding. After a short write advance the sequence and send only the unaccepted suffix. Never resend uncertain input. A new focus invalidates the previous lease. Use `term.blur` on backgrounding and `term.detach` on close.
- Gate all control operations in the trusted host. Keep paths, raw RPC, credentials and executable selection out of webviews. Enforce Workspace Trust before using any daemon in BR-05.

For a local debugging client, `rpc` handles hello and accepts one complete v1 request per line. Watch consumes its own connection until interrupted. Run these in the shell with the same home while the demo is active.

~~~sh
printf '%s\n' '{"method":"project.snapshot","v":1,"id":"s","project":"p1","params":{}}' | "$br" rpc
"$br" watch 0
~~~

## Ownership and recovery

`pair` creates a 0600 `host.pair` in a 0700 home with a random credential and fingerprints of the sibling daemon and fixture. The host and server check peer UID on a 0600 Unix socket. A process lock elects one owner. Reclaiming a stale socket requires the recorded device and inode and a refused connection. The server limits concurrency to 24 clients and 32 queued calls. At most four runs may be active, including up to two managed jobs and one active run per agent.

This disposable pairing is limited to the trusted fixture demo. Use a new home after rebuilding binaries. The editor still needs OS-backed secret storage. Same-user malicious code can read user files. See [security boundaries](../SECURITY.md).

1. Only a fresh launch receipt can dispatch. In `preparing` the store has committed the claim and a zero guard. The runtime cannot spawn yet.
2. Create a private writer lock with a random nonce. Flush it, record a digest of the device, inode and nonce and transition to `starting` atomically. Only then may the runtime spawn. Its guarded fixture must hold that lock and check for revocation before working. It cannot create child process trees in this mode.
3. On startup the store marks outstanding live runs `interrupted` and retains claims. An unarmed receipt proves dispatch never began. For an armed operation the daemon must find the exact original lock, acquire it and persist a revocation marker before confirming closure. Late starts then refuse to work.
4. A missing, replaced, unknown or still-held lock keeps `needsRecovery` true and prevents new launches. Preserve the original home and investigate. Do not fabricate a replacement file, delete a claim or infer closure from a PID. The daemon retries every 250 ms. Confirmed recovery releases the claim and preserves `interrupted` on the run.

## Dependency review

`cargo test --locked --offline -p branchraft-cli --test ipc` exercises these dependencies from warm caches. Review [Cargo.lock](../Cargo.lock) with `cargo metadata --locked --offline --format-version 1`.

| Dependency | License and purpose | Alternative |
| --- | --- | --- |
| base64 0.22.1 | MIT or Apache-2.0 for arbitrary terminal bytes in JSON | Hex encoding adds more wire overhead. |
| getrandom 0.4.4 | MIT or Apache-2.0 for OS randomness in pairing, viewer IDs and nonces | Platform-specific random device code. |
| nix 0.28.0 | MIT. Adds peer credential and polling support to the runtime dependency. | Separate OS-specific bindings. |
| memoffset 0.9.1 and autocfg 1.5.2 | MIT and MIT or Apache-2.0 respectively. Transitive layout and compiler helpers for socket support. | A different socket wrapper changes the transitive set. |
| rustix 1.1.6 and sha2 0.11.3 | Both available under MIT or Apache-2.0. Reused for terminal size, free space and stable fingerprints. | Additional OS wrappers and a separate digest library. |

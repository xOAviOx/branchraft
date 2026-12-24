# Agent runtime and provider integration

See the [BR-03 runtime guide](RUNTIME-GUIDE.md) for the implemented fixture, exact limits and integration instructions. The [BR-08 guide](PROVIDERS.md) covers synthetic adapter profiles, structured output and resume. The matrix also includes live targets that remain disabled.

## Two execution modes

| | Interactive | Managed job |
| --- | --- | --- |
| Transport | PTY, foreground viewer sends input | Process pipes with structured provider output |
| User view | Live native editor terminal | Read-only activity stream and result summary |
| Completion | User stops writer and submits changes | Adapter confirms final result, exit, cancellation state and closed writer |
| Usage | Unknown unless backed by reliable telemetry | Normalized structured events, with price and coverage labels |
| Reconnect | Reattach to live daemon or explicitly resume a supported session | Recover recorded evidence or start a distinct approved attempt |

## Adapter contract

Implement `probe`, `capabilities`, `prepare`, `spawn`, `parse`, `interrupt`, `stop`, `resumeSpec` and `usage`. Input is a validated execution profile, project-scoped run context and owned working directory. Output is an argv vector, environment allowlist, mode-specific parser and structured events. Keep provider names out of the scheduler. Probe only explicitly enabled, resolved executables. Version checks must not trigger inference, auto-installation or sign-in.

Normalize events to started, activity, waiting, message, usage, result, exit and failure. Emit no private reasoning or raw tool arguments into project history. Preserve provider response IDs for de-duplication when available. Capture stderr separately with a strict limit and sanitization. Unknown event fields may be ignored. Missing terminal success records, error results or malformed output become inconclusive or failed, even on exit zero.

## Provider matrix

| Adapter | Implementation target | Offline proof |
| --- | --- | --- |
| Fixture | Local deterministic child executable supporting PTY and JSON lines. Modes for normal output, attention, timeout, errors, partial events, scope violations and shipping rule disagreement. | Full suite runs with external model executables and credentials absent. |
| Codex | Interactive `codex` or managed `codex exec --json --sandbox workspace-write -` using stdin. Resolve supported flags against installed help. Parse item events, final message, errors, turn completion and usage. | Hand-authored sanitized [event fixtures](https://developers.openai.com/codex/noninteractive/) including cached and reasoning token fields. |
| Claude Code | Interactive `claude` or managed `claude -p --output-format stream-json --verbose` with prompt on stdin. A JSON result mode is a fallback when supported. Honor configured approvals. | Synthetic [structured results](https://code.claude.com/docs/en/headless), failure exit, permission denial, limit and cumulative estimate examples. |

CLI forms are design targets. Check help and version before enabling. No automatic use of an API-key fallback, permission bypass, elevation, provider-specific hook installation or global configuration rewrite. If an account mode, prompt or directory cannot be used safely, hold the task and offer interactive setup. Require explicit confirmation before any real run. Only the fixture adapter is enabled in a fresh profile.

## Process and display contract

- Run child groups in the assigned local worktree. Set initial dimensions before first prompt. Keep reader and writer tasks independent. Graceful interrupt first, allow five seconds, terminate only verified owned descendants. Reap and close descriptors. Never kill a process by a stale PID.
- Use portable-pty with a bounded terminal model such as vt100 behind an interface. Test resize, escape sequences, alternate screen, wide text and supported CLI redraw behavior early. If accurate replay fails, label it partial and request a redraw. Do not claim a guaranteed terminal snapshot.
- Maintain one writer lease and additional read-only viewers. A lost lease blocks input. Forward raw keystrokes only from the active native terminal. While attached let one terminal answer supported device queries. Strip unsafe control sequences such as clipboard writes from forwarded data. When detached store only bounded display state. Do not replay control queries on reattach.
- Store at most 2 MiB per run of transient terminal history in memory. Redact known credentials from diagnostics. Do not persist raw terminal contents. Backpressure drops a slow viewer into redraw mode without blocking the provider.
- A closed tab detaches. Stop cancels the job, preserves work and releases claims only once safe. A terminal that is waiting for authentication, intervention or quota appears explicitly. No synthetic keystrokes to dismiss a permission dialog.

## Messaging

An assigned peer can send an explicit, bounded message to another assigned peer. Record acceptance once. Use the recipient's authorized MCP inbox or a supported structured continuation. Mark delivery only on successful retrieval and acknowledgement separately. Never append unsolicited strings to an interactive shell or an unrelated authorization prompt. Show unsupported delivery as pending and allow the person to forward it. See [wire and MCP](PROTOCOL.md).

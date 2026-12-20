# Trust boundaries and safe defaults

Branchraft is designed for a local developer using trusted repositories. Worktrees separate edits, not user accounts. A process running as the same OS user can potentially access other files. Do not present a PTY, worktree, environment allowlist or socket credential as protection from malicious same-user code.

## Principals and powers

| Actor | Allowed | Denied |
| --- | --- | --- |
| Human in trusted extension or CLI | Approve scopes, providers, policies, memory and local promotions. Review exports. | Changing refs outside the owned namespace through Branchraft. |
| Webview | Display sanitized projections. Request named actions on visible IDs. | File access, arbitrary commands, credentials, acting on stale generations. |
| Runtime agent | Assigned work and authorized inbox, approved memory reads, suggestions and evidence. | Direct control of peers, policy approval, billing changes, raw DB, Git promotion, unrestricted child creation. |
| Check runner | Run a named reviewed check on the frozen candidate with disposable inputs. | Provider credentials, install scripts by default, access to human control channel or production services. |

## Required controls

- Check [Workspace Trust](https://code.visualstudio.com/api/extension-guides/workspace-trust) before resolving project executables, hooks or task definitions. In restricted mode show static help only. No daemon autostart, provider probe or repository command. Reject remote, virtual and untrusted workspaces in the first release.
- Resolve binaries outside project-controlled search paths. Use argv arrays and explicit working directories. Never construct shell commands from messages, task text, branch names or file paths. Trust local check definitions via owner-reviewed digests stored outside the checkout. Do not run arbitrary repository manifests automatically.
- Limit local sockets and state to the current user. Keep host credentials out of child environments. Give the MCP bridge only short-lived, revocable project/run authority. Authenticate every privileged method. Use a local human confirmation surface for changes to privileges. Agents may propose, never grant.
- Use [VS Code webview guidance](https://code.visualstudio.com/api/extension-guides/webview). Set default-src none, nonce-bound scripts, local packaged styles/images, no remote resources, minimal resource roots and no command URIs. Validate message shape, size and view generation. Render untrusted text with textContent. Constrain link destinations.
- Strip credential-like values before persistence. Exclude .env files, credential stores, shell history, raw prompts and terminal logs from exports. Never persist private model reasoning. Use provider-managed authentication. Show exactly which content is sent when a live provider is enabled. Never promise zero disclosure to a cloud model the user chooses.
- On a developer machine, the approved offline demo executes only bundled trusted fixture code. Real generated changes and third-party tests are executable code. Use disposable isolated environments with no host credentials and denied network for untrusted input. If isolation cannot be enforced, block unattended execution and surface an explicit manual review step. Do not equate spawn options or a scrubbed environment with network isolation.
- Preserve provider permission controls. No automatic sign-in, hidden fallback, unbounded retry, remote sync or push. Stop dispatch on uncertainty about consent, scope, quota, or recovery. Keep lockfiles and third-party notices. Review dependency changes before enabling install scripts.

## Failure and incident handling

Pause the queue, revoke affected run grants and stop verified workers. Preserve the smallest redacted incident record with timestamps, run IDs and candidate OIDs. Reconcile actual repository state with the journal. If a secret may have been disclosed, notify the owner privately, identify affected services, and require credential rotation outside the app. Never place secret values in issues or commits. Document the fix and add a regression case before restoring unattended operation.

Test the negative cases under [the verification plan](docs/TESTING.md). The same-user trust limitation remains even with all these controls.

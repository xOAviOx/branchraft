# VS Code interaction and visual specification

Use [the pinned reference study](FACADE.md) for the source and screenshot. Build for the desktop editor on macOS first. Match the compact interaction pattern using original icons and the user's active theme. The default surface is one list. Avoid a permanent header of metrics, decorative cards, proprietary artwork or a second navigation rail.

## Default composition

~~~text
Activity bar     Sidebar, about 252 px             Editor group
┌───┬────────────────────────────────────┬─────────────────────────────────┐
│   │ Branchraft        Filter ↶ +  …    │ Lead     Cart     checkout.ts   │
│ ◇ │                                    ├─────────────────────────────────┤
│   │ Pinned                             │                                 │
│   │ ● Lead    Review shipping policy   │ [Live CLI terminal]             │
│   │ ○ Scout   Waiting for cart         │                                 │
│   │                                    │ > Compare checkout and cart     │
│   │ shop / checkout                    │                                 │
│   │ ● Cart    Update banner            │                                 │
│   │ ! Quote   Decide shipping rule     │                                 │
│   │ × Tests   Check failed             │                                 │
│   │                                    │                                 │
└───┴────────────────────────────────────┴─────────────────────────────────┘
~~~

This is a layout sketch. Use VS Code's native view title and toolbar, QuickPick, diff editor and terminal tabs. Never render a mock editor inside the sidebar. A managed job tab shows a read-only event stream with a **Managed** title. An interactive tab accepts keyboard input and mirrors a real PTY. Label the mode in the picker, accessible description and tab tooltip.

## Anatomy and sizing

| Element | Behavior |
| --- | --- |
| Activity icon | Original 24-unit monochrome line icon. Badge is the count of distinct unresolved attention items in scope. It clears on resolution. |
| View title | Filter, Resume, New agent, overflow in that order. Include command palette alternatives. Keep labels in accessible names. |
| Groups | Pinned first. Other rows grouped by source project and optional task area. Never group by temporary worktree path. Collapse headings independently. Pinned rows appear once. Stable order by saved pin rank or creation sequence. |
| Compact | Default height 26 px at standard zoom. 8 px horizontal inset, 16 px glyph, 6–8 px gap, semibold name, one dim preview, trailing ellipsis menu on hover or keyboard focus. |
| Comfortable | Optional 44 px minimum with 28 px original glyph, name over a second line of supporting text. Keep the entire row actionable. |
| Typography | Inherit `--vscode-font-family`. Default 13 px body and 12 px labels where the theme lacks sizing. Give content room to grow with zoom and accessibility settings. |
| Selection | Use `--vscode-list-activeSelectionBackground` and its foreground. Use inactive selection, hover, description and focus border theme tokens for their named states. Small 4 px radius. No custom gradients or remote fonts. |
| Narrow widths | At 180 px keep state, name and menu accessible. Clip preview first. At 240 and 360 px show progressively more. Full accessible label and tooltip include reason and location. |

## Commands and behavior

Use the `branchraft.` command prefix. Expose `newAgent`, `resumeAgent`, `filterAgents`, `newPlan`, `showChecks`, `showMemory`, `showUsage` and `doctor` in the command palette. Add row commands for focus, pin, rename, message, inspect changes, review permissions and stop.

- **New agent** → folder if ambiguous → interactive or managed → provider/model or Auto → role and task → for managed work, scopes, checks and limits → show route and resource conflicts → Start. Back preserves selections. Escape leaves no half-created run. Fixture uses a generated scratch repository.
- **New plan** → paste an outcome or structured tasks → preview dependencies, write scopes, estimated usage and exclusions → approve dispatch. Users can edit or remove a task, split a scope or switch providers. If no planner is enabled, offer manual rows and a fixture example.
- **Open** → focus the existing editor tab for that run, otherwise attach. Closing detaches. Stop is an explicit action with a summary of retained changes. Resume chooses live reattachment, provider-supported continuation, or a new run from the saved handoff. Explain the difference.
- **Checks** → a secondary editor view for the selected task. Show base and candidate IDs, paths, gates, failed input, retry count and native diff links. A decision reads “A $100 cart has a $0.01 coupon. Should shipping be free?” Options are Before discounts, After discounts, and Defer. State which behavior will change. Require a separate action for local promotion. Stale evidence disables approval.
- **Usage** → secondary view with counts, time, estimates, actual charges, missing coverage and rework by agent. Filter by provider, project and time. Explain the route beside one selected run. **Memory** shows source, status, affected paths, revision and supersede action. No permanent dashboard.

## State, accessibility and security

The row summary takes the most actionable fact first. Show failure, disconnected, user decision, scope hold, checking, running, ready for review, accepted, idle in that priority when facts overlap. Preserve underlying state while disconnected. Red error, amber attention, green activity and dim idle use theme colors plus a shape and readable text. A running dot never means tests passed. Never show a private terminal line by default. Use task titles or a sanitized requested summary.

Empty state offers **Start fixture** and **New agent**. Restricted workspaces show a trust explanation with no process start. Unavailable provider offers another enabled choice. Unknown versions show diagnostic details. A lost connection shows the last observation time and Retry. No repeated notifications on redraw.

Use one Tab stop for the list with arrow navigation, Home/End, Enter/Space open, F2 rename, Shift+F10 menu, Escape close or return focus. Type-ahead matches names. Preserve selection on updates. Announce attention transitions once via a polite live region. No auto-focus when a background task finishes. Respect reduced motion, light, dark and high contrast. Native commands remain usable without the webview.

The host builds a sanitized snapshot and random page generation. The page posts only typed intents containing that generation, visible object ID and revision. Reject stale or invisible targets. Never accept arbitrary commands, file paths, HTML or shell input through the panel. See [security](../SECURITY.md).

## Visual sign-off

Capture local screenshots in the Extension Development Host at 180, 240 and 360 px, compact and comfortable, with one interactive tab and two file tabs. Test empty, running, held, stale, approval and long-name states. Compare hierarchy and density against the linked upstream reference. Report keyboard and screen reader results separately. See [T08 and T09](TESTING.md).

# Model selection, limits and attribution

Try the [BR-10 walkthrough](ROUTING-GUIDE.md) with the [synthetic profile set](../fixtures/cost/profiles.json). The first router is deterministic and free to run. The developer can inspect every choice, change its priorities or pin an eligible profile. The unit of comparison is provider + model + mode + task class + project. Record CLI version and policy revision for every decision.

## Eligibility before ranking

Maintain profiles with detected availability, supported input and tool capabilities, context limit if known, approved workspace, account mode, optional rate card and effective date, measured availability and a manually set class rating from 0 to 1. Do not build in fictional leaderboards or prices.

1. Remove disabled, incompatible, rate-limited, over-capacity, unauthorized or untrusted profiles. Required capabilities and context must fit. A live profile needs a separate opt-in. The offline fixture is eligible only in fixture workspaces or tests.
2. In offline mode disallow all external inference and API credentials. A zero-dollar cap alone cannot enforce this. In subscription mode require an explicitly confirmed account configuration without metered fallback. If it cannot be established, pause. API billing is outside the initial implementation.
3. For caps require known conservative bounds. If unavailable, exclude the profile or request a revised limit. A cost estimate is not a provider-enforced hard cap. Enforce local attempts, wall time, concurrent runs and task count independently. Never retry a partial paid request automatically.

## Ranking v1

Use the last 30 comparable completed tasks per profile. Let `Q = (first_pass_accepts + 5 × prior) / (completed + 5)`. Use the configured capability prior or 0.5 when unset. Exclude user-cancelled work unrelated to quality. Show the sample size and treat fewer than five cases as provisional.

For known spend, `C = 1 / (1 + predicted_cost / reference_cost)`. Use the profile's comparable median cost including rework or a versioned rate card times an explicit token estimate. Set a positive local reference per task class, using the median positive candidate estimate if available. If all known prices are zero, give those profiles 1. Unknown cost gets 0 for the cost component and an explicit unknown marker. For comparable latency use `S = 1 / (1 + median_seconds / target_seconds)`. Default target 300 seconds. Unknown latency receives 0.5.

| Policy | Quality Q | Cost C | Speed S |
| --- | ---: | ---: | ---: |
| Economy | 0.35 | 0.55 | 0.10 |
| Balanced | 0.60 | 0.25 | 0.15 |
| Quality | 0.85 | 0.05 | 0.10 |

Rank by weighted sum, then higher Q, then stable profile ID. Sample normalized inputs A=(0.90,0.20,0.50) and B=(0.75,0.90,0.60) give Balanced scores 0.665 and 0.765. Quality ranks A first at 0.825 over 0.7425. Store the profile set, exclusions, readings, weights and explanation. A manual override bypasses ranking only.

## Cost ledger

[BR-08](PROVIDERS.md) implements ingestion and per-attempt observations. [BR-10](../plan/COORDINATED-WORK.md#br-10) adds a [ranker](../crates/policy/src/routing/mod.rs), [report](../crates/policy/src/usage/report.rs) and [durable accounting](../crates/store/src/accounting.rs). The fixture uses `fixture-routing-v1`. Only the explicitly approved local plan can reserve a synthetic profile. Previews have no reservation effect. A quota stop pauses the plan. Subsequent manual dispatches exclude the exhausted profile for the rest of this fixture plan.

- Store measured usage events once per run/source/event ID. A cumulative report replaces the previous total or contributes the verified positive delta. Never sum repeated snapshots. Persist partial usage on failure. An interrupted request can have unknown residual cost.
- Codex [non-interactive output](https://developers.openai.com/codex/noninteractive/) can provide input, cached input, output and reasoning breakdowns. Treat cached input as a subset when that schema defines it so. Never double count reasoning tokens included in output. A token count alone is not a bill.
- Claude Code's [cost documentation](https://code.claude.com/docs/en/agent-sdk/cost-tracking) identifies client estimates and cumulative totals across resumed sessions. Keep the session baseline. If the baseline is unavailable, mark the attempt allocation unknown. Never label `total_cost_usd` as a confirmed debit.
- Use integer micro-units and an explicit ISO currency. Split disjoint billable token buckets first. Sum quantity × applicable rate per million, round once at the documented precision. If a rate or bucket is missing, present partial coverage. Keep different currencies separate.
- A confirmed charge requires an imported or manually entered billing record with unique source reference and explicit run linkage. If only account totals exist, display unallocated spend. Never apportion a subscription fee as actual per-task cost. Retain estimates separately for comparison. Editing a charge creates an audited correction.

## Productivity view

For a selected interval show tasks assigned, accepted, failed, first-pass acceptance, repair attempts, human decisions, median elapsed time and queue delay. Each run belongs to one provider. Attribute accepted tasks to their final delivering profile and show supporting reviewer and retry work separately. Count an accepted task once across providers. Include all linked attempts in cost per accepted task. Show separately wasted spend on abandoned tasks, and count missing billing evidence beside both totals. A zero denominator displays unavailable. Never use lines changed as a proxy for productivity.

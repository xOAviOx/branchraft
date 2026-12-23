# BR-10 · Choosing a profile and reading a bill

All profiles, prices, outcomes and receipts in this walkthrough are synthetic. The CLI uses a local shipping repository and launches no AI process. Use [the pinned tools and warm caches](FOUNDATION.md).

## Replay a quota stop and a repair

~~~sh
cargo run --locked --offline -p branchraft-policy --example cost_replay
~~~

The [example](../crates/policy/examples/cost_replay.rs) reads three [attempts](../fixtures/cost/attempts.json) and three [receipts](../fixtures/cost/charges.json). It delivers one receipt twice and holds back another. Read amounts in millionths of a US dollar.

| Observation | Expected result |
| --- | --- |
| Balanced | B wins with 765000 millionths of a point. A scores 665000. |
| Quality | A wins with 825000. B scores 742500. |
| Pin U with a cap | U has no known price. The selected profile is null. |
| Before the late receipt | A stopped at quota. Its bill and an unrelated abandoned attempt total 580. B’s repair lacks a receipt. Actual total and cost per acceptance stay null. |
| After the late receipt | A cost 500 and B cost 100. One accepted task cost 600. The abandoned 80 brings all billed work to 680. Three distinct receipts remain. |

This replay supplies a verified outcome as test data. An actual planning run ends at a snapshot pending checks. A writer report or billing record cannot claim acceptance.

## Inspect the scheduler

Use a new private CLI home on macOS. Inspect the [fixture plan](../fixtures/plans/shipping.json) before approving it. Each command ends with an operation key. Reuse that key only to replay the same change.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/br-cost.XXXXXXXX)"
br=./target/debug/branchraft
"$br" pair
"$br" plan shipping draft
"$br" plan approve shipping-v1 1 approved
"$br" plan route cart balanced preview
"$br" plan route cart quality compare
"$br" plan configure cart balanced U 10000 pinned
"$br" plan route cart inspect
"$br" plan status status
~~~

The two previews leave the queue unchanged. The saved pin holds `cart`. Look for `route_held` on its row and `unknown_price` in the decision. Another ready task can still run. Release the hold by replacing the saved setting. The following block selects A, records the decision and freezes the fixture promptly within its heartbeat window.

~~~sh
"$br" plan configure cart quality pick
"$br" plan dispatch first
"$br" plan freeze cart keep
"$br" plan costs before
run=$("$br" plan costs read | node -p 'JSON.parse(require("fs").readFileSync(0,"utf8")).result.report.attempts[0].run')
"$br" plan receipt "$run" original
~~~

The receipt contains the policy, weights, provisional sample counts, versions, candidates and exclusions used at admission. A later preview reflects current conditions. The fixture writer has no token stream. The report correctly leaves the measured allocation and actual cost unknown.

## Reconcile a charge

Use opaque source and line IDs. Never enter private invoice text, account credentials or a terminal transcript. An owner supplies one JSON record on stdin, up to 16 KiB. A reference represents one confirmed line for that run. Supply only records that can be attributed as billed. The local application cannot verify an invoice with the provider.

~~~sh
line=$(printf '{"source":"demo","reference":"line1","run":"%s","currency":"USD","amountMicros":"42","corrects":null}' "$run")
printf '%s\n' "$line" | "$br" plan charge first_bill
printf '%s\n' "$line" | "$br" plan charge delivered_again
"$br" plan costs paid
printf '{"source":"demo","reference":"line2","run":"%s","currency":"USD","amountMicros":"37","corrects":"line1"}\n' "$run" | "$br" plan charge revise
"$br" plan costs corrected
"$br" shutdown
~~~

After duplicate delivery the total stays at 42. The correction replaces it with 37 while retaining both references. Only the latest record can be corrected. The source, run and currency must match. An account-only line uses `"run":null` and contributes solely to `unallocated`. A zero amount is explicit evidence. Missing evidence stays unknown.

## Control and interpretation

- `plan route TASK KEY` reads the saved policy or defaults. Add `economy`, `balanced` or `quality` before the key to preview new settings. An optional profile ID pins an eligible candidate. Use `-` in its place to set a cap without a pin. The optional cap is a per-attempt planning bound in USD micros. It does not enforce a provider spending limit.
- `plan configure TASK POLICY [PROFILE|- [CAP]] KEY` replaces the settings on a queued task. Use `plan route TASK json KEY` or `plan configure TASK json KEY` for a complete preference on stdin. The [protocol examples](../fixtures/protocol/routing.jsonl) show the `preference` object. The default predicts 1000 input tokens, requires 4096 tokens of context, structured output and tools. Cached tokens and cache writes are disjoint subsets of input.
- `plan costs FROM UNTIL KEY` selects tasks by first assignment in the half-open interval of Unix seconds. Omit both endpoints for all tasks. Linked repairs, reviews and later receipts travel with the task. Account-only corrections follow the original entry’s date.
- `spend` counts the group’s own attempts. `acceptedSpend` attributes all related work to the final delivering profile. Never add these columns. `partial` counts incomplete usage observations. `missing` counts attempts with no billed line. Different currencies remain separate. The fixture counts explicit routing choices on assignment as `humanDecisions`.
- The planning report covers this approved plan. The earlier standalone terminal fixture uses [run usage](PROVIDERS.md). [Verification and promotion](../plan/DELIVERY.md#br-11) and the combined editor workflow come later.

# Verified local delivery

The integrated shipping fixture is available from the compact sidebar through **New Plan**. Secondary details open in an editor tab. Review the plan, initialize its private integration target and run the two workers. The cart and quote each pass their own tests. **Verify together** finds eleven disagreements in forty-two cases. Choose the threshold before or after discounts, repair and retest, inspect the exact diff, approve the candidate and promote it locally. The memory and usage tabs keep their records, and **Open Handoff** creates a local document.

Run `npm run demo:fixture` for the automated journey in a disposable VS Code profile. Run `npm run check:local` for all local development checks and the full editor walkthrough. The [headless package rehearsal](RELEASE.md) has its own temporary installation. Run it separately from a graphical walkthrough.

## CLI workflow

Use the [pinned tools](FOUNDATION.md) with warm caches. The following operations affect a synthetic repository under a new private home.

~~~sh
cargo build --workspace --bins --locked --offline
export BRANCHRAFT_HOME="$(mktemp -d /private/tmp/br-delivery.XXXXXXXX)"
branchraft_cli=./target/debug/branchraft
"$branchraft_cli" pair
"$branchraft_cli" plan shipping draft
"$branchraft_cli" plan approve shipping-v1 1 plan_approved
"$branchraft_cli" plan delivery initialize initialize
"$branchraft_cli" plan delivery sample samples
"$branchraft_cli" plan delivery verify verified
"$branchraft_cli" plan delivery inspect inspect
~~~

The response has a `view.proof` with a candidate ID, evidence digest, original head, candidate commit and exact diff. All amounts in the witness are cents. Copy the displayed candidate and digest into the next command.

~~~sh
"$branchraft_cli" plan delivery choose after CANDIDATE DIGEST choose_policy
~~~

This records an approved `shipping.threshold` fact revision and returns a new proof. The cart fails eleven policy cases. Use the new candidate and digest to request the bounded repair.

~~~sh
"$branchraft_cli" plan delivery repair CANDIDATE DIGEST repair
~~~

Both implementations now match the selected rule. The new proof is eligible only if every required gate passed. Inspect the diff and all check results before approving this exact proof, then promote the approved candidate using its ID and digest.

~~~sh
"$branchraft_cli" plan delivery approve CANDIDATE DIGEST approve_candidate
"$branchraft_cli" plan delivery promote CANDIDATE DIGEST promote_candidate
"$branchraft_cli" plan costs costs
"$branchraft_cli" plan handoff cart export
"$branchraft_cli" shutdown
~~~

Use stable mutation keys for retries. Repeating a completed command with its original key returns its original response. A changed policy, source snapshot, registry or integration head requires fresh evidence. A policy decision and a merge approval are separate operations.

## Trusted checks

The [registry](../crates/checks/src/runner.rs) binds the system JavaScript interpreter, arguments, environment, deadlines, output limit, harness and four exact reviewed shipping modules by digest. It copies known constants into a disposable process, observes each surface independently and compares their outputs with the selected policy. Other source contents fail closed. The fixed grid, seeded extra samples, replay and bounded shrinking are all deterministic. A malformed output, changed checkout or unstable observation cannot pass a required check.

The normal runner denies networking. Under the trusted offline suite, macOS needs the nested sandbox to retain the parent’s exact scoped Unix-socket allowance. That path comes from the test harness environment. The external network remains denied. This implementation supports the reviewed shipping fixture. General repository test execution requires a separate isolation design.

## Candidate and recovery records

[Migration 012](../crates/store/migrations/012_delivery.sql) binds the frozen runs, memory versions, context digest, registry and results to one candidate manifest. The [Git implementation](../crates/git/src/integration/mod.rs) combines each delta from its assigned base. Checks run in clean detached checkouts. A modified check checkout is retained and supplies no valid proof.

The owner explicitly initializes one Branchraft integration ref. Initialization and promotion have durable intents. Promotion verifies the target is owned and not checked out, rechecks the manifest, and compares the current head with the expected head when updating the ref. The source branch remains at its original commit.

Recovery observes the ref. At the proposed commit it completes the recorded result once. At the prior head or an unexpected commit it holds the operation, pauses the queue and withdraws old approval. It never repeats the Git update on restart. Reversal is a fresh candidate based on the current integration head.

## Repair and automation

The fixture plan permits one repair round and four total task attempts. A repeated round or unchanged repaired candidate is held. Pause stops dispatch and blocks approval and promotion.

Automatic promotion is disabled by default. The paired CLI can explicitly set `plan delivery automation on KEY`. An eligible proof can then use `plan delivery automate CANDIDATE DIGEST KEY` through the same journal and ref checks. The policy admits only the two reviewed shipping paths, a fresh complete proof and known zero marginal cost for the bundled fixture. Unknown cost, dependencies, migrations, missing containment or a moved head fail the policy. This does not enable an AI subscription, external inference or unattended work on arbitrary repositories.

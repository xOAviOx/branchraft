# Counterexample · Behavioral verification

Do two independently implemented surfaces make the same promise for the same customer under the same conditions? The first release uses explicit mappings. Similar function names, an LLM's opinion and a green independent test suite do not prove equivalence.

## Mapping contract

Register a human-approved rule with a stable ID, applicable paths including transitive dependencies, preconditions, canonical input schema, observers, output schema, comparison function, optional independent oracle and versions. Definitions and adapters live outside the candidate's writable scope. Reference them by digest. Editing a rule requires explicit review. An LLM may later suggest mappings but cannot silently turn one into a gate.

For `shipping-parity`, both surfaces represent standard domestic shipping in one currency with no taxes, loyalty waivers or membership rules. All amounts are non-negative integers in cents. Valid inputs satisfy `coupon <= subtotal`. Normalize the cart's `unlocked` boolean and the quote's `shippingCents === 0` into the same eligibility question. Validate types, units and scope before comparing. Compare exact booleans. If checkout knows a delivery zone the cart cannot see, use the common supported scope or mark the case inconclusive.

## Reproduce the entire fixture

~~~text
subtotals = [9500, 9999, 10000, 10500, 11000, 11500, 12000]
coupons   = [0, 1, 500, 1000, 1500, 2000]
cart      = subtotal >= 10000
checkout  = 0 cents if subtotal - coupon >= 10000 else 800 cents
cart observer     = cart
checkout observer = checkout == 0
before oracle     = subtotal >= 10000
after oracle      = subtotal - coupon >= 10000
~~~

Use the Cartesian product, sorted by subtotal then coupon. All 42 are valid. The first mismatch is (10000, 1). A readable second example is (11000, 1500), displayed as a $110 cart reduced to $95. The discounted checkout charges $8.

| Implementations | Approved rule | Pair disagreements | Cart policy failures | Checkout policy failures |
| --- | --- | ---: | ---: | ---: |
| Before / after | No decision | 11 | Unknown | Unknown |
| Before / after | Before | 11 | 0 | 11 |
| Before / after | After | 11 | 11 | 0 |
| After / after | After | 0 | 0 | 0 |
| After / after | Before | 0 | 11 | 11 |

The last row is essential. Both agents agree on an incorrect implementation. The fixture needs a separate policy gate. Do not make the observer recalculate eligibility from the threshold. It must call the component and normalize its actual output.

## Verification sequence

1. Find affected rules from changed paths, dependency edges and declared scope. Include **unchanged** observers too. If dependency data is stale, run the whole relevant suite. Never infer a pass from “no mapping”.
2. Run trusted harnesses against the frozen combined candidate using a clean fixture store, fixed clock, seeded inputs and bounded process time. Use a separate sample state for each surface. A setup error, malformed result, timeout or nondeterminism is inconclusive. A declared required gate blocks on inconclusive.
3. Run explicit boundary cases first. Add [fast-check](https://fast-check.dev/docs/introduction/what-is-property-based-testing/) after deterministic coverage. Generate valid values near thresholds, ties, rounding and empty cases. Bound trials and shrinking. Replay the smallest discovered example twice with the same state. Label it smallest sampled or shrunk, never globally minimal without proof.
4. Compare pairs and independent oracles separately. A reproduced divergence creates a decision item. If no approved truth exists, ask the owner. If a policy already exists, send a failing example to its violating implementation. Never resolve by majority vote.
5. Capture input, outputs, scope, seed, shrink path, tool and rule versions, base/candidate OIDs and a replay command ID. Run identical inputs on the base and source snapshots where possible. Label pre-existing versus newly introduced failures. A missing baseline means uncertain attribution.
6. A human answer creates a new fact revision and fixed regression examples, including neighbors on each side of the boundary. Retest the frozen candidate under the new rule. Any code repair builds a new candidate. Approving a rule does not approve a merge.

## Beyond the fixture

Start with pure TS functions. Then add API adapters with seeded local responses and browser checks in disposable Playwright profiles. For candidate discovery, index imported types, shared request keys, touched functions and tests. Optionally ask an already approved agent to rank matches. Review against a labeled set of true and unrelated pairs before allowing suggestions into the workflow. Never execute generated mapping code without review.

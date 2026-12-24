import test from "node:test";
import assert from "node:assert/strict";
import { access, loadPlan, planRows, proofCommand } from "../../extension/src/host/planning.ts";
import { resolveAction, renderPlan } from "../../extension/src/host/plan-view.ts";
import { allowed, groups } from "../../extension/src/model.ts";
import { Refusal } from "../../extension/src/host/bridge.ts";

function fixture() {
  const task = { id: "cart", agent: "cart", kind: "ui", goal: "Show eligibility", writes: ["src/cart.ts"], checks: ["cart-unit"], needs: [] };
  return {
    queue: { plan: { id: "shipping-v1", revision: 1, tasks: [task], maxParallel: 2, combinedChecks: ["shipping-parity", "shipping-policy"],
      limits: { maxAttempts: 4, maxRepairs: 1, maxWallSeconds: 900, externalInference: false } }, approved: true, paused: false, attempts: 0,
      tasks: [{ task: "cart", agent: "cart", state: "queued", reason: null, base: null, frozen: null }], proposals: [], reports: [] },
    delivery: { target: "refs/heads/branchraft/integration/local", head: "a".repeat(40), policy: null, policyRevision: 0, proof: null, paused: false, automation: false },
    routes: new Map(), facts: [],
  };
}
function proof(state) {
  return { candidate: "candidate1", digest: "a".repeat(64), head: "a".repeat(40), oid: "b".repeat(40), state, diff: "", checks: [], cases: 42,
    disagreements: 11, cartFailures: null, quoteFailures: null, witness: "10000,1", reason: "behavior disagreement" };
}

test("task rows remain compact scoped intents and cannot rename planned workers", () => {
  const data = fixture();
  data.delivery.proof = proof("rejected");
  const rows = planRows(data, false);
  assert.equal(rows[0].status, "Decision needed");
  assert.equal(rows[0].task, "cart");
  assert.equal(groups(rows, "")[0].id, "plan");
  const view = { page: "p", generation: "g", phase: "connected", groups: groups(rows, ""), collapsed: [], filter: "" };
  const message = { page: "p", generation: "g", id: "~cart", revision: 1, action: "open" };
  assert(allowed(message, view));
  assert(!allowed({ ...message, action: "rename" }, view));
  assert(!allowed({ ...message, revision: 2 }, view));
  assert(!allowed(message, { ...view, collapsed: ["plan"] }));
  assert.equal(planRows(data, true)[0].status, "Disconnected");
});

test("candidate commands bind the displayed proof and reject stale approvals", () => {
  const { delivery } = fixture();
  delivery.proof = proof("eligible");
  assert.deepEqual(proofCommand(delivery, "approve"), { op: "approve", candidate: "candidate1", digest: "a".repeat(64) });
  for (const state of ["rejected", "inconclusive", "stale", "approved", "promoted"]) {
    delivery.proof = proof(state);
    assert.throws(() => proofCommand(delivery, "approve"), Refusal);
  }
  delivery.proof = proof("approved");
  assert.equal(proofCommand(delivery, "promote").op, "promote");
  delivery.paused = true;
  assert.throws(() => proofCommand(delivery, "promote"), Refusal);
});

test("webview action indexes are generation-bound and text is escaped", () => {
  const data = fixture();
  data.queue.attempts = 2;
  data.queue.plan.tasks[0].goal = '<img src=x onerror="alert(1)">';
  data.delivery.proof = proof("rejected");
  const { html, actions } = renderPlan(data, { page: "overview" }, "generation", "nonce");
  assert(!html.includes('<img src=x'));
  assert(html.includes("&lt;img"));
  assert(html.includes("default-src 'none'"));
  assert(html.includes("A $100 cart has a $0.01 coupon"));
  const i = actions.findIndex((op) => op.kind === "choice" && op.policy === "after");
  assert.deepEqual(resolveAction({ generation: "generation", index: i }, "generation", actions), { kind: "choice", policy: "after" });
  for (const message of [{ generation: "old", index: i }, { generation: "generation", index: i, policy: "before" },
    { generation: "generation", index: -1 }, { generation: "generation", index: 0.5 }, [], null])
    assert.equal(resolveAction(message, "generation", actions), undefined);
});

test("opening an absent plan is read-only until explicit fixture creation", async () => {
  const calls = [];
  const data = fixture();
  data.queue.approved = false;
  let exists = false;
  const ask = async (params, kind) => {
    calls.push(params.action);
    if (params.action === "status" && !exists) throw new Refusal("invalid_params");
    if (params.action === "shipping") { exists = true; return { coordination: "changed", receipt: "1" }; }
    if (kind === "queue") return { coordination: kind, view: data.queue };
    if (kind === "delivery") return { coordination: kind, view: data.delivery };
    throw new Error("Unexpected access");
  };
  assert.equal(await loadPlan(ask), undefined);
  assert.deepEqual(calls, ["status"]);
  assert((await loadPlan(ask, true)).queue.plan.id === "shipping-v1");
  assert.deepEqual(calls, ["status", "status", "shipping", "status", "delivery"]);
});

test("host trust is checked before a planning child process starts", async () => {
  const ask = access({ executable: "/must/not/execute", home: "/missing", secret: "a".repeat(64) }, () => { throw new Error("Workspace untrusted"); });
  await assert.rejects(ask({ action: "status" }, "queue"), /Workspace untrusted/);
});

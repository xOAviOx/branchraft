import assert from "node:assert/strict";
import { call, token } from "../../extension/src/host/bridge.ts";

// Runs in the existing disposable trusted extension profile. It exercises real
// owner controls and then compares their result with the daemon projection.
export async function shippingJourney({ page, command, until, shot, connection }) {
  async function frame() {
    return until(async () => {
      for (const f of page.frames())
        if (await f.locator('nav[aria-label="Shipping plan"]').count().catch(() => 0)) return f;
    }, 50000);
  }
  async function button(label) {
    // Assigning new webview HTML replaces its frame. Reacquire the current
    // frame while waiting for the next state instead of retaining a locator.
    return until(async () => {
      const f=await frame();
      const control=f.getByRole("button",{name:label,exact:true}).first();
      return await control.isVisible().catch(()=>false) && await control.isEnabled().catch(()=>false)
        ? control : undefined;
    },50000);
  }
  async function action(label, confirm, next) {
    await (await button(label)).click();
    if (confirm) {
      const dialog = page.getByRole("button", { name: confirm, exact: true });
      await dialog.waitFor({ timeout: 15000 });
      await dialog.click();
    }
    if (next) await button(next);
  }
  const rpc = async (params) => {
    const result = await call(connection(), { method: "plan.action", key: token(), params });
    assert("coordination" in result);
    return result;
  };
  const inspect = async () => (await rpc({ action: "delivery", command: { op: "inspect" } })).view;
  await command("Branchraft: New Plan");
  await button("Approve plan");
  await shot("plan-draft");
  await action("Approve plan", "Approve plan", "Initialize target");
  await action("Initialize target", "Initialize target", "Run both tasks");
  await action("Run both tasks", undefined, "Verify together");
  const queue = (await rpc({ action: "status" })).view;
  assert.equal(queue.attempts, 2);
  assert.equal(queue.tasks.filter((t) => t.frozen).length, 2);
  await action("Verify together", undefined, "After discounts");
  const disagreement = await inspect();
  assert.equal(disagreement.proof.disagreements, 11);
  assert.equal(disagreement.proof.cases, 42);
  assert(disagreement.proof.witness.includes("10000"));
  await shot("plan-decision");

  // A page-generated index from an earlier page cannot submit an approval.
  const before = disagreement.proof.digest;
  const f = await frame();
  await f.evaluate(() => vscode.postMessage({ generation: "stale", index: 0 }));
  assert.equal((await inspect()).proof.digest, before);
  await action("After discounts", "Use after discounts", "Repair and retest");
  const chosen = await inspect();
  assert.equal(chosen.policy, "after");
  assert.equal(chosen.proof.cartFailures, 11);
  assert.equal(chosen.proof.quoteFailures, 0);
  await shot("plan-repair-needed");
  await action("Repair and retest", undefined, "Approve candidate");
  const repaired = await inspect();
  assert.equal(repaired.proof.state, "eligible");
  assert.equal(repaired.proof.disagreements, 0);
  assert.equal(repaired.proof.cartFailures, 0);
  assert.equal(repaired.proof.quoteFailures, 0);
  assert.notEqual(repaired.proof.digest, chosen.proof.digest);
  await shot("plan-eligible");
  await action("Approve candidate", "Approve candidate", "Promote locally");
  assert.equal((await inspect()).proof.state, "approved");
  await action("Promote locally", "Promote locally", "Open handoff");
  const promoted = await inspect();
  assert.equal(promoted.proof.state, "promoted");
  assert.equal(promoted.head, promoted.proof.oid);
  await shot("plan-promoted");
  await (await button("Usage")).click();
  await until(async () => (await (await frame()).locator("body").innerText()).includes("Project totals"));
  const usage = (await rpc({ action: "costs", period: { from: 0, until: 0xffff_ffff } })).report;
  assert.equal(usage.totals.accepted, 2);
  assert.equal(usage.totals.costPerAccepted, null);
  await shot("plan-usage");
  await (await button("Memory")).click();
  await until(async () => (await (await frame()).locator("body").innerText()).includes("Revision 1"));
  await (await button("Plan")).click();
  await (await button("Open handoff")).click();
  await until(async()=> (await page.locator(".part.editor .tab.active").innerText()).includes("Untitled"));
  const handoff = await rpc({ action: "handoff", task: "cart" });
  assert(handoff.markdown.includes("cart"));
  assert(!handoff.markdown.includes("BEGIN PRIVATE"));
  console.log("Shipping journey passed: scoped workers, 42 probes, owner decision, retest, approval, local promotion, costs and handoff");
}

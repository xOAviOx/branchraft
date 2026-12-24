import type { Decision, Money, Productivity, Proof } from "../../../protocol/src/v1.generated.ts";
import type { Operation, Page, Snapshot } from "./planning.ts";
import { planStyles } from "./plan-styles.ts";

const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;").replaceAll("'", "&#39;").replace(/[\p{Cf}]/gu, "");
const code = (s: string) => `<code>${esc(s)}</code>`;
const human = (s: string) => esc(s.replaceAll("_", " "));
const short = (s: string) => code(s.slice(0, 10));
const amount = (m?: Money | null) => m ? moneyValue(m.currency, m.micros) : "Unknown";
function moneyValue(currency: string, micros: string) {
  const n = BigInt(micros);
  return esc(currency) + " " + n / 1_000_000n + "." + String(n % 1_000_000n).padStart(6, "0");
}
const dollars = (micros?: string | null) => micros ? moneyValue("USD", micros) : "Unknown";
const block = (name: string, description: string, control = "") =>
  `<div class="row"><div><strong>${name}</strong><p>${description}</p></div>${control}</div>`;
const badge = (s: string) => {
  const good = ["passed", "accepted", "eligible", "promoted", "approved"].includes(s);
  const bad = ["failed", "rejected", "stale", "inconclusive", "blocked"].includes(s);
  return `<span class="state ${good ? "pass" : bad ? "warn" : ""}">${good ? "✓ " : bad ? "! " : ""}${human(s)}</span>`;
};

function routing(route: Decision) {
  const w = route.weights;
  const scores = route.ranked.map((r) => block(
    esc(r.profile.provider + " · " + r.profile.model) + (r.profile.id === route.selected ? " ✓" : ""),
    `Q ${r.scores.quality / 1e6} · Cost ${r.scores.cost / 1e6} · Speed ${r.scores.speed / 1e6} · ${r.samples} samples${r.provisional ? " · Provisional" : ""}`,
    `<div class="end">${r.scores.total / 1e6}<p>${dollars(r.predictedUsdMicros)}</p></div>`,
  )).join("");
  const exclusions = route.excluded.map((r) => block(esc(r.profile), human(r.reason), "Excluded")).join("");
  return `<details><summary>${human(route.preference.policy)} · ${route.selected ? "Profile " + esc(route.selected) : "On hold"} · ${human(route.selection)}</summary>
    <p>Quality ${w.quality}% · Cost ${w.cost}% · Speed ${w.speed}% · Estimated amounts use synthetic rates.</p>${scores}${exclusions}</details>`;
}

function outcomes(p: Productivity) {
  return `${p.accepted} accepted · ${p.firstPass} first pass · ${p.failed} failed · ${p.repairs} repairs · ${p.reviews} reviews
    <br>${p.attempts} attempts · ${p.spend.missing} missing bills · ${p.spend.partial} partial readings · ${p.humanDecisions} route choices
    <br>Median time ${p.medianElapsedSeconds == null ? "unknown" : p.medianElapsedSeconds + "s"} · Queue ${p.medianQueueSeconds == null ? "unknown" : p.medianQueueSeconds + "s"}
    <br>Actual ${amount(p.spend.actual)} · Estimated ${dollars(p.spend.estimatedUsdMicros)} · Per acceptance ${amount(p.costPerAccepted)}`;
}

function evidence(p: Proof) {
  const cases = p.cases ? `<p>${p.disagreements} of ${p.cases} cases disagree · Policy failures · Cart ${p.cartFailures ?? "unknown"} · Quote ${p.quoteFailures ?? "unknown"}</p>` : "";
  return `<h2>Verification</h2>${cases}
    ${p.checks.map((c) => block(esc(c.name), esc(c.detail), badge(c.status))).join("")}
    <details><summary>Evidence · ${short(p.digest)}</summary>
    ${block("Base", code(p.head))}${block("Candidate", code(p.oid))}${block("Digest", code(p.digest))}
    ${block("Result", human(p.reason))}</details>`;
}

export function resolveAction(
  message: unknown, generation: string, actions: Operation[],
): Operation | undefined {
  if (!message || typeof message !== "object" || Array.isArray(message) ||
      Object.keys(message).sort().join() !== "generation,index" ||
      !("generation" in message) || message.generation !== generation || !("index" in message) ||
      typeof message.index !== "number" || !Number.isSafeInteger(message.index) ||
      message.index < 0 || message.index >= actions.length) return;
  return actions[message.index];
}

type Location = { page: Page; task?: string | undefined; provider?: string | undefined };
export function renderPlan(data: Snapshot, location: Location, generation: string, nonce: string) {
  const { queue, delivery, routes, facts, report } = data;
  const { plan } = queue;
  const p = delivery.proof;
  const paused = queue.paused || delivery.paused;
  const actions: Operation[] = [];
  const button = (text: string, op: Operation, cls = "") => {
    const i = actions.push(op) - 1;
    return `<button class="${cls}" data-index="${i}">${esc(text)}</button>`;
  };
  const primary = (label: string, kind: "approval" | "initialize" | "sample" | "verify" | "approve" | "promote" | "repair") =>
    button(label, { kind }, "primary");
  const choice = (policy: "before" | "after") =>
    button(policy === "after" ? "After discounts" : "Before discounts", { kind: "choice", policy });
  const callout = (title: string, text: string, controls: string) =>
    `<section class="next"><div><strong>${title}</strong><p>${text}</p></div><div class="controls">${controls}</div></section>`;

  function next() {
    if (!queue.approved)
      return callout("Review the two tasks", "Approval unlocks the local fixture. No workspace edits or AI calls.", primary("Approve plan", "approval"));
    if (p?.state === "promoted")
      return callout("Promoted locally", `${short(p.oid)} · Your source branch is unchanged.`, button("Open handoff", { kind: "handoff", task: "cart" }));
    if (paused)
      return callout("Dispatch paused", "Inspect the task reasons and remaining limits before resuming.", button("Resume plan", { kind: "pause" }));
    if (!delivery.head)
      return callout("Prepare a local target", "Create a dedicated integration branch in the disposable repository.", primary("Initialize target", "initialize"));
    if (!queue.attempts)
      return callout("Ready to run", "Cart and quote will write to separate worktrees and freeze their changes.", primary("Run both tasks", "sample"));
    if (!p || ["stale", "inconclusive"].includes(p.state))
      return callout(p ? "Fresh checks required" : "Tasks submitted", p ? human(p.reason) : "Test each task, then compare both results on the combined change.", primary("Verify together", "verify"));
    const diff = button("View diff", { kind: "diff" });
    if (p.state === "rejected" && !delivery.policy && p.disagreements > 0)
      return `<section class="decision"><small>Decision needed · ${p.disagreements} of ${p.cases} cases disagree</small>
        <h2>A $100 cart has a $0.01 coupon. Should shipping be free?</h2>
        <p>Cart offers free shipping. Checkout charges $8. Choose when to apply the $100 threshold.</p>
        <div class="controls">${choice("before")}${choice("after")}${button("Defer", { kind: "page", page: "overview" }, "link")}${diff}</div></section>`;
    if (p.state === "rejected" && delivery.policy)
      return callout("Correction needed", `Apply the threshold ${delivery.policy} discounts and rerun all required checks.`, diff + primary("Repair and retest", "repair"));
    if (p.state === "eligible")
      return callout("Ready for review", `Compare ${short(p.head)} and ${short(p.oid)} before approving this exact result.`, diff + primary("Approve candidate", "approve"));
    if (p.state === "approved")
      return callout("Candidate approved", `Move the local integration branch to ${short(p.oid)} only if the evidence is still current.`, diff + primary("Promote locally", "promote"));
    return callout("Needs review", human(p.reason), diff + primary("Verify again", "verify"));
  }
  function overview() {
    const tasks = plan.tasks.map((t) => {
      const r = queue.tasks.find((x) => x.task === t.id);
      const route = routes.get(t.id);
      const controls = [];
      if (r?.state === "queued") controls.push(button("Change route", { kind: "route", task: t.id }, "link"));
      if (r?.frozen) controls.push(button("Open handoff", { kind: "handoff", task: t.id }, "link"));
      return `<article${location.task === t.id ? ' class="selected"' : ""}>
        ${block(esc(t.goal), esc(t.agent) + " · " + esc(t.kind) + " · " + (t.needs.length ? "Requires " + esc(t.needs.join(", ")) : "Independent"), badge(r?.state ?? "draft"))}
        <p>${t.writes.map(code).join(" ")} · ${esc(t.checks.join(", "))} ${r?.frozen ? " · " + short(r.frozen) : ""}</p>
        ${r?.reason ? `<p class="issue">${human(r.reason)}</p>` : ""}${route ? routing(route) : ""}
        <div class="controls">${controls.join("")}</div></article>`;
    }).join("");
    const limits = plan.limits;
    return `<h2>Tasks</h2>${tasks}<h2>Limits &amp; checks</h2>
      <p>${queue.attempts} of ${limits.maxAttempts} attempts · ${plan.maxParallel} concurrent · ${limits.maxRepairs} repair · ${limits.maxWallSeconds / 60} minutes</p>
      <p>${esc(plan.combinedChecks.join(" · "))}</p>`;
  }
  function usage() {
    if (!report) return "<p>Approve the plan to inspect its routes and activity.</p>";
    const times = report.period;
    const filter = location.provider;
    const groups = report.byAgent.filter((g) => !filter || g.provider === filter);
    const runs = report.attempts.filter((a) => !filter || a.provider === filter);
    return `<div class="row"><div><h2>Project totals</h2><p>${times.from ? "First assigned since " + esc(new Date(times.from * 1000).toLocaleString()) : "All assignments"}</p></div>
      ${button("Filter usage", { kind: "filter" })}</div><p>${outcomes(report.totals)}</p>
      <p>Estimates never count as invoices. Missing evidence keeps actual spend unknown.</p>
      <h2>${filter ? esc(filter) : "All providers"}</h2>
      ${groups.map((g) => block(esc(g.agent + " · " + g.provider + " · " + g.model), outcomes(g.metrics))).join("") || "<p>No matching attempts.</p>"}
      ${runs.map((a) => `<details><summary>${esc(a.task)} · Attempt ${a.attempt} · ${human(a.outcome)}</summary>
      <p>${esc(a.provider)} · Input ${a.usage.input ?? "unknown"} · Output ${a.usage.output ?? "unknown"} · ${a.usage.incomplete ? "Partial" : "Complete"}</p>
      <p>Estimated ${dollars(a.usage.estimateUsdMicros)} · ${code(a.run)}</p></details>`).join("")}`;
  }
  function memory() {
    const controls = delivery.policy && p && !paused && !["promoted","stale"].includes(p.state)
      ? choice(delivery.policy === "before" ? "after" : "before") : "";
    return `<h2>Shipping policy</h2>${block(delivery.policy ? "Threshold " + delivery.policy + " discounts" : "No decision yet",
      delivery.policy ? "Owner decision · Revision " + delivery.policyRevision + " · Changing this rule requires fresh checks." : "Run the combined check before choosing a rule.", controls)}
      <h2>Project memory</h2>${facts.map((f) => block(esc(f.draft.name) + " · Revision " + f.revision, esc(f.draft.content) + "<br>" + esc([f.source, ...f.draft.paths].join(" · ")), badge(f.status))).join("") || "<p>No shared facts yet.</p>"}`;
  }
  const names = { overview: "Plan", checks: "Checks", usage: "Usage", memory: "Memory" };
  const nav = (Object.keys(names) as Page[]).map((page) =>
    button(names[page], { kind: "page", page }, location.page === page ? "current" : ""),
  ).join("");
  const body = location.page === "overview" ? next() + overview()
    : location.page === "usage" ? usage() : location.page === "memory" ? memory()
    : next() + (p ? evidence(p) + (p.witness ? block("Witness", esc(p.witness)) : "") : overview());
  const html = `<!doctype html><html lang="en"><head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'">
    <style nonce="${nonce}">${planStyles}</style></head>
    <body><main><header><div><small>Branchraft · Offline fixture</small><h1>Free shipping</h1></div>
    <div class="controls">${queue.approved && !paused && p?.state !== "promoted" ? button("Pause", { kind: "pause" }) : ""}${button("Refresh", { kind: "refresh" })}</div></header>
    <nav aria-label="Shipping plan">${nav}</nav>
    <div id="status" role="status"></div>${body}
    <footer>${esc(plan.id)} · Revision ${plan.revision} · ${delivery.automation ? "Limited local automation" : "Manual promotion"}<br>
      ${code(delivery.target)} ${delivery.head ? " · " + short(delivery.head) : ""}</footer>
    </main>
    <script nonce="${nonce}">
      const vscode = acquireVsCodeApi();
      for (const b of document.querySelectorAll("button")) {
        b.addEventListener("click", () => {
          document.querySelector("#status").textContent = "Working locally…";
          document.querySelectorAll("button").forEach(x => x.disabled = true);
          vscode.postMessage({ generation: "${generation}", index: Number(b.dataset.index) });
        });
      }
    </script></body></html>`;
  return { html, actions };
}

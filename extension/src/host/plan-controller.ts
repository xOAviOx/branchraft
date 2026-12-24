import * as vscode from "vscode";
import type { PlanAction } from "../../../protocol/src/v1.generated.ts";
import { Refusal, token, type Connection } from "./bridge.ts";
import { access, loadPlan, planRows, proofCommand, type Operation, type Page, type Snapshot } from "./planning.ts";
import { renderPlan, resolveAction } from "./plan-view.ts";

const { window: win } = vscode;

export class Planning implements vscode.Disposable {
  private data: Snapshot | undefined;
  private panel: vscode.WebviewPanel | undefined;
  private location: { page: Page; task?: string | undefined; provider?: string | undefined } = { page: "overview" };
  private period = { from: 0, until: 0xffff_ffff };
  private generation = "";
  private actions: Operation[] = [];
  private loading = false;
  private connection: () => Promise<Connection>;
  private trusted: () => void;
  private changed: () => void;
  private run: (action: () => Promise<unknown>) => void;
  constructor(connection: () => Promise<Connection>, trusted: () => void,
    changed: () => void, run: (action: () => Promise<unknown>) => void) {
    this.connection = connection; this.trusted = trusted; this.changed = changed; this.run = run;
  }
  get rows() { return this.data ? planRows(this.data, false) : []; }
  get exists() { return !!this.data; }
  private async ask() { return access(await this.connection(), this.trusted); }
  async refresh(create = false) {
    this.trusted();
    if (this.loading) return;
    this.loading = true;
    try {
      this.data = await loadPlan(await this.ask(), create, this.period);
      this.changed();
      this.draw();
    } finally { this.loading = false; }
  }
  async open(page: Page = "overview", task?: string, create = false) {
    this.trusted();
    await this.refresh(create);
    if (!this.data) {
      void win.showInformationMessage("Choose New Plan to preview the local shipping fixture.");
      return;
    }
    this.location = { ...this.location, page, task };
    if (!this.panel) {
      const panel = this.panel = win.createWebviewPanel("branchraft.plan", "Shipping plan", vscode.ViewColumn.Active,
        { enableScripts: true, enableCommandUris: false, localResourceRoots: [], retainContextWhenHidden: true });
      panel.onDidDispose(() => { if (this.panel === panel) { this.panel = undefined; this.actions = []; } });
      panel.webview.onDidReceiveMessage((message: unknown) => {
        if (this.panel !== panel || !panel.visible) return;
        const op = resolveAction(message, this.generation, this.actions);
        if (!op) return;
        this.actions = [];
        this.run(async () => { try { await this.perform(op); } finally { this.draw(); } });
      });
    }
    this.panel.reveal(vscode.ViewColumn.Active, false);
    this.draw();
  }
  private draw() {
    if (!this.data || !this.panel) return;
    this.generation = token();
    const view = renderPlan(this.data, this.location, this.generation, token());
    this.actions = view.actions;
    this.panel.webview.html = view.html;
  }
  private async confirm(message: string, detail: string, label: string) {
    this.trusted();
    const result = await win.showWarningMessage(message, { modal: true, detail }, label);
    this.trusted();
    return result === label;
  }
  private async text(content: string, language: string, title: string) {
    this.trusted();
    const doc = await vscode.workspace.openTextDocument({ content, language });
    await win.showTextDocument(doc, { preview: false });
    void title; // Untitled document titles are owned by the public editor API.
  }
  async handoff(task?: string) {
    if (!this.data) await this.refresh();
    const tasks = this.data?.queue.tasks.filter((t) => t.frozen) ?? [];
    const chosen = task ?? (tasks.length === 1 ? tasks[0]!.task :
      (await win.showQuickPick(tasks.map((t) => ({ label: t.task, description: "Frozen snapshot", value: t.task })),
        { title: "Open local handoff" }))?.value);
    if (!chosen) { void win.showInformationMessage("Freeze a task before opening its handoff."); return; }
    const result = await (await this.ask())({ action: "handoff", task: chosen }, "handoff");
    await this.text(result.markdown, "markdown", "Branchraft handoff");
  }
  async pause() {
    if (!this.data) await this.refresh();
    if (!this.data?.queue.approved) return;
    const paused = this.data.queue.paused || this.data.delivery.paused;
    if (paused && !(await this.confirm("Resume this plan?", "Review held tasks and remaining limits before dispatching again.", "Resume plan"))) return;
    await (await this.ask())({ action: paused ? "resume" : "pause" }, "changed");
    await this.refresh();
  }
  private async route(task: string) {
    await this.refresh();
    const original = this.data?.routes.get(task);
    if (!original || this.data?.queue.tasks.find((r) => r.task === task)?.state !== "queued")
      throw new Refusal("stale_revision");
    const ask = await this.ask();
    const selectedPolicy = await win.showQuickPick((["balanced", "quality", "economy"] as const).map((value) => ({ label: value, value })),
      { title: "Routing priority for " + task, placeHolder: "Inspect scores in the plan before starting" });
    if (!selectedPolicy) return;
    const policy = selectedPolicy.value;
    const preview = (await ask({ action: "route", task, preference: { ...original.preference, policy, pin: null } }, "route")).decision;
    const choices = [{ label: "Auto", description: "Highest eligible score", id: null as string | null },
      ...preview.ranked.map((r) => ({ label: r.profile.id, description: r.profile.provider + " · score " + r.scores.total / 1e6, id: r.profile.id }))];
    const profile = await win.showQuickPick(choices, { title: "Choose an eligible profile" });
    if (!profile) return;
    const cap = await win.showInputBox({ title: "Per-attempt planning cap", prompt: "USD micros · leave empty for no cap · 1000000 = USD 1", value: original.preference.capUsdMicros ?? "",
      validateInput: (v) => !v || /^(0|[1-9][0-9]{0,18})$/.test(v) ? undefined : "Enter a nonnegative whole amount in USD micros." });
    if (cap === undefined) return;
    await ask({ action: "configure", task, preference: { ...original.preference, policy, pin: profile.id, capUsdMicros: cap || null } }, "changed");
    await this.refresh();
  }
  private async filterUsage() {
    const providers = [...new Set(this.data?.report?.byAgent.map((g) => g.provider))];
    const pick = await win.showQuickPick([{ label: "All providers", id: undefined as string | undefined },
      ...providers.map((id) => ({ label: id, id }))], { title: "Usage provider" });
    if (!pick) return;
    const interval = await win.showQuickPick([{ label: "All assignments", seconds: 0 }, { label: "Last hour", seconds: 3600 }, { label: "Last day", seconds: 86400 }],
      { title: "First assignment time" });
    if (!interval) return;
    this.location.provider = pick.id;
    this.period = { from: interval.seconds ? Math.max(0, Math.floor(Date.now() / 1000) - interval.seconds) : 0, until: 0xffff_ffff };
    await this.refresh();
  }
  private async perform(op: Operation) {
    this.trusted();
    if (op.kind === "page") { this.location.page = op.page; return; }
    if (op.kind === "route") return this.route(op.task);
    if (op.kind === "handoff") return this.handoff(op.task);
    if (op.kind === "pause") return this.pause();
    if (op.kind === "refresh") return this.refresh();
    if (op.kind === "filter") return this.filterUsage();
    const data = this.data;
    if (!data) return;
    const ask = await this.ask();
    if (op.kind === "diff") {
      if (!data.delivery.proof) return;
      return this.text(data.delivery.proof.diff || "No changes.\n", "diff", "Candidate diff");
    }
    if (op.kind === "approval") {
      if (!(await this.confirm("Approve shipping plan revision " + data.queue.plan.revision + "?",
        data.queue.plan.tasks.map((t) => t.id + " · " + t.writes.join(", ") + " · " + t.checks.join(", ")).join("\n") +
        "\nLocal fixture · " + data.queue.plan.limits.maxAttempts + " attempts · " + data.queue.plan.maxParallel + " concurrent", "Approve plan"))) return;
      await ask({ action: "approve", plan: data.queue.plan.id, revision: data.queue.plan.revision }, "changed");
    } else {
      let command: Extract<PlanAction, { action: "delivery" }>["command"];
      if (op.kind === "initialize") {
        if (!(await this.confirm("Initialize the local integration target?", data.delivery.target + "\nThe fixture baseline will be recorded as its initial commit.", "Initialize target"))) return;
        command = { op: "initialize" };
      } else if (op.kind === "sample" || op.kind === "verify") command = { op: op.kind };
      else if (op.kind === "choice") {
        if (!(await this.confirm("Apply the threshold " + op.policy + " discounts?",
          "This creates a reviewed policy revision and requires fresh candidate checks. Local promotion still requires a separate approval.", "Use " + op.policy + " discounts"))) return;
        command = proofCommand(data.delivery, "choose", op.policy);
      } else if (op.kind === "repair" || op.kind === "approve" || op.kind === "promote") {
        command = proofCommand(data.delivery, op.kind);
        if (op.kind === "approve" || op.kind === "promote") {
          const p = data.delivery.proof!;
          const label = op.kind === "approve" ? "Approve candidate" : "Promote locally";
          if (!(await this.confirm(label + "?", data.delivery.target + "\nBase " + p.head + "\nCandidate " + p.oid + "\nEvidence " + p.digest, label))) return;
        }
      } else return;
      const result = await ask({ action: "delivery", command }, "delivery");
      this.data = { ...data, delivery: result.view };
    }
    await this.refresh();
  }
  dispose() { this.panel?.dispose(); this.actions = []; }
}

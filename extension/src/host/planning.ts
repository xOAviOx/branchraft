import type {
  Coordination,
  Decision,
  Fact,
  PlanAction,
  QueueView,
  Report,
} from "../../../protocol/src/v1.generated.ts";
import type { Row } from "../model.ts";
import { call, Refusal, token, type Connection } from "./bridge.ts";

export type Page = "overview" | "checks" | "usage" | "memory";
export type Delivery = Extract<Coordination, { coordination: "delivery" }>["view"];
export type Command = Extract<PlanAction, { action: "delivery" }>["command"];
export type Snapshot = {
  queue: QueueView;
  delivery: Delivery;
  routes: Map<string, Decision>;
  facts: readonly Fact[];
  report?: Report;
};

export type Operation =
  | { kind: "page"; page: Page }
  | { kind: "route" | "handoff"; task: string }
  | { kind: "choice"; policy: "before" | "after" }
  | { kind: "approval" | "initialize" | "sample" | "verify" | "diff" | "repair" | "approve" | "promote" | "pause" | "refresh" | "filter" };

export type Access = <T extends Coordination["coordination"]>(
  params: PlanAction, kind: T,
) => Promise<Extract<Coordination, { coordination: T }>>;

// The webview never sees a credential, mutation key, command string, path to
// open, or the underlying RPC. A human decision identifies one displayed proof.
export function access(connection: Connection, trusted: () => void): Access {
  return async (params, kind) => {
    trusted();
    const result = await call(connection, { method: "plan.action", params, key: token() });
    if (!("coordination" in result) || result.coordination !== kind)
      throw new Error("Unexpected planning response");
    return result as Extract<Coordination, { coordination: typeof kind }>;
  };
}

export async function loadPlan(
  ask: Access, create = false, period = { from: 0, until: 0xffff_ffff },
): Promise<Snapshot | undefined> {
  const status = () => ask({ action: "status" }, "queue");
  let view: QueueView;
  try {
    view = (await status()).view;
  } catch (err) {
    if (!(err instanceof Refusal) || err.message !== "invalid_params") throw err;
    if (!create) return;
    await ask({ action: "shipping" }, "changed");
    view = (await status()).view;
  }
  const delivery = (await ask({ action: "delivery", command: { op: "inspect" } }, "delivery")).view;
  const data: Snapshot = { queue: view, delivery, routes: new Map(), facts: [] };
  if (!view.approved) return data;
  const facts = (await ask({ action: "review_memory", offset: 0 }, "review")).revisions;
  const report = (await ask({ action: "costs", period }, "costs")).report;
  for (const row of view.tasks) {
    const latest = report.attempts.findLast((a) => a.task === row.task);
    const params: PlanAction = row.state !== "queued" && latest
      ? { action: "route_receipt", run: latest.run }
      : { action: "route", task: row.task };
    if (!latest && row.state !== "queued") continue;
    if (latest?.profile === "legacy") continue;
    const result = await ask(params, "route");
    data.routes.set(row.task, result.decision);
  }
  return { ...data, facts, report };
}

export function planRows({ queue, delivery }: Snapshot, offline: boolean): Row[] {
  const proof = delivery.proof;
  return queue.plan.tasks.map(({ id, agent, writes, goal }) => {
    const row = queue.tasks.find((t) => t.task === id);
    const [status, tone]: [string, Row["tone"]] =
      offline ? ["Disconnected", "held"]
      : !queue.approved ? ["Draft", "idle"]
      : proof?.state === "promoted" ? ["Accepted", "idle"]
      : queue.paused || delivery.paused ? ["Paused", "held"]
      : row?.reason ? [row.reason.replaceAll("_", " "), "held"]
      : proof?.state === "rejected" && !delivery.policy ? ["Decision needed", "held"]
      : proof?.state === "rejected" ? ["Check failed", "error"]
      : proof?.state === "inconclusive" || proof?.state === "stale" ? ["Retest needed", "held"]
      : proof?.state === "eligible" ? ["Review", "held"]
      : proof?.state === "approved" ? ["Approved", "idle"]
      : row?.state === "running" ? ["Running", "active"]
      : row?.frozen ? ["Frozen", "idle"]
      : [row?.state ?? "Waiting", "idle"];
    const name = agent.charAt(0).toUpperCase() + agent.slice(1);
    return {
      id: "~" + id, task: id, revision: queue.plan.revision, pinned: false, name, tone,
      mode: "Managed", status, preview: status + " · " + goal,
      detail: [name, status, goal, writes.join(", "), "Shipping plan"].join(" · "),
    };
  });
}

export function proofCommand(
  delivery: Delivery, op: "approve" | "promote" | "repair" | "choose", policy?: "before" | "after",
): Command {
  const proof = delivery.proof;
  if (!proof || delivery.paused || !proof.digest || !proof.candidate) throw new Refusal("candidate_stale");
  const binding = { candidate: proof.candidate, digest: proof.digest };
  if (op === "choose" && policy && !["stale", "promoted"].includes(proof.state))
    return { op, policy, ...binding };
  if ((op === "approve" && proof.state === "eligible") ||
      (op === "promote" && proof.state === "approved") ||
      (op === "repair" && proof.state === "rejected" && delivery.policy))
    return { op, ...binding };
  throw new Refusal("candidate_stale");
}

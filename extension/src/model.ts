import type { AgentView, LiveRun, ProjectState } from "../../protocol/src/v1.generated.ts";

export type Group = "pinned" | "project" | "plan";
export type Row = {
  id: string;
  name: string;
  revision: number;
  pinned: boolean;
  task?: string;
  mode: string;
  status: string;
  preview: string;
  tone: "error" | "active" | "held" | "idle";
  detail: string;
};
export type Panel = {
  page: string;
  generation: string;
  phase: "empty" | "connected" | "connecting" | "offline" | "restricted" | "unsupported";
  filter: string;
  comfortable: boolean;
  collapsed: Group[];
  selected: string;
  groups: { id: Group; title: string; rows: Row[] }[];
  notice: string;
};

export function supported(
  trusted: boolean,
  remote: string | undefined,
  folders: readonly string[],
  desktop: boolean,
  platform: string,
): Panel["phase"] {
  if (!trusted) return "restricted";
  return desktop &&
    !remote &&
    platform === "darwin" &&
    folders.length > 0 &&
    folders.every((s) => s === "file")
    ? "empty"
    : "unsupported";
}
export function validName(s: string) {
  return !!s.trim() && Buffer.byteLength(s) <= 96 && !/[<>\p{Cc}\p{Cf}]/u.test(s);
}
export function latest(s: ProjectState, id: string) {
  return s.runs.findLast((r) => r.agent === id);
}
export function live(r: LiveRun | undefined) {
  return !!r && !r.released && ["running", "waiting", "starting", "preparing"].includes(r.state);
}
export function row(a: AgentView, r: LiveRun | undefined, offline: boolean): Row {
  const mode = r?.mode === "interactive" ? "Interactive" : r ? "Managed" : "";
  const [status, tone]: [string, Row["tone"]] =
    r?.state === "failed"
      ? ["Failed", "error"]
      : offline
        ? ["Disconnected", "held"]
        : r?.state === "interrupted"
          ? [r.released ? "Interrupted" : "Recovery required", "held"]
          : r?.state === "waiting"
            ? ["Waiting", "held"]
            : r?.state === "stopping"
              ? ["Stopping", "held"]
              : r?.state === "running"
                ? ["Running", "active"]
                : live(r)
                  ? ["Starting", "active"]
                  : r?.state === "exited"
                    ? ["Exited", "idle"]
                    : r?.state === "cancelled"
                      ? ["Stopped", "idle"]
                      : ["Idle", "idle"];
  const preview = [status, mode].filter(Boolean).join(" · ");
  return {
    id: a.agent,
    name: a.name,
    revision: a.revision,
    pinned: a.pinned,
    mode,
    status,
    preview,
    tone,
    detail: [a.name, preview, "Fixture project", r?.state === "exited" ? "Unverified" : ""]
      .filter(Boolean)
      .join(" · "),
  };
}
export function groups(rows: Row[], filter: string): Panel["groups"] {
  const q = filter.trim().toLowerCase();
  const matches = rows.filter((r) => (r.name + " " + r.preview).toLowerCase().includes(q));
  return (["pinned", "plan", "project"] as const)
    .map((id) => ({
      id,
      title: id === "pinned" ? "Pinned" : id === "plan" ? "Shipping plan" : "Fixture project",
      rows: matches.filter((r) => id === (r.task ? "plan" : r.pinned ? "pinned" : "project")),
    }))
    .filter((g) => g.rows.length > 0);
}
export type Action = "open" | "menu" | "rename" | "toggle" | "new" | "plan" | "start" | "retry" | "clear";
export type Message = { page: string; generation: string; action: Action; id: string; revision: number };
export function allowed(value: unknown, p: Panel): value is Message {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const m = value as Message;
  if (
    Object.keys(value).sort().join() !== "action,generation,id,page,revision" ||
    m.page !== p.page ||
    m.generation !== p.generation ||
    typeof m.id !== "string" ||
    m.id.length > 64 ||
    !Number.isSafeInteger(m.revision) ||
    ["restricted", "unsupported", "connecting"].includes(p.phase)
  )
    return false;
  const generic = m.id === "" && m.revision === 0;
  if (p.phase === "offline") return generic && m.action === "retry";
  if (m.action === "clear") return generic && !!p.filter;
  if (m.action === "plan" || m.action === "new" || m.action === "start") return generic && p.phase === "empty";
  if (m.action === "toggle") return p.groups.some((g) => g.id === m.id && m.revision === 0);
  return (
    ["open", "menu", "rename"].includes(m.action) &&
    p.groups.some(
      (g) =>
        !p.collapsed.includes(g.id) &&
        g.rows.some((r) => r.id === m.id && r.revision === m.revision && !(r.task && m.action === "rename")),
    )
  );
}

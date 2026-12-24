import * as vscode from "vscode";
import { homedir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import type { AgentView, LiveRun, Mode, ProjectState } from "../../../protocol/src/v1.generated.ts";
import {
  call,
  pair,
  snapshot,
  token,
  verifyBuild,
  Channel,
  Refusal,
  type Connection,
} from "./bridge.ts";
import {
  groups,
  latest,
  live,
  row,
  supported,
  validName,
  type Group,
  type Panel,
  type Message,
} from "../model.ts";
import { Sessions } from "../terminal/sessions.ts";
import { PanelView } from "./view.ts";
import { Planning } from "./plan-controller.ts";

declare const __BRANCHRAFT_BINARIES__: Record<string, string>;
const { window: win, workspace, commands } = vscode;
const gate = () =>
  supported(
    workspace.isTrusted,
    vscode.env.remoteName,
    workspace.workspaceFolders?.map((f) => f.uri.scheme) ?? [],
    vscode.env.uiKind === vscode.UIKind.Desktop,
    process.platform,
  );
const slots = "branchraft.fixture.v1";


export async function activate(ctx: vscode.ExtensionContext) {
  const initial = gate();
  let phase: Panel["phase"] = initial;
  let state: ProjectState | undefined, conn: Connection | undefined, sessions: Sessions | undefined;
  let watch: Channel | undefined, connecting: Promise<void> | undefined;
  let stopped = false,
    busy = false,
    pending = false,
    reading = false;
  let selected = "",
    filter = "",
    observed = "",
    unavailable = false;
  let comfortable = ctx.globalState.get("comfortable", false) as boolean;
  const folded = new Set<Group>(ctx.workspaceState.get("folded", []));
  const panel = new PanelView(ctx, initial, draw, (m) => void run(() => intent(m)));
  ctx.subscriptions.push(win.registerWebviewViewProvider("branchraft.agents", panel));
  if (initial !== "empty") {
    ctx.subscriptions.push(
      workspace.onDidGrantWorkspaceTrust(() =>
        win.showInformationMessage("Reload to enable Branchraft.", "Reload").then((s) => {
          if (s) void commands.executeCommand("workbench.action.reloadWindow");
        }),
      ),
    );
    return;
  }
  function trusted() {
    if (stopped || gate() !== "empty") throw new Error("Unavailable");
  }
  const planning = new Planning(async () => {
    if (!conn || !watch) await connect();
    if (!conn || !watch) throw new Error("Unavailable");
    return conn;
  }, trusted, draw, (action) => void run(action));
  ctx.subscriptions.push(planning);
  function draw() {
    const fixtures = state?.agents.map((a) => row(a, latest(state!, a.agent), phase === "offline")) ?? [];
    const tasks = planning.rows.map((r) => phase === "offline" ? { ...r, status: "Disconnected", tone: "held" as const, preview: "Disconnected · " + r.preview } : r);
    const rows = [...tasks, ...fixtures];
    const notice = unavailable
      ? "Pairing unavailable. Restore VS Code’s credential storage and reload this profile. Existing workers may still be running."
      : phase === "offline"
        ? "Connection lost." + (observed ? " Last seen " + observed + "." : " Check the paired build.")
        : phase === "connecting"
          ? "Connecting to local fixtures…"
          : state?.needsRecovery
            ? "Writer recovery pending. Launches are paused."
            : "";
    panel.render(
      {
        phase: phase === "empty" && planning.exists ? "connected" : phase,
        selected,
        filter,
        notice,
        comfortable,
        collapsed: [...folded],
        groups: groups(rows, filter),
      },
      rows.filter((r) => r.tone === "held" || r.tone === "error").length,
    );
  }
  function apply(s: ProjectState) {
    if (stopped || (state && BigInt(s.cursor) < BigInt(state.cursor))) return;
    state = s;
    observed = new Date().toLocaleTimeString();
    phase = s.agents.length ? "connected" : "empty";
    sessions?.update(s);
    draw();
  }
  function disconnect() {
    watch?.dispose();
    watch = undefined;
    if (!stopped) {
      phase = "offline";
      draw();
    }
  }
  async function refresh() {
    trusted();
    if (!conn) return;
    const s = await snapshot(conn);
    if (watch) apply(s);
  }
  async function newer(source: Channel) {
    pending = true;
    if (reading) return;
    reading = true;
    try {
      while (pending && watch === source) {
        pending = false;
        await refresh();
      }
    } catch {
      if (watch === source) disconnect();
    } finally {
      reading = false;
    }
  }
  async function establish(create: boolean) {
    trusted();
    const bin = ctx.asAbsolutePath("dist/bin");
    let secret = await ctx.secrets.get(slots);
    if (!secret && ctx.globalState.get("paired", false)) {
      unavailable = true;
      throw new Error("Pairing unavailable");
    }
    if (!secret && !create) return;
    unavailable = false;
    phase = "connecting";
    draw();
    verifyBuild(bin, __BRANCHRAFT_BINARIES__);
    const fresh = !secret;
    secret ??= token() + token();
    const suffix = createHash("sha256").update(secret).digest("hex").slice(0, 20);
    const c = {
      executable: join(bin, "branchraft"),
      home: join(homedir(), ".branchraft-" + suffix),
      secret,
    };
    trusted();
    if (fresh) {
      await pair(c);
      await ctx.secrets.store(slots, secret);
      if ((await ctx.secrets.get(slots)) !== secret) throw new Error("Pairing unavailable");
      await ctx.globalState.update("paired", true);
    }
    trusted();
    conn = c;
    sessions ??= new Sessions(c, (id) => {
      if (selected !== id) {
        selected = id;
        draw();
      }
    });
    const s = await snapshot(c);
    trusted();
    watch?.dispose();
    const source = (watch = new Channel(c));
    let cursor = BigInt(s.cursor);
    await source.watch(
      s.cursor,
      (event) => {
        if (source !== watch) return;
        if (BigInt(event.seq) !== cursor + 1n) {
          disconnect();
          return;
        }
        cursor++;
        void newer(source);
      },
      () => {
        if (watch === source) disconnect();
      },
    );
    if (watch === source) {
      apply(s);
      await planning.refresh().catch(() => {});
    }
  }
  async function connect(create = true) {
    if (!connecting)
      connecting = establish(create)
        .catch((e) => {
          disconnect();
          throw e;
        })
        .finally(() => {
          connecting = undefined;
        });
    await connecting;
    if (!conn && create) await connect(true);
  }
  async function run(action: () => Promise<unknown>) {
    if (busy) {
      draw();
      return;
    }
    busy = true;
    try {
      trusted();
      await action();
    } catch (err) {
      if (err instanceof Refusal) {
        void win.showWarningMessage(
          "Branchraft refused this action (" + err.message + "). Refreshing the agent list.",
        );
        await refresh().catch(disconnect);
      } else {
        disconnect();
        void win.showWarningMessage(
          "Branchraft lost its local connection. Check the paired build and reconnect. No input will be replayed.",
        );
      }
    } finally {
      busy = false;
      draw();
    }
  }
  async function choose(title: string, mode?: "live" | "all") {
    const agents = state?.agents ?? [];
    const options = agents
      .filter((a) => mode !== "live" || live(latest(state!, a.agent)))
      .map((a) => {
        const r = row(a, latest(state!, a.agent), false);
        return { label: r.name, description: r.preview, id: r.id };
      });
    if (!options.length) {
      void win.showInformationMessage(
        mode === "live" ? "No active fixtures." : "Create a fixture agent first.",
      );
      return;
    }
    const choice = await win.showQuickPick(options, { title, matchOnDescription: true });
    return agents.find((a) => a.agent === choice?.id);
  }
  async function nameInput(value: string, title: string) {
    return (
      await win.showInputBox({
        title,
        prompt: "Agent name · up to 96 UTF-8 bytes",
        value,
        validateInput: (s) =>
          validName(s) ? undefined : "Enter a plain name without markup or control characters.",
      })
    )?.trim();
  }
  async function launch(existing?: AgentView, quick = false) {
    let mode: Mode = "interactive";
    let name = existing?.name ?? "";
    if (quick) name = "Fixture " + ((state?.agents.length ?? 0) + 1);
    else {
      for (;;) {
        const pick = await win.showQuickPick(
          [
            {
              label: "Interactive",
              description: "Type in a native terminal",
              value: "interactive" as const,
            },
            { label: "Managed", description: "Read-only fixture report", value: "managed" as const },
          ],
          { title: "New fixture run", placeHolder: "Choose how to work" },
        );
        if (!pick) return;
        mode = pick.value;
        if (!existing) {
          const input = await nameInput(
            name || "Agent " + ((state?.agents.length ?? 0) + 1),
            "Name this agent",
          );
          if (!input) return;
          name = input;
        }
        const confirm = await win.showQuickPick(
          [
            {
              label: "Start",
              description: name + " · " + pick.label,
              detail: "Local fixture only · private scratch directory · no workspace edits or AI calls",
            },
            { label: "Back" },
          ],
          {
            title: "Start " + pick.label.toLowerCase() + " fixture",
            placeHolder: "One run per agent · four total · two managed",
          },
        );
        if (!confirm) return;
        if (confirm.label === "Start") break;
      }
    }
    if (!conn || !watch) await connect();
    trusted();
    if (!state || !watch) throw new Error("No live connection");
    const c = conn!;
    const active = state!.runs.filter((r) => !r.released);
    if (
      state!.needsRecovery ||
      active.length >= 4 ||
      (mode === "managed" && active.filter((r) => r.mode === "managed").length >= 2)
    ) {
      void win.showWarningMessage("No free fixture slot. Check active runs and recovery in Doctor.");
      return;
    }
    const agent = existing?.agent ?? token();
    const task = token();
    if (!existing) await call(c, { method: "agent.create", key: token(), params: { agent, name } });
    const queued = await call(c, {
      method: "task.submit",
      key: token(),
      params: { plan: "fixture", task, revision: 1 },
    });
    if (!("revision" in queued && "task" in queued)) throw new Error();
    const accepted = await call(c, {
      method: "run.start",
      key: token(),
      params: { agent, task, revision: queued.revision, mode },
    });
    if (!("run" in accepted)) throw new Error();
    await refresh();
    filter = "";
    folded.delete(existing?.pinned ? "pinned" : "project");
    const r = state!.runs.find((r) => r.run === accepted.run);
    if (r)
      await open(
        { agent, name, pinned: existing?.pinned ?? false, revision: existing?.revision ?? 1 },
        r,
      );
  }
  async function open(a: AgentView, r?: LiveRun) {
    trusted();
    selected = a.agent;
    draw();
    if (r && (r.mode === "managed" || live(r))) await sessions?.open(a.name, r);
    else if (!r || r.released) {
      const choice = await win.showQuickPick(["Start new fixture…"], {
        title: a.name + " · No live session",
        placeHolder: "A new run has its own scratch directory.",
      });
      if (choice) await launch(a);
    } else void win.showInformationMessage("Waiting for the previous writer to close.");
  }
  async function act(action: string, a: AgentView) {
    const r = latest(state!, a.agent);
    if (action === "menu") {
      const items = [
        {
          label:
            r?.mode === "managed"
              ? "Open managed output"
              : live(r)
                ? "Open terminal"
                : "Start new fixture…",
          action: "open",
        },
        { label: a.pinned ? "Unpin" : "Pin", action: "pin" },
        { label: "Rename…", action: "rename" },
      ];
      if (r?.released && r.mode === "managed")
        items.push({ label: "Start new fixture…", action: "another" });
      if (live(r)) items.push({ label: "Stop run…", action: "stop" });
      const item = await win.showQuickPick(items, {
        title: a.name,
        placeHolder: row(a, r, false).detail,
      });
      if (!item) return;
      action = item.action;
    }
    trusted();
    if (action === "open") return open(a, r);
    if (action === "another") return launch(a);
    const agent = a.agent,
      revision = a.revision;
    if (action === "rename") {
      const name = await nameInput(a.name, "Rename agent");
      if (!name || a.name === name) return;
      trusted();
      await call(conn!, { method: "agent.rename", key: token(), params: { agent, name, revision } });
    }
    if (action === "pin")
      await call(conn!, {
        method: "agent.pin",
        key: token(),
        params: { agent, pinned: !a.pinned, revision },
      });
    if (action === "stop" && r && live(r)) {
      const yes = await win.showWarningMessage(
        "Stop " + a.name + "?",
        {
          modal: true,
          detail: "The fixture will stop. Its scratch files and run history will be retained.",
        },
        "Stop run",
      );
      if (!yes) return;
      trusted();
      await call(conn!, {
        method: "run.stop",
        key: token(),
        params: { run: r.run, generation: r.generation },
      });
    }
    await refresh();
  }
  async function intent(m: Message) {
    if (m.action === "retry") return connect(false);
    if (m.action === "plan") return planning.open("overview", undefined, true);
    const task = planning.rows.find((r) => r.id === m.id && r.revision === m.revision);
    if (task && (m.action === "open" || m.action === "menu")) {
      selected = task.id;
      if (m.action === "open") return planning.open("overview", task.task);
      const item = await win.showQuickPick(["Open task", "Checks", "Usage", "Memory", "Open handoff"], { title: task.name });
      if (item === "Open handoff") return planning.handoff(task.task);
      if (item) return planning.open(item === "Checks" ? "checks" : item === "Usage" ? "usage" : item === "Memory" ? "memory" : "overview", task.task);
      return;
    }
    if (m.action === "start" || m.action === "new") return launch(undefined, m.action === "start");
    if (m.action === "clear") {
      filter = "";
      return;
    }
    if (m.action === "toggle") {
      const group = m.id as Group;
      if (folded.has(group)) folded.delete(group);
      else folded.add(group);
      await ctx.workspaceState.update("folded", [...folded]);
      return;
    }
    const a = state?.agents.find((x) => x.agent === m.id && x.revision === m.revision);
    if (a) await act(m.action, a);
  }
  async function command(id: string) {
    if (id === "newPlan") return planning.open("overview", undefined, true);
    if (id === "showChecks") return planning.open("checks");
    if (id === "showUsage") return planning.open("usage");
    if (id === "showMemory") return planning.open("memory");
    if (id === "openHandoff") return planning.handoff();
    if (id === "pausePlan") return planning.pause();
    if (id === "newAgent") return launch();
    if (id === "retry") return connect(false);
    if (id === "density") {
      comfortable = !comfortable;
      await ctx.globalState.update("comfortable", comfortable);
      return;
    }
    if (id === "filterAgents") {
      const value = await win.showInputBox({
        title: "Filter agents",
        value: filter,
        prompt: "Name, status or mode · clear to show all",
        validateInput: (t) => (t.length <= 96 ? undefined : "Use at most 96 characters."),
      });
      if (value !== undefined) filter = value.trim();
      return;
    }
    if (!conn || !watch) await connect(false);
    if (!conn || !watch) {
      void win.showInformationMessage("Start a local fixture to pair Branchraft.");
      return;
    }
    if (id === "doctor") {
      const d = await call(conn, { method: "doctor", params: {} });
      if ("instance" in d)
        void win.showInformationMessage(
          "Branchraft " +
            d.version +
            " · " +
            d.arch +
            " · schema " +
            d.schema +
            " · " +
            d.active +
            " active · " +
            (d.needsRecovery
              ? "Recovery required"
              : d.fixtureAvailable
                ? "Local fixtures ready"
                : "Fixture unavailable") +
            " · Live providers disabled",
        );
      return;
    }
    const a = await choose(
      id === "resumeAgent" ? "Resume agent" : "Choose an agent",
      id === "stop" ? "live" : "all",
    );
    if (a) await act(id === "resumeAgent" || id === "focus" ? "open" : id, a);
  }
  for (const id of [
    "newAgent",
    "resumeAgent",
    "filterAgents",
    "pin",
    "rename",
    "stop",
    "focus",
    "retry",
    "density",
    "doctor",
    "newPlan", "showChecks", "showUsage", "showMemory", "openHandoff", "pausePlan",
  ])
    ctx.subscriptions.push(commands.registerCommand("branchraft." + id, () => run(() => command(id))));
  ctx.subscriptions.push({
    dispose() {
      stopped = true;
      watch?.dispose();
      sessions?.dispose();
    },
  });
  ctx.subscriptions.push(
    workspace.onDidChangeWorkspaceFolders(() => {
      if (gate() !== "empty") {
        disconnect();
        sessions?.dispose();
      }
    }),
  );
  await connect(false).catch(disconnect);
}

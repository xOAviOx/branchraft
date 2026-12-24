import * as vscode from "vscode";
import type { LiveRun, ProjectState, Terminal as Reply } from "../../../protocol/src/v1.generated.ts";
import { call, Channel, type Connection, type Intent } from "../host/bridge.ts";

type Size = vscode.TerminalDimensions;
const identity = (run: LiveRun) => run.run + "-" + run.generation;

class Viewer implements vscode.Pseudoterminal {
  private write = new vscode.EventEmitter<string>();
  private rename = new vscode.EventEmitter<string>();
  private end = new vscode.EventEmitter<void>();
  onDidWrite = this.write.event;
  onDidChangeName = this.rename.event;
  onDidClose = this.end.event;
  private rpc: Channel;
  private run: LiveRun;
  private chain = Promise.resolve();
  private timer: NodeJS.Timeout | undefined;
  private decoder = new TextDecoder();
  private viewer = "";
  private lease = "";
  private seq = 1;
  private wanted = false;
  private started = false;
  private ended = false;
  private size: Size | undefined;
  private pendingBytes = 0;
  private epoch = 0;

  constructor(conn: Connection, run: LiveRun) {
    this.rpc = new Channel(conn);
    this.run = run;
  }
  label(name: string) {
    this.rename.fire(name);
  }
  private enqueue(op: () => Promise<void>) {
    this.chain = this.chain
      .then(async () => {
        if (!this.ended) await op();
      })
      .catch(() => {
        if (!this.ended) {
          this.write.fire("\r\n[Disconnected. Reopen from Branchraft. Input was not replayed.]\r\n");
          this.close();
          this.end.fire();
        }
      });
  }
  private async ask(request: Intent) {
    const r = await this.rpc.request(request);
    if (!("kind" in r)) throw new Error("Unexpected terminal response");
    return r;
  }
  open(size?: Size) {
    this.started = true;
    this.size = size;
    this.enqueue(async () => {
      const initial = await this.ask({
        method: "term.attach",
        params: { run: this.run.run, generation: this.run.generation },
      });
      if (initial.kind !== "redraw") throw new Error();
      this.viewer = initial.viewer;
      this.display(initial);
      await this.syncFocus();
      this.schedule(0);
    });
  }
  private display(frame: Reply) {
    if (frame.kind === "redraw") {
      this.decoder = new TextDecoder();
      const text = frame.text.replace(/\r?\n/g, "\r\n");
      this.write.fire("\x1b[2J\x1b[H" + text + "\x1b[" + (frame.row + 1) + ";" + (frame.col + 1) + "H");
    } else if (frame.kind === "output") {
      this.write.fire(this.decoder.decode(Buffer.from(frame.bytes, "base64"), { stream: true }));
    }
  }
  private schedule(delay: number) {
    if (this.ended) return;
    this.timer = setTimeout(
      () =>
        this.enqueue(async () => {
          const f = await this.ask({ method: "term.poll", params: { viewer: this.viewer } });
          if (f.kind === "idle" && f.closed) {
            this.write.fire(this.decoder.decode());
            this.close();
            this.end.fire();
            return;
          }
          this.display(f);
          this.schedule(f.kind === "idle" ? (this.wanted ? 28 : 160) : 0);
        }),
      delay,
    );
  }
  focus(active: boolean) {
    if (this.wanted === active) return;
    this.wanted = active;
    this.epoch++;
    if (this.started) this.enqueue(() => this.syncFocus());
  }
  private async syncFocus() {
    if (!this.viewer) return;
    if (this.wanted && !this.lease) {
      const result = await this.ask({ method: "term.focus", params: { viewer: this.viewer } });
      if (result.kind !== "focus") throw new Error();
      this.lease = result.lease;
      this.seq = 1;
      await this.resize();
    } else if (!this.wanted && this.lease) {
      this.lease = "";
      await this.ask({ method: "term.blur", params: { viewer: this.viewer } });
    }
  }
  setDimensions(size: Size) {
    this.size = size;
    if (this.started) this.enqueue(() => this.resize());
  }
  private async resize() {
    if (!this.wanted || !this.lease || !this.size) return;
    const cols = Math.min(180, Math.max(2, this.size.columns));
    const rows = Math.min(60, Math.max(2, this.size.rows));
    await this.ask({
      method: "term.resize",
      params: { viewer: this.viewer, lease: this.lease, rows, cols },
    });
  }
  handleInput(text: string) {
    if (!this.wanted || this.ended || !text) return;
    const bytes = Buffer.from(text);
    if (bytes.length + this.pendingBytes > 65536) {
      this.write.fire("\x07");
      return;
    }
    this.pendingBytes += bytes.length;
    const epoch = this.epoch;
    this.enqueue(async () => {
      try {
        let offset = 0;
        while (offset < bytes.length && this.wanted && epoch === this.epoch && this.lease) {
          const part = bytes.subarray(offset, offset + 16384);
          const f = await this.ask({
            method: "term.input",
            params: {
              viewer: this.viewer,
              lease: this.lease,
              seq: String(this.seq++),
              bytes: part.toString("base64"),
            },
          });
          if (f.kind !== "written" || !f.accepted || f.accepted > part.length) throw new Error();
          offset += f.accepted;
        }
      } finally {
        this.pendingBytes -= bytes.length;
      }
    });
  }
  close() {
    this.ended = true;
    clearTimeout(this.timer);
    // Closing this connection drops the viewer and lease. Never request run.stop here.
    this.rpc.dispose();
  }
}

export class Sessions implements vscode.Disposable {
  private terminals = new Map<string, { terminal: vscode.Terminal; pty: Viewer; agent: string }>();
  private reports = new Map<string, { uri: vscode.Uri; text: string; run: LiveRun }>();
  private changed = new vscode.EventEmitter<vscode.Uri>();
  private subscriptions: vscode.Disposable[] = [];
  private conn: Connection;
  constructor(c: Connection, select: (id: string) => void) {
    this.conn = c;
    const focus = () => {
      const active = vscode.window.activeTerminal;
      for (const { terminal, pty, agent } of this.terminals.values()) {
        const selected = terminal === active && vscode.window.state.focused;
        pty.focus(selected);
        if (selected) select(agent);
      }
    };
    this.subscriptions.push(
      vscode.window.onDidChangeActiveTerminal(focus),
      vscode.window.onDidChangeWindowState(focus),
      vscode.window.onDidCloseTerminal((t) => {
        for (const [key, v] of this.terminals)
          if (t === v.terminal) {
            v.pty.close();
            this.terminals.delete(key);
          }
      }),
      vscode.workspace.registerTextDocumentContentProvider("branchraft-output", {
        onDidChange: this.changed.event,
        provideTextDocumentContent: (uri) =>
          this.reports.get(uri.query)?.text ?? "Reopen this managed job from Branchraft.",
      }),
    );
  }
  async open(name: string, run: LiveRun) {
    const key = identity(run);
    if (run.mode === "managed") {
      if (!this.reports.has(key)) {
        const title = name.replace(/[\\/:?#]/g, "-") + " · Managed";
        const uri = vscode.Uri.from({ scheme: "branchraft-output", path: "/" + title, query: key });
        this.reports.set(key, { uri, run, text: "" });
      }
      await this.refresh(run);
      const doc = await vscode.workspace.openTextDocument(this.reports.get(key)!.uri);
      await vscode.window.showTextDocument(doc, { preview: false });
      return;
    }
    const existing = this.terminals.get(key);
    if (existing) {
      existing.terminal.show(false);
      return;
    }
    const pty = new Viewer(this.conn, run);
    const terminal = vscode.window.createTerminal({
      name,
      pty,
      isTransient: true,
      location: { viewColumn: vscode.ViewColumn.Active, preserveFocus: false },
      iconPath: new vscode.ThemeIcon("terminal"),
      color: new vscode.ThemeColor("terminal.ansiCyan"),
    });
    this.terminals.set(key, { pty, agent: run.agent, terminal });
    terminal.show(false);
    pty.focus(vscode.window.activeTerminal === terminal && vscode.window.state.focused);
  }
  private async refresh(run: LiveRun) {
    const rec = this.reports.get(identity(run));
    if (!rec || rec.run.revision > run.revision) return;
    rec.run = run;
    const out = await call(this.conn, {
      method: "run.output",
      params: { run: run.run, generation: run.generation },
    });
    if (!("lines" in out) || rec.run.revision !== run.revision) return;
    rec.text = [
      "Branchraft  /  Managed fixture  ·  " + run.state,
      "",
      ...out.lines,
      "",
      run.released ? "Writer closed. No verification or approval." : "Read-only activity.",
    ].join("\n");
    this.changed.fire(rec.uri);
  }
  update(state: ProjectState) {
    for (const { agent, terminal, pty } of this.terminals.values()) {
      const name = state.agents.find((a) => a.agent === agent)?.name;
      if (name && name !== terminal.name) pty.label(name);
    }
    for (const run of state.runs) {
      const open = this.reports.get(identity(run));
      if (open && open.run.revision < run.revision)
        void this.refresh(run).catch(() => {
          open.text = "Connection lost. Reopen to refresh.";
          this.changed.fire(open.uri);
        });
    }
  }
  dispose() {
    for (const d of this.subscriptions) d.dispose();
    for (const { terminal, pty } of this.terminals.values()) {
      pty.close();
      terminal.dispose();
    }
    this.terminals.clear();
    this.changed.dispose();
  }
}

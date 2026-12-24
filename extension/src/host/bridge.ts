import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { randomBytes, createHash } from "node:crypto";
import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import {
  decodeFrame,
  encodeFrame,
  MAX_FRAME,
  type Frame,
  type Request,
  type ResultBody,
  type ProjectState,
  type Event,
} from "../../../protocol/src/codec.ts";

export function token() {
  return randomBytes(16).toString("hex");
}
export type Intent = Request extends infer T
  ? T extends { project: string }
    ? Omit<T, "v" | "id" | "project">
    : never
  : never;
export type Connection = { executable: string; home: string; secret: string };
export function verifyBuild(dir: string, manifest: Record<string, string>) {
  for (const [name, digest] of Object.entries(manifest)) {
    const file = join(dir, name);
    if (
      !lstatSync(file).isFile() ||
      createHash("sha256").update(readFileSync(file)).digest("hex") !== digest
    )
      throw new Error("Rebuild the local extension.");
  }
}
function start(c: Connection, method: "editor-pair" | "editor-rpc") {
  if (!/^[a-f0-9]{64}$/.test(c.secret)) throw new Error("Invalid pairing.");
  const proc = spawn(c.executable, [method], {
    cwd: "/",
    env: { BRANCHRAFT_HOME: c.home },
    stdio: "pipe",
  });
  proc.stdin.on("error", () => proc.kill());
  proc.stderr.resume();
  proc.stdin.write(c.secret);
  return proc;
}
export function pair(c: Connection) {
  return new Promise<void>((resolve, reject) => {
    const proc = start(c, "editor-pair");
    const timer = setTimeout(() => proc.kill(), 12000);
    proc.once("error", reject);
    proc.once("close", (code) => {
      clearTimeout(timer);
      if (code === 0) resolve();
      else reject(new Error("Pairing failed."));
    });
    proc.stdin.end();
  });
}

export class Refusal extends Error {}
type Pending = {
  id: string;
  resolve: (result: ResultBody) => void;
  reject: (e: Error) => void;
  timer: NodeJS.Timeout;
};
export class Channel {
  private child: ChildProcessWithoutNullStreams;
  private pending?: Pending | undefined;
  private partial = Buffer.alloc(0);
  private stream?: (e: Event) => void;
  private lost?: () => void;
  private closed = false;
  constructor(c: Connection) {
    this.child = start(c, "editor-rpc");
    this.child.stdout.on("data", (chunk: Buffer) => {
      try {
        let from = 0;
        for (;;) {
          const i = chunk.indexOf(10, from);
          const part = chunk.subarray(from, i < 0 ? chunk.length : i + 1);
          if (this.partial.length + part.length > MAX_FRAME) throw new Error();
          this.partial = Buffer.concat([this.partial, part]);
          if (i < 0) return;
          const frame = decodeFrame(this.partial);
          this.partial = Buffer.alloc(0);
          this.receive(frame);
          from = i + 1;
        }
      } catch {
        this.fail();
      }
    });
    this.child.once("error", () => this.fail());
    this.child.once("close", () => this.fail());
  }
  private receive(frame: Frame) {
    if ("event" in frame && this.stream && !this.pending && frame.project === "p1") {
      this.stream(frame);
      return;
    }
    const p = this.pending;
    if (!p || !("id" in frame) || frame.id !== p.id || "method" in frame) throw new Error();
    clearTimeout(p.timer);
    this.pending = undefined;
    if ("error" in frame) p.reject(new Refusal(frame.error.code));
    else p.resolve(frame.result);
  }
  request(intent: Intent): Promise<ResultBody> {
    if (this.closed || this.pending) return Promise.reject(new Error("Unavailable channel."));
    const id = token();
    const frame = encodeFrame({ ...intent, v: 1, project: "p1", id });
    return new Promise((resolve, reject) => {
      this.pending = { id, resolve, reject, timer: setTimeout(() => this.fail(), intent.method === "plan.action" ? 50000 : 15000) };
      this.child.stdin.write(frame);
    });
  }
  async watch(cursor: string, onEvent: (e: Event) => void, lost: () => void) {
    this.stream = onEvent;
    this.lost = lost;
    const result = await this.request({ method: "project.watch", params: { after: cursor } });
    if (!("watching" in result) || result.watching !== cursor) throw new Error("Cannot watch.");
  }
  private fail() {
    if (this.closed) return;
    const lost = this.lost;
    this.dispose();
    lost?.();
  }
  dispose() {
    if (this.closed) return;
    this.closed = true;
    if (this.pending) {
      clearTimeout(this.pending.timer);
      this.pending.reject(new Error("Local connection ended."));
      this.pending = undefined;
    }
    this.child.kill();
  }
}

// Commands never retry a mutation implicitly. Watch and each terminal have
// independent connections so a slow viewer cannot hold up another session.
export async function call(c: Connection, intent: Intent) {
  const rpc = new Channel(c);
  try {
    return await rpc.request(intent);
  } finally {
    rpc.dispose();
  }
}
export async function snapshot(c: Connection): Promise<ProjectState> {
  const s = await call(c, { method: "project.snapshot", params: {} });
  if (!("needsRecovery" in s && "runs" in s) || s.project !== "p1") throw new Error("Wrong project.");
  return s;
}

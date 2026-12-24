import test from "node:test";
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { mkdtempSync, chmodSync, rmSync, readFileSync, existsSync } from "node:fs";
import { setTimeout as wait } from "node:timers/promises";
import { allowed, validName, supported, groups, row, latest } from "../../extension/src/model.ts";
import { Channel, pair, call, token, snapshot, verifyBuild } from "../../extension/src/host/bridge.ts";
const a = { agent: "a", name: "Cart", revision: 3, pinned: true };
const b = { agent: "b", name: "Scout", revision: 1, pinned: false };
const view = {
  page: "abc",
  generation: "123",
  groups: groups([row(a), row(b)], ""),
  phase: "connected",
  collapsed: [],
  filter: "",
};
const msg = { page: "abc", generation: "123", action: "menu", id: "a", revision: 3 };

test("trusted local desktop folders are the only supported target", () => {
  assert.equal(supported(true, undefined, ["file"], true, "darwin"), "empty");
  for (const args of [
    [false, undefined, ["file"], true, "darwin"],
    [true, "ssh", ["file"], true, "darwin"],
    [true, undefined, ["file", "git"], true, "darwin"],
    [true, undefined, [], true, "darwin"],
    [true, undefined, ["file"], false, "darwin"],
    [true, undefined, ["file"], true, "linux"],
  ])
    assert.notEqual(supported(...args), "empty");
});
test("only visible current targets may request typed host actions", () => {
  assert(allowed(msg, view));
  for (const changes of [
    { page: "previous" },
    { generation: "old" },
    { id: "hidden" },
    { revision: 1 },
    { path: "../" },
    { command: "terminal.sendText" },
    { action: "run.stop" },
    { action: "input" },
    { action: "approve" },
    { id: "x".repeat(1200) },
    { revision: "3" },
  ])
    assert.equal(allowed({ ...msg, ...changes }, view), false);
  for (const changes of [
    { phase: "restricted" },
    { phase: "offline" },
    { collapsed: ["pinned"] },
    { groups: groups([row(b)], "") },
  ])
    assert.equal(allowed(msg, { ...view, ...changes }), false);
  for (const invalid of ["", {}, null, [], 1]) assert.equal(allowed(invalid, view), false);
});
test("filter, group order and status precedence use safe projections", () => {
  assert.equal(view.groups[0].rows[0].name, "Cart");
  assert.equal(view.groups[1].rows[0].name, "Scout");
  assert.deepEqual(
    groups([row(a), row(b)], "CART").map((g) => g.id),
    ["pinned"],
  );
  assert(validName("Crème 界"));
  for (const name of [" ", "<script>", "\x1b[2J", "name\u202e", "界".repeat(33)])
    assert(!validName(name));
  assert.equal(row(a, { state: "failed" }, true).status, "Failed");
  assert.equal(row(a, { state: "running" }, true).status, "Disconnected");
  assert.equal(row(a, { state: "interrupted", released: false }).tone, "held");
  assert.equal(
    latest(
      {
        runs: [
          { agent: "a", run: "z" },
          { agent: "a", run: "b" },
        ],
      },
      "a",
    ).run,
    "b",
  );
});
test("bundle scripts are local, nonce-gated and cannot dispatch shell commands", () => {
  const source = readFileSync("extension/src/host/view.ts", "utf8");
  assert.match(source, /default-src 'none'/);
  assert.match(source, /script-src 'nonce-/);
  assert.match(source, /enableCommandUris:\s*false/);
  assert.doesNotMatch(
    readFileSync("extension/dist/panel.js", "utf8"),
    /\.innerHTML|\.outerHTML|eval\(|\.sendText\(/,
  );
  assert.throws(() => verifyBuild("extension/dist/bin", { branchraft: "wrong" }));
});
async function until(fn) {
  for (let i = 0; i < 140; i++) {
    if (await fn()) return;
    await wait(50);
  }
  throw new Error("Timed out waiting for fixture state.");
}
test("editor pairing, watch, terminal detach, final bytes and managed replay", async () => {
  const base =
    process.env.BRANCHRAFT_TEST_ROOT ?? (process.platform === "darwin" ? "/private/tmp" : "/tmp");
  const home = mkdtempSync(join(base, "br-ed-"));
  chmodSync(home, 0o700);
  const c = { home, executable: resolve("extension/dist/bin/branchraft"), secret: token() + token() };
  const sockets = [];
  function channel() {
    const s = new Channel(c);
    sockets.push(s);
    return s;
  }
  try {
    await pair(c);
    const verifier = readFileSync(join(home, "host.pair"), "utf8");
    assert(verifier.startsWith("!") && !verifier.includes(c.secret));
    await assert.rejects(snapshot({ ...c, secret: token() + token() }));
    assert(!existsSync(join(home, "br.sock")));
    const cmd = channel();
    const mutation = (method, params, key = token()) => cmd.request({ method, params, key });
    const events = [];
    await channel().watch(
      "0",
      (e) => events.push(e),
      () => {},
    );
    await mutation("agent.create", { agent: "a", name: "Lead" });
    const launch = async (task, mode) => {
      const q = await mutation("task.submit", { plan: "fixture", task, revision: 1 });
      return mutation("run.start", { task, agent: "a", revision: q.revision, mode });
    };
    const run = await launch("t1", "interactive");
    const target = { run: run.run, generation: run.generation };
    const first = channel();
    await first.request({ method: "term.attach", params: target });
    first.dispose();
    assert.equal((await snapshot(c)).runs[0].state, "running");
    const second = channel();
    const { viewer } = await second.request({ method: "term.attach", params: target });
    const { lease } = await second.request({ method: "term.focus", params: { viewer } });
    const data = Buffer.from("last 界\nquit\n");
    await second.request({
      method: "term.input",
      params: { viewer, lease, seq: "1", bytes: data.toString("base64") },
    });
    let output = "";
    await until(async () => {
      const f = await second.request({ method: "term.poll", params: { viewer } });
      if (f.kind === "output") output += Buffer.from(f.bytes, "base64").toString();
      return f.kind === "idle" && f.closed;
    });
    assert.match(output, /echo last 界/);
    await until(() => events.some((e) => e.data.run?.state === "exited"));
    const job = await launch("t2", "managed");
    await until(() => events.some((e) => e.data.run?.run === job.run && e.data.run.state === "exited"));
    const s = await snapshot(c);
    assert.equal(latest(s, "a").run, job.run);
    const out = await call(c, {
      method: "run.output",
      params: { run: job.run, generation: job.generation },
    });
    assert(out.lines.includes("Fixture reported success"));
    assert.deepEqual(
      events.map((e) => e.seq),
      events.map((_, i) => String(i + 1)),
    );
    assert.equal(events.at(-1).seq, s.cursor);
    await cmd.request({ method: "daemon.shutdown", params: {} });
    await until(() => !existsSync(join(home, "br.sock")));
  } finally {
    sockets.forEach((s) => s.dispose());
    rmSync(home, { recursive: true, force: true });
  }
});

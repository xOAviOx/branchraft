// Local-only BR-01 gate. Copy the minimum build environment to each child.
// This limits accidental exposure. OS network isolation is tested separately.
import { execFileSync } from "node:child_process";
import { readFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir, homedir } from "node:os";
import { join } from "node:path";
import { strict as assert } from "node:assert";

const home = mkdtempSync(join(tmpdir(), "branchraft-br01-"));
const env = {
  HOME: home, TMPDIR: home, BRANCHRAFT_HOME: join(home, "state"),
  PATH: process.env.PATH,
  BRANCHRAFT_TEST_ROOT: process.env.BRANCHRAFT_TEST_ROOT,
  CARGO_HOME: process.env.CARGO_HOME ?? join(homedir(), ".cargo"),
  RUSTUP_HOME: process.env.RUSTUP_HOME ?? join(homedir(), ".rustup"),
  CARGO_NET_OFFLINE: "true", RUSTUP_AUTO_INSTALL: "0",
  npm_config_offline: "true", npm_config_audit: "false",
  npm_config_update_notifier: "false", npm_config_fund: "false",
};
function check(program, args, capture = false) {
  console.log("+ " + program + " " + args.join(" "));
  return execFileSync(program, args, { env, stdio: capture ? "pipe" : "inherit" });
}

try {
  assert.equal(process.versions.node, readFileSync(".nvmrc", "utf8").trim());
  const pinned = readFileSync("rust-toolchain.toml","utf8").match(/channel = "([^"]+)"/)[1];
  assert.equal(check("rustc", ["--version"], true).toString().split(" ")[1], pinned);
  check("cargo", ["fmt", "--all", "--", "--check"]);
  check("cargo", ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"]);
  check("cargo", ["test", "--workspace", "--locked", "--offline"]);
  check("npm", ["run", "check:docs"]);
  check("npm", ["run", "check:generated"]);
  check("npm", ["test"]);
  check("npm", ["run","test:editor"]);
  const bin = join("target", "debug", "fixture");
  check("cargo", ["build", "--locked", "--offline", "--bin", "fixture"]);
  const run = (args, input) => execFileSync(bin, args, {
    input, env: { PATH: join(home, "empty-path"), HOME: home, BRANCHRAFT_HOME: env.BRANCHRAFT_HOME },
    timeout: 5000,
  });
  const golden = file => readFileSync("fixtures/protocol/" + file + ".jsonl");
  const event = golden("usage");
  const expected = event.subarray(0, event.indexOf(10) + 1);
  assert.deepEqual(run([]), expected);
  assert.deepEqual(run([]), expected);
  assert.deepEqual(run(["--serve"], golden("requests")), golden("responses"));
  console.log("Workspace checks passed. Fixture and request replay match the checked-in records.");
} finally {
  rmSync(home, { recursive: true, force: true });
}

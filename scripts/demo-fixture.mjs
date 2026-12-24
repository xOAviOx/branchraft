import { spawnSync } from "node:child_process";
const child = spawnSync(process.execPath, ["tests/host/walkthrough.mjs"], {
  env: { ...process.env, BR_TEST_MEMORY: "1", BR_PLAN_JOURNEY_ONLY: "1" },
  stdio: "inherit",
});
if (child.error) throw child.error;
process.exitCode = child.status ?? 1;

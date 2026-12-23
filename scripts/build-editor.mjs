import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { build } from "esbuild";

const release = process.env.BR_RELEASE === "1";
execFileSync("cargo", ["build", ...(release ? ["--release"] : []), "--workspace", "--bins", "--offline", "--locked"], { stdio: "inherit" });
const dist = "extension/dist";
mkdirSync(dist + "/bin", { recursive: true });
const fingerprints = {};
for (const file of ["branchraft", "branchraftd", "branchraft-fixture-cli", "branchraft-mcp"]) {
  const target = dist + "/bin/" + file;
  copyFileSync("target/" + (release ? "release" : "debug") + "/" + file, target);
  fingerprints[file] = createHash("sha256").update(readFileSync(target)).digest("hex");
}
await build({
  entryPoints: ["extension/src/host/extension.ts"],
  outfile: dist + "/host.cjs",
  bundle: true,
  platform: "node",
  target: "node22",
  external: ["vscode"],
  define: { __BRANCHRAFT_BINARIES__: JSON.stringify(fingerprints) },
});
await build({
  entryPoints: ["extension/src/panel/panel.ts"],
  outfile: dist + "/panel.js",
  bundle: true,
  platform: "browser",
  target: "es2023",
});
copyFileSync("extension/src/panel/panel.css", dist + "/panel.css");

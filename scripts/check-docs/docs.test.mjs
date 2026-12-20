import { test } from "node:test";
import assert from "node:assert/strict";
import { checkDocs } from "./index.mjs";

const first = "| [BR-01](work.md#br-01) | one | — | Done | A | ok |";
const second = "| [BR-02](work.md#br-02) | two | BR-01 | Ready | B | — |";
function run(text, board = first + "\n" + second) {
  const files = new Map([
    ["plan/BOARD.md", board],
    ["plan/work.md", "## BR-01\n## BR-02\n[Home](../README.md#start-here)"],
    ["README.md", "# Start here\n" + text],
  ]);
  return checkDocs(files).errors.join("\n");
}

test("relative paths, local anchors, fenced examples and valid dependencies", () => {
  assert.equal(run('[Link](#start-here)\n~~~json\n{"x":"[ignore](bad)"}\n~~~'), "");
});
test("broken links, bad anchors and malformed fenced JSON fail", () => {
  assert.match(run("[No](missing.md)"), /broken reference/);
  assert.match(run("[No](plan/work.md#missing)"), /broken reference/);
  assert.match(run("~~~json\n{unquoted: 2}\n~~~"), /invalid json/);
  assert.match(run("~~~jsonl\n{}\n{\n~~~"), /invalid jsonl/);
  assert.match(run("~~~json\n{}"), /unclosed/);
});
test("board detects cycles, missing prerequisites, status errors and duplicate rows", () => {
  assert.match(run("", first.replace("—", "BR-02") + "\n" + second), /cycle/);
  assert.match(run("", second), /unknown prerequisite/);
  assert.match(run("", first.replace("Done", "Active") + "\n" + second), /unsatisfied/);
  assert.match(run("", first + "\n" + first), /duplicate task/);
});

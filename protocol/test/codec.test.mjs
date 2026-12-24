import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { decodeFrame, encodeFrame, MAX_FRAME } from "../src/codec.ts";

const vectors = file => readFileSync(new URL("../../fixtures/protocol/" + file, import.meta.url), "utf8")
  .trimEnd().split("\n").map(text => Buffer.from(text + "\n"));

test("all Rust golden records pass strict TS decoding and byte round trips", () => {
  for (const file of ["requests.jsonl", "responses.jsonl", "usage.jsonl", "daemon.jsonl", "plans.jsonl", "measured.jsonl", "memory.jsonl", "routing.jsonl", "delivery.jsonl"]) {
    for (const line of vectors(file)) {
      const frame = decodeFrame(line);
      assert.deepEqual(frame, JSON.parse(line));
      assert.deepEqual(Buffer.from(encodeFrame(frame)), line);
    }
  }
});

test("shared negative corpus rejects duplicate fields, bad IDs, extra fields and malformed envelopes", () => {
  for (const [index, line] of vectors("rejected.txt").entries()) {
    assert.throws(() => decodeFrame(line), /Invalid Branchraft/, "accepted row " + (index + 1));
  }
});

test("byte limit includes newline and input must be valid UTF-8", () => {
  const [line] = vectors("requests.jsonl");
  const exact = Buffer.concat([Buffer.alloc(MAX_FRAME - line.length, 32), line]);
  assert.equal(decodeFrame(exact).method, "hello");
  for (const bad of [Buffer.concat([Buffer.from(" "), exact]), line.subarray(0, -1),
    Buffer.concat([line, line]), Buffer.from([255, 10]), Buffer.concat([Buffer.from([239,187,191]),line])]) {
    assert.throws(() => decodeFrame(bad), /Invalid Branchraft/);
  }
});

test("a missing amount, estimate and confirmed zero remain distinguishable", () => {
  const [missing, estimate, zero] = vectors("usage.jsonl").map(decodeFrame);
  assert.equal(missing.seq, "9007199254740993");
  assert.equal(missing.data.cost, null);
  assert.equal(estimate.data.cost.basis, "estimate");
  assert.equal(zero.data.cost.basis, "confirmed");
  assert.equal(zero.data.cost.amountMicros, "0");
});

test("strings may contain escaped quotes, braces, digits and valid unicode pairs", () => {
  const line = vectors("responses.jsonl").find(x => x.includes("stale_revision"));
  const reply = decodeFrame(line);
  reply.error.message = '⚙️ 👋 {}, "field":1.25e3 \\\\ \n';
  assert.deepEqual(decodeFrame(encodeFrame(reply)), reply);
});

test("assignment events update the task and run projections exactly once", () => {
  const replies = vectors("responses.jsonl").map(decodeFrame);
  const events = replies.filter(reply => "event" in reply);
  const snapshot = replies.at(-1).result;
  const tasks = new Map(), runs = new Map();
  let seq = 0;
  for (const event of events) {
    assert.equal(event.seq, String(++seq));
    if (event.event === "task.changed") tasks.set(event.data.task, event.data);
    if (event.event === "run.changed") {
      tasks.set(event.data.task.task, event.data.task);
      runs.set(event.data.run.run, event.data.run);
    }
  }
  assert.equal(events.length, 2);
  assert.equal(String(seq), snapshot.cursor);
  assert.deepEqual(Array.from(tasks.values()), snapshot.tasks);
  assert.deepEqual(Array.from(runs.values()), snapshot.runs);
});

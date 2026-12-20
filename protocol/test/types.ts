import type { Frame, Request, TokenCount } from "../src/codec.ts";

const message: Frame = {
  method: "project.snapshot", v: 1, project: "p1", id: "test", params: {}
};
const count: TokenCount = "9007199254740993";
// @ts-expect-error protocol version must be literal 1
const incompatible: Frame = { ...message, v: 2 };
// @ts-expect-error launch needs an idempotency key
const incomplete: Request = { v: 1, method: "run.start", project: "p1", id: "t", params: { mode: "managed", agent: "a1", task: "t1", revision: 4 } };
// @ts-expect-error a JS number cannot represent an arbitrary wire count
const rounded: TokenCount = 9007199254740993;
void [message, count, incompatible, incomplete, rounded];

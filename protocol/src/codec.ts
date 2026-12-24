import { Ajv2020 } from "ajv/dist/2020.js";
import schema from "../v1.schema.json" with { type: "json" };
import type { Frame } from "./v1.generated.ts";

export type * from "./v1.generated.ts";
export const MAX_FRAME = 1_048_576;
const validator = new Ajv2020({
  strict: true, ownProperties: true, coerceTypes: false, formats: {
    // Schemars emits explicit maxima for u8 and u16, but only a minimum for u32.
    uint8: true, uint16: true, uint32: { type: "number", validate: (n: number) => n <= 0xffff_ffff },
  },
});
const validate = validator.compile<Frame>(schema);
const utf8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function reject(): never {
  // Error details supplied by JSON.parse can contain credential material.
  throw new Error("Invalid Branchraft v1 frame");
}

// JSON.parse validates the grammar, but loses duplicate keys and number spelling.
// Re-scan the original members, including alternate escapes for the same key.
function checkTokens(text: string): void {
  const objects: Set<string>[] = [];
  let depth = 0;
  for (let i = 0; i < text.length; ++i) {
    const c = text[i];
    if (c === '"') {
      const start = i;
      while (++i < text.length && text[i] !== '"') {
        if (text[i] === "\\") i++;
      }
      const token: string = JSON.parse(text.slice(start, i + 1));
      if (/[\uD800-\uDFFF]/u.test(token)) reject();
      let j = i + 1;
      while (text[j] === " " || text[j] === "\t") j++;
      if (text[j] === ":") {
        const fields = objects.at(-1);
        if (!fields || fields.has(token)) reject();
        fields.add(token);
      }
    } else if (c === "{" || c === "[") {
      if (++depth > 64) reject();
      if (c === "{") objects.push(new Set());
    } else if (c === "}" || c === "]") {
      if (c === "}") objects.pop();
      depth--;
    } else if (c === "-" || c === "." || ((c === "e" || c === "E") && /\d/.test(text[i - 1] ?? ""))) {
      // All numeric fields in v1 are unsigned integers. Money is decimal text.
      reject();
    }
  }
}

/** Accept precisely one bounded LF-terminated frame, not a raw JS object. */
export function decodeFrame(line: Uint8Array): Frame {
  if (line.length > MAX_FRAME || line.at(-1) !== 10) reject();
  let value: unknown;
  try {
    const text = utf8.decode(line.subarray(0, -1));
    if (/[\r\n]/.test(text)) reject();
    value = JSON.parse(text) as unknown;
    checkTokens(text);
  } catch {
    reject();
  }
  if (!validate(value)) reject();
  return value;
}

export function encodeFrame(frame: Frame): Uint8Array {
  const line = new TextEncoder().encode(JSON.stringify(frame) + "\n");
  decodeFrame(line);
  return line;
}

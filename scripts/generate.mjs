// Rust is the source of the contract. Emit only the closed subset we understand.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const schemaText = execFileSync("cargo",
  ["run", "-q", "--locked", "--offline", "-p", "branchraft-wire", "--bin", "schema"],
  { encoding: "utf8" });
const schema = JSON.parse(schemaText);

function render(node) {
  if (node.$ref) {
    const name = node.$ref.replace(/^#\/\$defs\//, "");
    if (!Object.hasOwn(schema.$defs, name)) throw new Error("Unknown reference " + name);
    return name;
  }
  if ("const" in node) return JSON.stringify(node.const);
  if (node.enum) return node.enum.map(x => JSON.stringify(x)).join(" | ");
  const alternatives = node.oneOf ?? node.anyOf;
  if (alternatives) return alternatives.map(render).join(" | ");
  if (Array.isArray(node.type)) return node.type.map(type => render({ type })).join(" | ");
  switch (node.type) {
    case "string": case "null": case "boolean": return node.type;
    case "integer": return "number";
    case "array": return "ReadonlyArray<" + render(node.items) + ">";
    case "object": {
      if (node.additionalProperties !== false) throw new Error("Open objects are not supported");
      const fields = Object.entries(node.properties ?? {}).map(([key, field]) =>
        "  readonly " + JSON.stringify(key) + (node.required?.includes(key) ? "" : "?") + ": " + render(field) + ";");
      return fields.length ? "{\n" + fields.join("\n") + "\n}" : "Record<string, never>";
    }
    default: throw new Error("Unsupported schema " + JSON.stringify(node));
  }
}

const outputs = {
  "protocol/v1.schema.json": schemaText,
  "protocol/src/v1.generated.ts": [
    "// Generated from branchraft-wire by npm run generate. Do not edit.",
    ...Object.entries(schema.$defs).map(([name, node]) => "export type " + name + " = " + render(node) + ";"),
    "export type Frame = " + render(schema) + ";\n",
  ].join("\n\n"),
};

for (const [path, text] of Object.entries(outputs)) {
  if (process.argv.includes("--check")) {
    if (readFileSync(path, "utf8") !== text) throw new Error(path + " is stale. Run npm run generate.");
  } else {
    writeFileSync(path, text);
  }
}

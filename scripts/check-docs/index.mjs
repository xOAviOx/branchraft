// Deliberately limited to the repository's ATX headings, fenced examples,
// inline relative links and board table. No dependency install or network needed.
import { readFileSync, readdirSync } from "node:fs";
import { posix as path, resolve } from "node:path";
import { fileURLToPath } from "node:url";

function walk(folder = ".") {
  const files = [];
  const skip = new Set(["node_modules", ".git", "target", "dist", ".branchraft", ".vscode-test"]);
  for (const item of readdirSync(folder, { withFileTypes: true })) {
    const name = path.join(folder, item.name);
    if (item.isDirectory() && !skip.has(item.name)) files.push(...walk(name));
    if (item.isFile()) files.push(name);
  }
  return files;
}

function inspect(text, report) {
  const anchors = new Set();
  const links = [];
  let fence;
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    if (fence) {
      if (line.trim() === fence.mark) {
        if (fence.format === "json" || fence.format === "jsonl") {
          const examples = fence.format === "json" ? [fence.body.join("\n")] : fence.body;
          for (const item of examples) {
            try { JSON.parse(item); } catch { report("invalid " + fence.format + " at line " + fence.line); }
          }
        }
        fence = undefined;
      } else fence.body.push(line);
      continue;
    }
    const marker = line.match(/^\s*(~{3,}|\x60{3,})\s*(\S*)/);
    if (marker) {
      fence = { mark: marker[1], format: marker[2].toLowerCase(), body: [], line: index + 1 };
      continue;
    }
    const heading = line.match(/^#{1,6}\s+(.+)/);
    if (heading) {
      const base = heading[1].trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/ /g, "-");
      let slug = base;
      for (let n = 1; anchors.has(slug); n++) slug = base + "-" + n;
      anchors.add(slug);
    }
    for (const match of line.replace(/\x60[^\x60]*\x60/g, "").matchAll(/\]\(([^)]*)\)/g)) {
      if (!/^(?:https?:|mailto:)/i.test(match[1])) links.push([index + 1, match[1]]);
    }
  }
  if (fence) report("unclosed code block at line " + fence.line);
  return { anchors, links };
}

function checkBoard(text, report) {
  const jobs = new Map();
  for (const line of text.split("\n")) {
    if (!/^\|\s*\[?BR-/.test(line)) continue;
    const [, label, , deps, state] = line.split("|").map(s => s.trim());
    const key = label.match(/^\[(BR-\d+)\]\([^)]*#(br-\d+)\)$/);
    if (!key || key[1].toLowerCase() !== key[2] || !deps || !state) {
      report("invalid task link or row " + label);
      continue;
    }
    const id = key[1];
    if (jobs.has(id)) report("duplicate task " + id);
    if (!["Waiting","Ready","Active","Review","Done","Blocked"].includes(state)) report("invalid state " + id);
    const needs = deps === "—" ? [] : deps.split(/\s*,\s*/);
    if (new Set(needs).size !== needs.length) report("repeated prerequisite " + id);
    jobs.set(id, { needs, state });
  }
  if (!jobs.size) report("empty board");
  const seen = new Set(), visiting = new Set();
  function visit(id) {
    if (visiting.has(id)) return report("dependency cycle at " + id);
    if (seen.has(id)) return;
    const job = jobs.get(id);
    if (!job) return report("unknown prerequisite " + id);
    visiting.add(id);
    for (const dep of job.needs) visit(dep);
    const ready = job.needs.every(dep => jobs.get(dep)?.state === "Done");
    if (!ready && !["Waiting","Blocked"].includes(job.state)) report("unsatisfied prerequisite " + id);
    if (ready && job.state === "Waiting") report("ready task still waiting " + id);
    visiting.delete(id);
    seen.add(id);
  }
  for (const id of jobs.keys()) visit(id);
  return jobs.size;
}

export function checkDocs(files) {
  const errors = [];
  const docs = new Map();
  let links = 0;
  for (const [name, text] of files) {
    if (name.endsWith(".md")) docs.set(name, inspect(text, m => errors.push(name + ": " + m)));
  }
  for (const [name, doc] of docs) {
    for (const [number, href] of doc.links) {
      links++;
      let target;
      try { target = decodeURIComponent(href); } catch { errors.push(name + ": invalid URL"); continue; }
      const [local, anchor] = target.split("#");
      const dest = local ? path.join(path.dirname(name), local) : name;
      if (!href || path.isAbsolute(local) || !files.has(dest) ||
          (anchor && !docs.get(dest)?.anchors.has(anchor))) {
        errors.push(name + ":" + number + " broken reference " + href);
      }
    }
  }
  const board = "plan/BOARD.md";
  const tasks = checkBoard(files.get(board) ?? "", m => errors.push(board + ": " + m));
  return { documents: docs.size, links, tasks, errors };
}

if (resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const files = new Map(walk().map(p => [p, p.endsWith(".md") ? readFileSync(p, "utf8") : ""]));
  const result = checkDocs(files);
  if (result.errors.length) {
    console.error(result.errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log(result.documents + " documents, " + result.links + " local links, " + result.tasks + " tasks checked.");
  }
}

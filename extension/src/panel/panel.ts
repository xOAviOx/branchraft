import type { Panel, Row, Action, Message } from "../model.ts";
declare function acquireVsCodeApi(): { postMessage(message: Message | { ready: string }): void };
const host = acquireVsCodeApi();
const root = document.querySelector("main")!;
const list = document.querySelector<HTMLElement>("#list")!;
const banner = document.querySelector<HTMLElement>("#banner")!;
const announce = document.querySelector<HTMLElement>("#announce")!;
const page = document.body.dataset.page!;
let state: Panel;
let cursor = "",
  prefix = "",
  pressed = 0,
  lastAttention = "";
let stops: HTMLButtonElement[] = [];
function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, label = "") {
  const node = document.createElement(tag);
  node.className = cls;
  node.textContent = label;
  return node;
}
function send(action: Action, id = "", revision = 0, generation = state.generation) {
  host.postMessage({ action, id, revision, page, generation });
}
function button(label: string, cls: string, handler: () => void) {
  const b = el("button", cls, label);
  b.onclick = handler;
  return b;
}
function stop(b: HTMLButtonElement, id: string) {
  b.dataset.key = id;
  stops.push(b);
  b.tabIndex = -1;
  b.onfocus = () => {
    cursor = id;
    for (const s of stops) s.tabIndex = s === b ? 0 : -1;
  };
}
const designs = [
  "M8 1 14 4.5V11L8 15 2 11V4.5Z M2 4.5 8 8l6-3.5M8 8v7",
  "M1 8h3l2-6 3.5 12L12 8h3",
  "M8 1v14M1 8h14M3 3l10 10M3 13 13 3M8 1l2 2M1 8l2 2",
  "M2 11 6 3l4 8h4M2 14h9M9 5l2-3 4 7",
  "M3 2h10v4H7v8H3zM11 10h2v3h-2z",
  "M8 2a4 4 0 1 0 0 8 4 4 0 1 0 0-8M5 8l-3 6 6-3 5 3-2-6",
];
function glyph(r: Row) {
  const index = Array.from(r.name).reduce((n, ch) => (n * 31 + ch.charCodeAt(0)) % designs.length, 0);
  const span = el("span", "glyph g" + index);
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  const path = document.createElementNS(svg.namespaceURI, "path");
  path.setAttribute("d", designs[index]!);
  svg.append(path);
  span.setAttribute("aria-hidden", "true");
  span.append(svg, el("i", r.tone, r.tone === "error" ? "×" : r.tone === "held" ? "!" : ""));
  return span;
}
function agent(r: Row) {
  const generation = state.generation;
  const selected = state.selected === r.id;
  const line = el("div", "line" + (selected ? " selected" : ""));
  const b = button("", "agent", () => send("open", r.id, r.revision, generation));
  b.title = r.detail;
  b.setAttribute("aria-label", r.detail);
  b.setAttribute("aria-current", String(selected));
  b.dataset.name = r.name;
  const copy = el("span", "copy");
  copy.append(el("span", "name", r.name), el("span", "preview", r.preview));
  b.append(glyph(r), copy);
  const actions = () => send("menu", r.id, r.revision, generation);
  const menu = button("•••", "more", actions);
  menu.setAttribute("aria-label", "Actions for " + r.name);
  menu.title = (r.task ? "Task" : "Agent") + " actions (Shift+F10)";
  menu.tabIndex = -1;
  line.oncontextmenu = (e) => {
    e.preventDefault();
    b.focus();
    actions();
  };
  stop(b, "a:" + r.id);
  line.append(b, menu);
  return line;
}
function render(p: Panel) {
  const focused = list.contains(document.activeElement);
  const oldIndex = stops.findIndex((b) => b.dataset.key === cursor);
  state = p;
  document.body.classList.toggle("comfortable", p.comfortable);
  root.setAttribute("aria-busy", String(p.phase === "connecting"));
  banner.replaceChildren();
  list.replaceChildren();
  stops = [];
  if (p.notice) banner.append(el("div", "notice", p.notice));
  if (p.phase === "restricted" || p.phase === "unsupported" || p.phase === "connecting") return;
  if (p.phase === "offline") banner.append(button("Retry", "primary", () => send("retry")));
  if (p.phase === "empty") {
    const empty = el("section", "welcome");
    empty.append(
      el("h2", "", "No agents yet"),
      el("p", "", "Try a local terminal or a read-only job. No AI account needed."),
      button("Start fixture", "primary", () => send("start")),
      button("New agent…", "secondary", () => send("new")),
      button("Preview shipping plan", "clear", () => send("plan")),
    );
    banner.append(empty);
    return;
  }
  if (p.filter) {
    const clear = button("Clear filter", "clear", () => send("clear"));
    clear.title = p.filter;
    banner.append(clear);
  }
  if (!p.groups.length) banner.append(el("p", "notice", "No matching agents."));
  for (const g of p.groups) {
    const collapsed = p.collapsed.includes(g.id);
    const section = el("section", "group");
    const head = button(g.title, "heading", () => send("toggle", g.id));
    head.setAttribute("aria-expanded", String(!collapsed));
    head.title = (collapsed ? "Expand " : "Collapse ") + g.title;
    stop(head, "g:" + g.id);
    section.append(head);
    if (!collapsed) for (const r of g.rows) section.append(agent(r));
    list.append(section);
  }
  const chosen =
    stops.find((b) => b.dataset.key === cursor) ??
    stops.find((b) => b.dataset.key === "a:" + p.selected) ??
    stops[Math.max(0, Math.min(oldIndex, stops.length - 1))];
  if (chosen) {
    chosen.tabIndex = 0;
    if (focused) chosen.focus({ preventScroll: true });
  }
  const alert = p.groups
    .flatMap((g) => g.rows)
    .filter((r) => r.tone === "error" || r.tone === "held")
    .map((r) => r.name + " " + r.status)
    .join(", ");
  if (alert !== lastAttention) {
    announce.textContent = alert;
    lastAttention = alert;
  }
}
list.onkeydown = (e) => {
  if (e.altKey || e.ctrlKey || e.metaKey) return;
  const current = document.activeElement as HTMLButtonElement;
  const n = stops.indexOf(current);
  if (n < 0) return;
  const key = current.dataset.key!;
  const row = state.groups.flatMap((g) => g.rows).find((r) => "a:" + r.id === key);
  let target: number | undefined;
  if (e.key === "Home") target = 0;
  else if (e.key === "End") target = stops.length - 1;
  else if (e.key === "ArrowUp") target = Math.max(0, n - 1);
  else if (e.key === "ArrowDown") target = Math.min(stops.length - 1, n + 1);
  else if (e.key === "Escape") {
    prefix = "";
    target = stops.findIndex((b) => b.dataset.key === "a:" + state.selected);
    if (target < 0) target = n;
  } else if (row && !row.task && e.key === "F2") send("rename", row.id, row.revision);
  else if (row && e.key === "F10" && e.shiftKey) send("menu", row.id, row.revision);
  else if (e.key === "ArrowLeft" && row)
    target = stops.findLastIndex((b, i) => i < n && b.classList.contains("heading"));
  else if (!row && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
    if (current.getAttribute("aria-expanded") !== String(e.key === "ArrowRight")) current.click();
  } else if (e.key.length === 1 && e.key !== " ") {
    const now = Date.now();
    prefix = (now - pressed < 750 ? prefix : "") + e.key.toLowerCase();
    pressed = now;
    target = stops.findIndex((b) => b.dataset.name?.toLowerCase().startsWith(prefix));
  } else return;
  e.preventDefault();
  if (target !== undefined) stops[target]?.focus();
};
window.addEventListener("message", (e) => {
  if (e.data?.page === page) render(e.data);
});
host.postMessage({ ready: page });

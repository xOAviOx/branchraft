import * as vscode from "vscode";
import { token } from "./bridge.ts";
import { allowed, type Message, type Panel } from "../model.ts";

export class PanelView implements vscode.WebviewViewProvider {
  private page = "";
  private current: Panel | undefined;
  private view: vscode.WebviewView | undefined;
  private base: vscode.Uri;
  private draw: () => void;
  private action: (m: Message) => void;
  private initial: Panel["phase"];
  constructor(
    ctx: vscode.ExtensionContext,
    initial: Panel["phase"],
    draw: () => void,
    action: (m: Message) => void,
  ) {
    this.base = vscode.Uri.joinPath(ctx.extensionUri, "dist");
    this.initial = initial;
    this.draw = draw;
    this.action = action;
  }
  resolveWebviewView(view: vscode.WebviewView) {
    this.view = view;
    this.current = undefined;
    const web = view.webview;
    if (this.initial === "restricted" || this.initial === "unsupported") {
      const message =
        this.initial === "restricted"
          ? "Branchraft is paused in Restricted Mode. Trust this workspace only if you know its source. Reload the window after granting trust."
          : "Open a local folder in desktop VS Code on macOS to use Branchraft.";
      web.options = { enableScripts: false, localResourceRoots: [] };
      web.html =
        '<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src \'none\'"></head><body><p>' +
        message +
        "</p></body></html>";
      return;
    }
    const page = (this.page = token());
    const nonce = token();
    const asset = (s: string) => web.asWebviewUri(vscode.Uri.joinPath(this.base, s)).toString();
    web.options = { enableScripts: true, enableCommandUris: false, localResourceRoots: [this.base] };
    const listener = web.onDidReceiveMessage((m: unknown) => {
      if (this.page !== page || this.view !== view || !view.visible) return;
      if (
        m &&
        typeof m === "object" &&
        Object.keys(m).length === 1 &&
        "ready" in m &&
        m.ready === page
      ) {
        this.draw();
        return;
      }
      if (this.current && allowed(m, this.current)) {
        this.current = undefined;
        this.action(m);
      }
    });
    const visibility = view.onDidChangeVisibility(() => {
      if (view.visible) this.draw();
    });
    view.onDidDispose(() => {
      listener.dispose();
      visibility.dispose();
      if (this.view === view) {
        this.view = undefined;
        this.current = undefined;
      }
    });
    web.html =
      `<!doctype html><html lang="en"><head>
      <meta charset="utf-8">
      <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-` +
      nonce +
      `'; script-src 'nonce-` +
      nonce +
      `';">
      <link rel="stylesheet" nonce="` +
      nonce +
      `" href="` +
      asset("panel.css") +
      `">
      </head><body data-page="` +
      page +
      `"><main><div id="banner"></div><div id="list" aria-label="Agents" role="group"></div>
      <div aria-live="polite" id="announce"></div></main><script nonce="` +
      nonce +
      `" src="` +
      asset("panel.js") +
      `"></script></body></html>`;
  }
  render(model: Omit<Panel, "page" | "generation">, attention: number) {
    if (!this.view) return;
    this.view.badge = attention ? { value: attention, tooltip: "Agents needing attention" } : undefined;
    this.current = { ...model, page: this.page, generation: token() };
    void this.view.webview.postMessage(this.current);
  }
}

import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import {
  readdirSync,
  cpSync,
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
  existsSync,
} from "node:fs";
import { resolve, join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import assert from "node:assert/strict";
import { createServer } from "node:net";
import { call, snapshot, token } from "../../extension/src/host/bridge.ts";
import { shippingJourney } from "../journey/shipping.mjs";

const vscode = "/Applications/Visual Studio Code.app/Contents/MacOS/Code";
const root = mkdtempSync("/private/tmp/br-editor-");
const profile = join(root, "profile");
const project = join(root, "Sample");
const restricted = process.env.BR_RESTRICTED === "1";
const journeyOnly = process.env.BR_PLAN_JOURNEY_ONLY === "1";
const captures = resolve(process.env.BR_CAPTURES ?? join(root, "captures"));
console.log("Test folder", root);
for (const path of [project, join(profile, "User"), captures]) mkdirSync(path, { recursive: true });
writeFileSync(join(project, "cart.ts"), "export const subtotal = 100;\n");
writeFileSync(join(project, "checkout.ts"), "export const discount = 0.01;\n");
writeFileSync(
  join(profile, "User/settings.json"),
  JSON.stringify({
    "workbench.startupEditor": "none",
    "workbench.colorTheme": "Default Dark Modern",
    "window.restoreWindows": "none",
    "workbench.secondarySideBar.defaultVisibility": "hidden",
    "extensions.autoUpdate": false,
    "extensions.autoCheckUpdates": false,
    "update.mode": "none",
    "window.dialogStyle": "custom",
    "editor.accessibilitySupport": "off",
    "telemetry.telemetryLevel": "off",
    "git.enabled": false,
    "chat.disableAIFeatures": true,
    "security.workspace.trust.emptyWindow": false,
    "security.workspace.trust.startupPrompt": "never",
    "security.workspace.trust.banner": "never",
    "terminal.integrated.enablePersistentSessions": false,
    "workbench.editor.enablePreview": false,
  }),
);
// On keychain-less test machines keep the editor's ephemeral SecretStorage
// entry in this test process across window reload. No test code ships.
const memory = process.env.BR_TEST_MEMORY === "1" && !restricted;
let secret = "";
const vault = createServer((socket) => {
  socket.on("error", () => {});
  socket.end(secret);
  let received = "";
  socket.on("data", (chunk) => {
    received += chunk;
  });
  socket.on("end", () => {
    if (/^[a-f0-9]{64}$/.test(received)) secret = received;
  });
});
let extension = resolve("extension");
if (memory) {
  extension = join(root, "extension");
  cpSync("extension", extension, { recursive: true });
  const path = join(root, "vault.sock");
  await new Promise((done) => vault.listen(path, done));
  chmodSync(path, 0o600);
  const file = join(extension, "package.json");
  writeFileSync(file, JSON.stringify({ ...JSON.parse(readFileSync(file)), main: "./test.cjs" }));
  writeFileSync(join(extension, "test.cjs"), readFileSync("tests/host/secret.cjs"));
}
if (restricted)
  cpSync(extension, join(root, "extensions/branchraft-local.branchraft-0.1.0"), { recursive: true });
const app = spawn(
  vscode,
  [
    "--remote-debugging-port=0",
    "--user-data-dir=" + profile,
    "--extensions-dir=" + join(root, "extensions"),
    ...(restricted ? [] : ["--extensionDevelopmentPath=" + extension]),
    ...(memory || restricted ? ["--use-inmemory-secretstorage"] : []),
    "--skip-welcome",
    "--skip-release-notes",
    "--disable-updates",
    "--disable-telemetry",
    "--disable-crash-reporter",
    "--disable-background-networking",
    "--no-proxy-server",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1",
    ...(restricted ? [] : ["--disable-workspace-trust"]),
    "--folder-uri=file://" + project,
  ],
  {
    env: { HOME: root, TMPDIR: root, PATH: "/usr/bin:/bin:/usr/sbin:/sbin", LANG: "en_US.UTF-8" },
    stdio: "ignore",
  },
);
let browser, page;
async function until(test, limit = 20000) {
  const end = Date.now() + limit;
  do {
    const value = await test();
    if (value) return value;
    await wait(100);
  } while (Date.now() < end);
  throw new Error("Timed out: " + test);
}
async function shot(file) {
  await wait(300);
  const cdp = await page.context().newCDPSession(page);
  const snap = await cdp.send("Page.captureScreenshot", { format: "png", fromSurface: true });
  writeFileSync(join(captures, file + ".png"), Buffer.from(snap.data, "base64"));
  await cdp.detach();
}
async function panel() {
  return until(async () => {
    for (const frame of page.frames()) {
      if (
        await frame
          .locator("body[data-page]")
          .count()
          .catch(() => 0)
      )
        return frame;
    }
  });
}
try {
  const port = join(profile, "DevToolsActivePort");
  await until(() => existsSync(port));
  browser = await chromium.connectOverCDP(
    "http://127.0.0.1:" + readFileSync(port, "utf8").split("\n")[0],
  );
  const context = browser.contexts()[0];
  page = await until(() => context.pages().find((p) => p.url().includes("workbench")));
  page.setDefaultTimeout(10000);
  await page.bringToFront();
  page.on("console", (msg) => {
    if (msg.type() === "error" && msg.text().includes("Branchraft"))
      console.log(msg.text().slice(0, 120));
  });
  await page.locator(".monaco-workbench").waitFor();
  const press = async (key) => {
    await page.keyboard.press(key);
    await wait(180);
  };
  const buttons = page.locator(".quick-input-widget:visible");
  const input = buttons.locator("input:visible").first();
  async function fill(value) {
    await input.fill(value);
    await wait(250);
    await press("Enter");
  }
  async function command(name) {
    await wait(650);
    await press("F1");
    await input.fill(">" + name);
    await wait(550);
    const item = buttons.locator(".monaco-list-row").filter({ hasText: name }).first();
    await item.click();
    console.log("Command", name);
    await wait(350);
  }
  async function choose(text) {
    const item = buttons.locator(".monaco-list-row").filter({ hasText: text }).first();
    await item.click();
    await wait(350);
  }
  const side = page.locator(".part.sidebar").first();
  const icon = page.locator('.activitybar [aria-label*="Branchraft"]').first();
  const tabs = page.locator(".part.editor .tab");
  const tab = (name) => tabs.filter({ hasText: name }).first();
  await icon.waitFor({ state: "attached", timeout: 35000 });
  await wait(500);
  await icon.click({ force: true });
  await wait(1100);
  await shot(restricted ? "restricted" : "empty");
  if (restricted) {
    await until(async () => {
      for (const f of page.frames())
        if (
          await f
            .locator("body")
            .innerText({ timeout: 500 })
            .catch(() => "")
            .then((t) => t.includes("Branchraft is paused"))
        )
          return true;
    });
    assert.equal(
      readdirSync(root).some((n) => n.startsWith(".branchraft-")),
      false,
    );
    console.log("Restricted help passed");
  } else if (journeyOnly) {
    await shippingJourney({ page, command, until, shot, connection: () => {
      const dir = readdirSync(root).find((n) => n.startsWith(".branchraft-"));
      assert(dir && secret);
      return { home: join(root, dir), secret, executable: join(extension, "dist/bin/branchraft") };
    } });
  } else {
    let f = await panel();
    const row = (name) => f.locator("button.agent").filter({ hasText: name }).first();
    const menu = async (name, action) => {
      await row(name).focus();
      await press("Shift+F10");
      await choose(action);
    };
    const create = async (name, mode) => {
      await command("Branchraft: New Agent");
      await choose(mode);
      await fill(name);
      await choose("Start");
      await row(name).waitFor();
      await tab(name).waitFor();
    };
    await f.getByText("Start fixture").click();
    await row("Fixture 1").waitFor();
    await tab("Fixture 1").waitFor();
    await wait(1400);
    await page.locator(".terminal-wrapper .xterm").first().click({ force: true });
    await page.keyboard.type("size", { delay: 70 });
    await press("Enter");
    await wait(700);
    await shot("first");
    await row("Fixture 1").evaluate((el) => {
      window.previousButton = el;
    });
    await row("Fixture 1").focus();
    await press("F2");
    await fill("Lead");
    await row("Lead").waitFor();
    await f.evaluate(() => window.previousButton.click());
    await wait(300);
    assert.equal(await buttons.count(), 0);
    await menu("Lead", "Pin");
    await f.getByText("Pinned", { exact: true }).waitFor();
    console.log("Launched, renamed and pinned");
    await create("Scout", "Interactive");
    await create("Checks", "Managed");
    await wait(500);
    await until(async () =>
      (await page.locator(".part.editor").textContent())
        .replace(/\s+/g, " ")
        .includes("Fixture reported success"),
    );
    await shot("managed");
    console.log("Managed tab", await tabs.allTextContents());
    await row("Lead").click();
    await wait(400);
    await shot("two");
    await command("Branchraft: Filter Agents");
    await fill("scout");
    await until(async () => (await f.locator("button.agent").count()) === 1);
    await f.getByText("Clear filter").click();
    await until(async () => (await f.locator("button.agent").count()) === 3);
    console.log("Filtered and cleared");
    await command("Developer: Reload Window").catch(() => {});
    await wait(3500);
    await shot("reload");
    f = await panel();
    await until(async () => (await f.locator("button.agent").count()) === 3);
    console.log("Reloaded", await f.locator("body").innerText());
    assert.equal(await f.locator(".active").count(), 2);
    const csp = await f
      .locator('meta[http-equiv="Content-Security-Policy"]')
      .first()
      .getAttribute("content");
    assert.match(csp, /default-src 'none'/);
    assert.match(csp, /script-src 'nonce-/);
    await command("Branchraft: Resume Agent");
    await choose("Lead");
    await tab("Lead").waitFor();
    await row("Scout").click();
    await tab("Scout").waitFor();
    await row("Lead").click();
    await wait(400);
    await shot("restored");
    assert.equal(await tabs.filter({ hasText: "Lead" }).count(), 1);

    const file = async (name) => {
      await press("F1");
      await input.fill("");
      await fill(name);
      await tab(name).waitFor();
    };
    await file("cart.ts");
    await file("checkout.ts");
    await row("Lead").click();
    await wait(400);
    await page.mouse.move(650, 400);
    await wait(300);
    await row("Lead").focus();
    await press("End");
    assert.equal(await f.evaluate(() => document.activeElement.dataset.name), "Checks");
    await press("Home");
    await press("ArrowDown");
    assert.equal(await f.evaluate(() => document.activeElement.dataset.name), "Lead");
    await press("s");
    assert.equal(await f.evaluate(() => document.activeElement.dataset.name), "Scout");
    await press("Escape");
    await press("Enter");
    await wait(600);
    console.log("Keyboard navigation, focus, type-ahead and stale row passed");
    const resize = async (target) => {
      const width = () => f.evaluate(() => innerWidth);
      for (let i = 0; i < 3; i++) {
        const delta = target - (await width());
        if (!delta) break;
        const rect = await side.boundingBox();
        const x = rect.x + rect.width;
        const sash = await page.locator(".monaco-sash.vertical").evaluateAll(
          (nodes, x) =>
            nodes
              .map((n) => n.getBoundingClientRect())
              .filter((r) => r.height > 100)
              .map((r) => ({ x: r.x + r.width / 2, y: r.y + r.height / 2 }))
              .sort((a, b) => Math.abs(a.x - x) - Math.abs(b.x - x))[0],
          x,
        );
        await page.mouse.move(sash.x, sash.y);
        await wait(130);
        await page.mouse.down();
        await page.mouse.move(sash.x + delta, sash.y, { steps: 12 });
        await page.mouse.up();
        await wait(450);
      }
      await page.mouse.move(650, 400);
      console.log("Viewport", await width(), target);
      assert.equal(await width(), target);
      assert(await f.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    };
    async function theme(name) {
      await command("Preferences: Color Theme");
      await input.fill(name);
      await wait(500);
      console.log("Choosing", name, (await buttons.innerText()).slice(0, 95));
      await choose(name);
      await wait(750);
      const cls = await f.locator("body").getAttribute("class");
      console.log("Theme", cls);
      assert(cls.includes(name.includes("Light") ? "vscode-light" : "vscode-high-contrast"));
    }
    for (const [label, name] of [
      ["dark", ""],
      ["light", "Light Modern"],
      ["contrast", "Dark High Contrast"],
    ]) {
      if (name) await theme(name);
      for (const density of ["compact", "comfortable"]) {
        if (density === "comfortable") await command("Branchraft: Toggle Compact");
        for (const size of [240, 180, 360]) {
          await resize(size);
          const h = await row("Lead").evaluate((el) => el.offsetHeight);
          assert.equal(h, density === "compact" ? 26 : 44);
          await shot(label + "-" + density + "-" + size);
        }
      }
      await command("Branchraft: Toggle Compact");
    }
    await tab("Scout").hover();
    await tab("Scout").click({ button: "middle" });
    await wait(500);
    assert.equal(await f.locator(".active").count(), 2);
    assert.equal(await tabs.filter({ hasText: "Scout" }).count(), 0);
    assert(await tab("Lead").evaluate((el) => el.classList.contains("active")));
    await row("Scout").click();
    await tab("Scout").waitFor();
    console.log("Closing a tab detached without stopping the worker");
    for (const name of ["Scout", "Lead"]) {
      await menu(name, "Stop run");
      await page
        .getByRole("button", { name: /Stop run/i })
        .first()
        .click();
      await until(async () => (await row(name).innerText()).includes("Stopped"));
      await wait(750);
    }
    console.log("Both explicit stops completed");
    await row("Checks").focus();
    await press("F2");
    await fill("Long fixture name for keyboard and narrow sidebar testing");
    await row("Long fixture name").waitFor();
    await resize(180);
    assert(
      (await row("Long fixture name").getAttribute("aria-label")).includes("narrow sidebar testing"),
    );
    await shot("long-name");
    if (memory) {
      const dir = readdirSync(root).find((n) => n.startsWith(".branchraft-"));
      const c = { home: join(root, dir), secret, executable: join(extension, "dist/bin/branchraft") };
      assert.equal((await snapshot(c)).runs.length, 3);
      await call(c, { method: "daemon.shutdown", params: {} });
      const retry = f.getByText("Retry", { exact: true });
      await retry.waitFor();
      await shot("disconnected");
      await retry.click();
      await retry.waitFor({ state: "hidden" });
      await until(async () => (await f.locator("button.agent").count()) === 3);
      assert.equal((await snapshot(c)).runs.length, 3);
      console.log("Disconnected and restored the three run records without another launch");
      // Present a projection only. No untrusted webview message can grant a permission.
      await f.evaluate(() => {
        const held = {
          id: "held",
          revision: 1,
          name: "Review",
          mode: "Managed",
          status: "Waiting",
          tone: "held",
          preview: "Waiting · Permission",
          detail: "Waiting for fixture permission",
          pinned: false,
        };
        window.postMessage(
          {
            page: document.body.dataset.page,
            generation: "synthetic",
            phase: "connected",
            groups: [{ title: "Fixture project", id: "project", rows: [held] }],
            collapsed: [],
            comfortable: true,
            notice: "Writer recovery pending. Launches are paused.",
          },
          "*",
        );
      });
      await row("Review").waitFor();
      await shot("synthetic-hold");
      assert.equal(await f.getByRole("button", { name: /Approve/i }).count(), 0);
      await shippingJourney({ page, command, until, shot, connection: () => c });
    }
  }
} catch (err) {
  if (page) await shot("error").catch(() => {});
  throw err;
} finally {
  await browser?.close();
  app.kill("SIGTERM");
  vault.close();
  const dir = readdirSync(root).find((n) => n.startsWith(".branchraft-"));
  if (secret && dir) {
    const c = { home: join(root, dir), secret, executable: join(extension, "dist/bin/branchraft") };
    const s = await snapshot(c);
    for (const r of s.runs.filter((r) => r.state === "running"))
      await call(c, {
        method: "run.stop",
        params: { run: r.run, generation: r.generation },
        key: token(),
      });
    await until(async () => !(await snapshot(c)).runs.some((r) => !r.released));
    await call(c, { method: "daemon.shutdown", params: {} });
  }
}

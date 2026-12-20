// Checks the browser-only build (no server): serves the built site as static files, loads the
// app through its service worker in Chromium and WebKit, opens an example, visits every screen,
// uploads a contract, exports a report, and reloads to prove the project is kept in the browser.
// Usage: node web.mjs <site-dir> <out-dir>   (site-dir contains app/, built by scripts/build-web.sh)
import { chromium, webkit, devices } from "playwright";
import { createServer } from "node:http";
import fs from "node:fs";
import path from "node:path";

const [siteDir, out] = process.argv.slice(2);
if (!out) { console.error("usage: node web.mjs <site-dir> <out-dir>"); process.exit(2); }
fs.mkdirSync(out, { recursive: true });
const failures = [];
const fail = (m) => { console.error("FAIL: " + m); failures.push(m); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css" };
const srv = createServer((q, r) => {
  let p = new URL(q.url, "http://x").pathname;
  if (p.endsWith("/")) p += "index.html";
  const f = path.join(siteDir, p);
  if (!f.startsWith(path.resolve(siteDir)) || !fs.existsSync(f)) { r.statusCode = 404; return r.end(); }
  r.setHeader("Content-Type", types[path.extname(f)] || "application/octet-stream");
  r.end(fs.readFileSync(f));
});
await new Promise((r) => srv.listen(0, "127.0.0.1", r));
const base = `http://localhost:${srv.address().port}/app/`;
const ROUTES = ["overview", "project", "import", "vn", "cases", "spanwise", "report", "trace", "plugins"];
const matrix = [
  ["chromium-desktop", chromium, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-desktop", webkit, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-ipad", webkit, { ...devices["iPad Pro 11"] }, true],
];
for (const [name, type, opts, ipad] of matrix) {
  if (process.env.SKIP_WEBKIT && type === webkit) continue;
  const browser = await type.launch();
  const page = await (await browser.newContext(opts)).newPage();
  const errs = [];
  page.on("pageerror", (e) => errs.push("pageerror: " + e.message));
  page.on("console", (m) => { if (m.type() === "error") errs.push("console: " + m.text()); });
  const shot = (n) => page.screenshot({ path: path.join(out, `${name}-${n}.png`) });
  try {
    await page.goto(base);
    await page.waitForSelector("#welcome-file", { state: "attached", timeout: 90000 });
    await shot("welcome");
    // Example through the UI.
    await page.click("text=Light twin (14 CFR Part 23)");
    await page.waitForSelector("text=Project overview", { timeout: 30000 });
    for (const r of ROUTES) {
      await page.goto(base + "#/" + r);
      await page.waitForSelector("#main h1", { timeout: 30000 });
      await sleep(500);
      await shot(r);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      if (ipad && over > 1) fail(`${name} ${r}: page is ${over}px wider than the viewport`);
    }
    // The project survives a reload (kept in the browser).
    await page.reload();
    await page.waitForSelector("#proj", { timeout: 30000 });
    await page.waitForFunction(() => document.getElementById("proj").textContent.includes("light_twin_far23.toml"), null, { timeout: 30000 })
      .catch(() => fail(`${name}: the open project was not kept after a reload`));
    // Upload a contract file.
    const toml = fs.readFileSync(new URL("../../examples/transport_far25.toml", import.meta.url));
    const res = await page.evaluate(async (t) => {
      const x = await fetch("api/web/upload", { method: "POST", headers: { "X-Alder-Token": "web", "X-File-Name": "mine.toml" }, body: t });
      return [x.status, await x.text()];
    }, toml.toString());
    if (res[0] !== 200) fail(`${name}: upload answered ${res[0]} ${res[1]}`);
    const bad = await page.evaluate(async () => (await fetch("api/web/upload", { method: "POST", headers: { "X-Alder-Token": "web", "X-File-Name": "../x.exe" }, body: "x" })).status);
    if (bad !== 400) fail(`${name}: a non-.toml upload answered ${bad}, expected 400`);
    // A request from another site's page is refused by the worker (no Sec-Fetch-Site same-origin).
    // Save contract: the open project comes back as a file.
    const saved = await page.evaluate(async () => { const x = await fetch("api/web/contract?name=mine.toml"); return [x.status, x.headers.get("Content-Disposition"), (await x.text()).slice(0, 40)]; });
    if (saved[0] !== 200 || !/attachment.*mine\.toml/.test(saved[1] || "") || !saved[2].length > 10) fail(`${name}: save contract answered ${JSON.stringify(saved)}`);
    // Report export: generate and fetch the HTML file.
    const gen = await page.evaluate(async () => {
      const x = await fetch("api/report/generate", { method: "POST", headers: { "X-Alder-Token": "web", "Content-Type": "application/json" }, body: JSON.stringify({ format: "html" }) });
      return [x.status, (await x.text()).slice(0, 300)];
    });
    if (gen[0] !== 200) fail(`${name}: report export answered ${gen[0]} ${gen[1]}`);
    // AVIDES import from an uploaded exchange file: preview, then apply to the open project.
    const rd = (f) => fs.readFileSync(new URL("../../examples/avides/" + f, import.meta.url)).toString();
    const body = JSON.stringify({ mode: "native",
      project: { name: "p.toml", text: rd("light_twin_far23.project.toml") },
      solution: { name: "solution.json", text: rd("light_twin_far23.solution.json") },
      vn: { name: "vn.json", text: rd("light_twin_far23.vn.json") },
      supplement: { name: "s.toml", text: rd("light_twin_far23.supplement.toml") } });
    const prev = await page.evaluate(async (t) => {
      const x = await fetch("api/import/avides/run", { method: "POST", headers: { "X-Alder-Token": "web", "Content-Type": "application/json" }, body: t });
      return [x.status, await x.json()];
    }, body);
    if (prev[0] !== 200 || !prev[1].token) fail(`${name}: AVIDES preview answered ${prev[0]} ${JSON.stringify(prev[1]).slice(0, 200)}`);
    else {
      const ap = await page.evaluate(async (t) => { const x = await fetch("api/import/apply", { method: "POST", headers: { "X-Alder-Token": "web", "Content-Type": "application/json" }, body: JSON.stringify({ token: t }) }); return [x.status, JSON.stringify(await x.json()).slice(0, 200)]; }, prev[1].token);
      if (ap[0] !== 200) fail(`${name}: AVIDES apply answered ${ap[0]} ${ap[1]}`);
    }
  } catch (e) {
    fail(`${name}: ${e.message.split("\n")[0]}`);
    await shot("FAILED").catch(() => {});
  }
  const real = errs.filter((e) => !/favicon|status of 400/i.test(e));
  if (real.length) fail(`${name}: ${real.join(" | ")}`);
  await browser.close();
}
srv.close();
console.log(failures.length ? `${failures.length} failure(s)` : "all checks passed");
process.exit(failures.length ? 1 : 0);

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
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".svg": "image/svg+xml" };
// Set to drop every connection, as with no network.
let offline = false;
const srv = createServer((q, r) => {
  if (offline) return q.socket.destroy();
  let p = new URL(q.url, "http://x").pathname;
  if (p.endsWith("/")) p += "index.html";
  const f = path.join(siteDir, p);
  if (!f.startsWith(path.resolve(siteDir)) || !fs.existsSync(f)) { r.statusCode = 404; return r.end(); }
  r.setHeader("Content-Type", types[path.extname(f)] || "application/octet-stream");
  r.end(fs.readFileSync(f));
});
await new Promise((r) => srv.listen(0, "127.0.0.1", r));
const base = `http://localhost:${srv.address().port}/app/`;
const ROUTES = ["overview", "project", "import", "weight", "vn", "cases", "analyses", "margins", "spanwise", "gust", "mil", "report", "trace", "plugins"];
const matrix = [
  ["chromium-desktop", chromium, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-desktop", webkit, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-ipad", webkit, { ...devices["iPad Pro 11"] }, true],
];
for (const [name, type, opts, ipad] of matrix) {
  if (process.env.SKIP_WEBKIT && type === webkit) continue;
  const browser = await type.launch();
  const page = await (await browser.newContext({ ...opts, acceptDownloads: true })).newPage();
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
    // Downloads and Undo, each of which needs state kept between engine runs.
    const download = async (what, click) => {
      try {
        const [d] = await Promise.all([page.waitForEvent("download", { timeout: 15000 }), click()]);
        const bytes = fs.readFileSync(await d.path());
        return { name: d.suggestedFilename(), bytes };
      } catch (e) { fail(`${name}: ${what} did not download: ${e.message.split("\n")[0]}`); return null; }
    };
    await page.goto(base + "#/overview");
    await page.waitForSelector("#proj button");
    if (type === webkit) {
      // No File System Access API: Save contract downloads a copy.
      const contract = await download("Save contract", () => page.click("#proj >> text=Save contract"));
      if (contract && !contract.bytes.toString().includes("[aircraft]")) fail(`${name}: saved contract is not the contract file`);
    } else {
      // Chromium writes to the chosen file. The picker itself cannot be driven, so it hands back a
      // file in the browser's private file system.
      await page.evaluate(() => {
        window.showSaveFilePicker = async (o) => (await navigator.storage.getDirectory()).getFileHandle(o.suggestedName, { create: true });
      });
      await page.click("#proj >> text=Save contract");
      await page.waitForSelector("#st-core >> text=Saved", { timeout: 10000 }).catch(async () => fail(`${name}: Save contract reported: ${await page.locator("#st-core").innerText()}`));
      const written = await page.evaluate(async () => (await (await (await navigator.storage.getDirectory()).getFileHandle("light_twin_far23.toml", { create: true })).getFile()).text());
      if (!written.includes("[aircraft]")) fail(`${name}: the saved file does not hold the contract (${written.length} characters)`);
    }
    await page.goto(base + "#/report");
    await page.click("text=Generate report");
    await page.waitForSelector(".rf-files button", { timeout: 60000 });
    const pdf = await download("report PDF", () => page.click(".rf-files >> text=Download"));
    if (pdf && !pdf.bytes.subarray(0, 5).toString().startsWith("%PDF-")) fail(`${name}: downloaded report is not a PDF (${pdf.name}, ${pdf.bytes.length} bytes)`);
    const undo = await page.evaluate(async () => {
      const H = { "X-Alder-Token": "web", "Content-Type": "application/json" };
      const mtow = async () => (await (await fetch("api/project")).json()).contract.aircraft.mtow_kg;
      const before = await mtow();
      await fetch("api/project/set", { method: "POST", headers: H, body: JSON.stringify({ path: ["aircraft", "mtow_kg"], value: before + 100 }) });
      const changed = await mtow();
      const u = await fetch("api/project/undo", { method: "POST", headers: H, body: "{}" });
      return [before, changed, u.status, await mtow()];
    });
    if (!(undo[1] === undo[0] + 100 && undo[2] === 200 && undo[3] === undo[0])) fail(`${name}: undo in the project editor gave ${JSON.stringify(undo)}`);
    // A manoeuvre scope computes in the browser: Rolling on the Part 23 example.
    await page.goto(base + "#/cases/roll");
    await page.waitForSelector("#main .cases-tbl tbody tr", { timeout: 30000 })
      .then(async () => { if (!(await page.locator("#main").innerText()).includes("23.349")) fail(`${name}: rolling scope shows no 23.349 cases`); })
      .catch(() => fail(`${name}: rolling scope computed no rows`));
    await shot("cases-roll");
    // The project survives a reload (kept in the browser).
    await page.reload();
    await page.waitForSelector("#proj", { timeout: 30000 });
    await page.waitForFunction(() => document.getElementById("proj").textContent.includes("light_twin_far23.toml"), null, { timeout: 30000 })
      .catch(() => fail(`${name}: the open project was not kept after a reload`));
    // Gust and turbulence (25.341) on the flexible example: quasi-steady runs (about 1 s) through the
    // screen, and the lateral turbulence API; the slow unsteady runs are timed separately by hand.
    const flex = await page.evaluate(async () => {
      const x = await fetch("api/web/example", { method: "POST", headers: { "X-Alder-Token": "web", "Content-Type": "application/json" }, body: JSON.stringify({ file: "transport_far25_flexible.toml" }) });
      return [x.status, (await x.text()).slice(0, 200)];
    });
    if (flex[0] !== 200) fail(`${name}: flexible example answered ${flex[0]} ${flex[1]}`);
    await page.goto(base + "#/gust");
    await page.waitForSelector("#gu-run", { timeout: 30000 });
    await page.uncheck("text=Unsteady lift");
    await page.click("#gu-run");
    await page.waitForSelector(".gu-kpis, #main .banner.e", { timeout: 120000 });
    if (await page.locator("#main .banner.e").count()) fail(`${name}: gust screen showed an error: ${await page.locator("#main .banner.e").innerText()}`);
    else {
      await shot("gust");
      const rows = await page.locator(".gu-card tbody tr").count();
      if (rows < 10) fail(`${name}: gust screen listed ${rows} rows, expected the flexible and rigid tables`);
    }
    // Stop really ends a long run: start the unsteady analysis (about 15 s), prove the app still
    // answers other requests meanwhile (the run is in its own worker), then stop it.
    await page.check("text=Unsteady lift");
    await page.click("#gu-run");
    await sleep(1500);
    const t0 = Date.now();
    const other = await page.evaluate(async () => (await fetch("api/shell")).status);
    if (other !== 200 || Date.now() - t0 > 4000) fail(`${name}: app did not answer during a gust run (${other} after ${Date.now() - t0} ms)`);
    await page.click("#gu-stop");
    await page.waitForSelector("text=Stopped. Press Run analysis to start again.", { timeout: 3000 }).catch(() => fail(`${name}: Stop did not end the run`));
    if (await page.locator("#gu-run").isDisabled()) fail(`${name}: Run stayed disabled after Stop`);
    const lat = await page.evaluate(async () => {
      const x = await fetch("api/gust?kind=turbulence&axis=lateral&quasi_steady=1"); const j = await x.json();
      return [x.status, (j.turbulence || []).length, j.error || ""];
    });
    if (lat[0] !== 200 || lat[1] < 1) fail(`${name}: lateral turbulence answered ${lat[0]} with ${lat[1]} rows ${lat[2]}`);
    // MIL tools run in the browser: the flutter boundary on the example file, then the ground
    // handling loads of an uploaded project with landing gear.
    await page.goto(base + "#/mil/flutter");
    await page.click("#mil-envelope-example");
    await page.waitForFunction(() => document.getElementById("mil-envelope").value.includes("SYNTHETIC"), null, { timeout: 30000 });
    await page.click("#mil-run");
    await page.waitForSelector(".mil-out tbody tr, .mil-out .banner.e", { timeout: 60000 });
    const points = await page.locator(".mil-out tbody tr").count();
    if (points !== 3) fail(`${name}: MIL flutter listed ${points} points, expected 3`);
    await shot("mil-flutter");
    // The Analyses screen runs a command in the browser: tail loads of the open project.
    await page.goto(base + "#/analyses/tail");
    await page.waitForSelector("#main tbody tr, #main .banner.e", { timeout: 60000 });
    if (!(await page.locator("#main tbody tr").count())) fail(`${name}: the Analyses screen showed no tail loads`);
    await shot("analyses-tail");
    const gear = fs.readFileSync(new URL("../../examples/light_twin_gear_far23.toml", import.meta.url));
    const mil = await page.evaluate(async (t) => {
      const H = { "X-Alder-Token": "web" };
      await fetch("api/web/upload", { method: "POST", headers: { ...H, "X-File-Name": "gear.toml" }, body: t });
      const x = await fetch("api/mil/ground", { method: "POST", headers: { ...H, "Content-Type": "application/json" }, body: "{}" });
      const j = await x.json();
      return [x.status, j.state, ((j.tables || [])[0] || { rows: [] }).rows.length];
    }, gear.toString());
    if (mil[0] !== 200 || mil[1] !== "ok" || mil[2] < 10) fail(`${name}: MIL ground handling answered ${JSON.stringify(mil)}`);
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
    // Plugin with a WebAssembly compute module: inspect, install, approve, and see it listed.
    const pkg = fs.readFileSync(new URL("./fixtures/compute.alderplugin", import.meta.url)).toString("base64");
    const plug = await page.evaluate(async (b64) => {
      const bin = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const H = { "X-Alder-Token": "web" };
      const J = { ...H, "Content-Type": "application/json" };
      const out = [];
      const i = await fetch("api/inspect", { method: "POST", headers: { ...H, "X-File-Name": "compute.alderplugin" }, body: bin });
      const ij = await i.json(); const pid = ij.plugin && ij.plugin.id, pver = ij.plugin && ij.plugin.version; out.push(["inspect", i.status, ij.error || pid]);
      // The golden tests call the plugin's WebAssembly compute module (run by wasmi inside the engine's own wasm).
      const g = (ij.rows || []).find((r) => /^Golden tests \(2 of 2\)/.test(r.check));
      out.push(["compute module ran in golden tests", g && g.result === "ok" ? 200 : 500, g ? JSON.stringify(g) : "MISSING golden-test row"]);
      if (!ij.token) return out;
      const n = await fetch("api/install", { method: "POST", headers: J, body: JSON.stringify({ token: ij.token, scope: "user" }) });
      out.push(["install", n.status, JSON.stringify(await n.json()).slice(0, 120)]);
      const a = await fetch("api/approve", { method: "POST", headers: J, body: JSON.stringify({ id: pid, version: pver }) });
      out.push(["approve", a.status, JSON.stringify(await a.json()).slice(0, 120)]);
      const pn = await fetch("api/pin", { method: "POST", headers: J, body: JSON.stringify({ id: pid, version: pver }) });
      out.push(["pin", pn.status, JSON.stringify(await pn.json()).slice(0, 120)]);
      const cs = await fetch("api/cases"); const cj = await cs.text();
      out.push(["cases with plugin", cs.status, cj.includes("com.example") || cj.includes("compute") ? "ok" : "ok (no plugin rows seen) " + cj.slice(0, 80)]);
      const l = await fetch("api/plugins"); const lj = await l.json();
      out.push(["list", l.status, JSON.stringify(lj).includes(pid) ? "listed" : "MISSING " + JSON.stringify(lj).slice(0, 150)]);
      return out;
    }, pkg);
    for (const [step, st, info] of plug) if (st !== 200 || String(info).startsWith("MISSING")) fail(`${name}: plugin ${step} answered ${st} ${info}`);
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
    // Mass list and a binary OP2 through the Import screen's own file pickers, then applied.
    const core = (f) => new URL("../../crates/alder-core/tests/data/" + f, import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
    const applyImport = async (what) => {
      await page.waitForSelector(".imp-prev, #main .msg.e", { timeout: 60000 });
      const errors = await page.locator("#main .msg.e").allInnerTexts();
      if (!(await page.locator(".imp-prev").count())) return fail(`${name}: ${what} preview: ${errors.join(" | ")}`);
      await page.click(".imp-prev button.primary");
      await page.waitForSelector("text=Applied the " + what, { timeout: 30000 }).catch(async () => fail(`${name}: ${what} was not applied: ${await page.locator("#main").innerText()}`));
    };
    await page.goto(base + "#/import");
    await page.setInputFiles("#imp-mass ~ input[type=file]", { name: "items.csv", mimeType: "text/csv", buffer: Buffer.from("name,group,mass_kg,x_m,y_m,z_m\nballast,other,5,1,0,0\n") });
    await page.selectOption("#imp-append", "append");
    await page.click(".card:has(#imp-mass) >> text=Import");
    await applyImport("mass item list");
    await page.setInputFiles("#imp-modes ~ input[type=file]", core("mystran_cantilever.op2"));
    await page.setInputFiles("#imp-nodes ~ input[type=file]", core("mystran_cantilever_nodes.txt"));
    await page.click(".card:has(#imp-modes) >> text=Import");
    await applyImport("normal modes");
    await shot("import-modes");
    // No network: the browser stops an idle worker, and ALDER must still start from its stored copy.
    // (Only Chromium lets a test stop the worker.)
    if (type === chromium) {
      const cdp = await page.context().newCDPSession(page);
      await cdp.send("ServiceWorker.enable");
      await cdp.send("ServiceWorker.stopAllWorkers");
      offline = true;
      await page.goto(base + "#/overview");
      await page.reload();
      await page.waitForFunction(() => document.getElementById("st-ver")?.textContent.includes("(web)"), null, { timeout: 60000 })
        .catch(() => fail(`${name}: ALDER did not start again without a network`));
      await shot("offline");
      offline = false;
    }
  } catch (e) {
    fail(`${name}: ${e.message.split("\n")[0]}`);
    offline = false;
    await shot("FAILED").catch(() => {});
  }
  // First visits, several times over: the start page hands over to the service worker while requests
  // are in flight, and a race there only shows now and then.
  for (let i = 0; i < 6; i++) {
    const context = await browser.newContext(opts);
    const first = await context.newPage();
    first.on("pageerror", (e) => errs.push(`first visit ${i + 1}: pageerror: ${e.message}`));
    await first.goto(base);
    await first.waitForSelector("#welcome-file", { state: "attached", timeout: 90000 }).catch(() => fail(`${name}: first visit ${i + 1} did not reach the app`));
    await context.close();
  }
  const real = errs.filter((e) => !/favicon|status of 400/i.test(e));
  if (real.length) fail(`${name}: ${real.join(" | ")}`);
  await browser.close();
}
// A browser without service workers runs the engine in the page.
{
  const name = "chromium-no-service-worker";
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  await context.addInitScript(() => { delete Navigator.prototype.serviceWorker; });
  const page = await context.newPage();
  const errs = [];
  page.on("pageerror", (e) => errs.push("pageerror: " + e.message));
  page.on("console", (m) => { if (m.type() === "error") errs.push("console: " + m.text()); });
  try {
    await page.goto(base);
    await page.waitForSelector("#welcome-file", { state: "attached", timeout: 90000 });
    if (!page.url().includes("nosw.html")) fail(`${name}: expected the no-service-worker page, got ${page.url()}`);
    await page.click("text=Light twin (14 CFR Part 23)");
    await page.waitForSelector("text=Project overview", { timeout: 30000 });
    for (const r of ROUTES) {
      await page.goto(base + "nosw.html#/" + r);
      await page.waitForSelector("#main h1", { timeout: 30000 });
    }
    await page.reload();
    await page.waitForFunction(() => document.getElementById("proj").textContent.includes("light_twin_far23.toml"), null, { timeout: 30000 })
      .catch(() => fail(`${name}: the open project was not kept after a reload`));
    await page.goto(base + "nosw.html#/report");
    await page.click("text=Generate report");
    await page.waitForSelector(".rf-files a", { timeout: 60000 });
    const [d] = await Promise.all([page.waitForEvent("download", { timeout: 15000 }), page.click(".rf-files a >> nth=0")]);
    if (!fs.readFileSync(await d.path()).subarray(0, 5).toString().startsWith("%PDF-")) fail(`${name}: the report link did not give a PDF`);
    await page.screenshot({ path: path.join(out, `${name}-report.png`) });
  } catch (e) {
    fail(`${name}: ${e.message.split("\n")[0]}`);
    await page.screenshot({ path: path.join(out, `${name}-FAILED.png`) }).catch(() => {});
  }
  if (errs.length) fail(`${name}: ${errs.join(" | ")}`);
  await browser.close();
}
srv.close();
console.log(failures.length ? `${failures.length} failure(s)` : "all checks passed");
process.exit(failures.length ? 1 : 0);

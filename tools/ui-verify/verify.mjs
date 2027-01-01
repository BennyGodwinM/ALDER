// Drives `alder ui` in real browsers on the CI runner (Windows, macOS) and saves screenshots.
// Usage: node verify.mjs <old-binary> <new-binary> <out-dir> <contract.toml>
//   old-binary: a DEBUG build whose version is lower than new-binary's (debug builds accept
//               ALDER_UPDATE_ALLOW_PREFIX, which lets the update fetch from a local server).
//   new-binary: the build offered as the update.
//   ONLY_UPDATE=1: skip the screens and go straight to the update.
//   REAL_UPDATE=1: only the update, against the published GitHub release: new-binary is then the
//   program from that release's download, and nothing is served locally.
// Exit 1 if any screen logs a console/page error, overflows an iPad-size viewport, or the
// update does not replace the binary and come back on the new version.
import { chromium, webkit, devices } from "playwright";
import { spawn, spawnSync, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import net from "node:net";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const [oldBin, newBin, out, contract] = process.argv.slice(2);
if (!newBin) { console.error("usage: node verify.mjs <old> <new> <out> <contract>"); process.exit(2); }
fs.mkdirSync(out, { recursive: true });
const failures = [];
const fail = (m) => { console.error("FAIL: " + m); failures.push(m); };
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const sha = (f) => createHash("sha256").update(fs.readFileSync(f)).digest("hex");
const win = process.platform === "win32";

// A connection to the app that stays open across an update, as a browser's spare or keep-alive
// connection does. The restart must close it: one left open is never answered, so a page using it
// stays on "Loading…".
function hold(url, request) {
  const port = Number(new URL(url).port);
  return new Promise((res, rej) => {
    const h = { closed: false, what: request ? "keep-alive" : "idle" };
    h.s = net.connect(port, "127.0.0.1", () => {
      if (request) h.s.write(`GET /api/shell HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\n\r\n`);
      res(h);
    });
    h.s.on("data", () => {});
    h.s.on("error", () => {});
    h.s.on("close", () => { h.closed = true; });
    setTimeout(() => rej(new Error("could not connect to " + url)), 10000);
  });
}

let log = "";
function start(bin, args, env = {}, cwd = undefined) {
  const p = spawn(bin, args, { cwd, env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
  p.stderr.on("data", (d) => { log += d; });
  p.stdout.on("data", (d) => { log += d; });
  return new Promise((res, rej) => {
    let buf = "";
    p.stdout.on("data", (d) => { buf += d; const m = buf.match(/http:\/\/127\.0\.0\.1:\d+\//); if (m) res({ p, url: m[0] }); });
    p.on("exit", (c) => rej(new Error("alder exited early: " + c)));
    setTimeout(() => rej(new Error("alder did not print its URL")), 30000);
  });
}

const real = process.env.REAL_UPDATE === "1";
const updateOnly = real || process.env.ONLY_UPDATE === "1";

// ---- Part 1: every screen, in Chromium and WebKit, desktop and iPad size.
const ROUTES = ["overview", "project", "import", "weight", "vn", "cases", "analyses", "margins", "spanwise", "mil", "report", "trace", "plugins", "update"];
const matrix = [
  ["chromium-desktop", chromium, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-desktop", webkit, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-ipad", webkit, { ...devices["iPad Pro 11"] }, true],
  ["chromium-ipad", chromium, { viewport: { width: 834, height: 1194 }, hasTouch: true, isMobile: true }, true],
];
{
  const server = updateOnly ? null : await start(newBin, ["ui", contract, "--port", "0"]);
  const { p, url } = server ?? {};
  for (const [name, type, ctxOpts, ipad] of updateOnly ? [] : matrix) {
    if (process.env.SKIP_WEBKIT && type === webkit) continue;
    const browser = await type.launch();
    const ctx = await browser.newContext(ctxOpts);
    const page = await ctx.newPage();
    const errs = [];
    page.on("pageerror", (e) => errs.push("pageerror: " + e.message));
    page.on("console", (m) => { if (m.type() === "error") errs.push("console: " + m.text()); });
    await page.goto(url + "#/welcome");
    for (const r of ["welcome", ...ROUTES]) {
      errs.length = 0;
      await page.goto(url + "#/" + r);
      await page.waitForSelector("h1", { timeout: 15000 }).catch(() => fail(`${name} ${r}: no heading`));
      await sleep(600);
      await page.screenshot({ path: path.join(out, `${name}-${r}.png`) });
      const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      if (ipad && over > 1) fail(`${name} ${r}: page is ${over}px wider than the viewport`);
      // The update dialog on its own route reaches GitHub; offline CI has none, skip its network error.
      const unexpected = errs.filter((e) => !(r === "update" && /Failed to load resource|fetch|NetworkError|Load failed/i.test(e)));
      if (unexpected.length) fail(`${name} ${r}: ${unexpected.join(" | ")}`);
    }
    await browser.close();
  }
  p?.kill();
}

// ---- A screen left while it is still loading must not draw over the one opened next.
if (!updateOnly) {
  const { p, url } = await start(newBin, ["ui", contract, "--port", "0"]);
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  let slow = false;
  await page.route("**/api/**", async (route) => { if (slow) await sleep(1500); await route.continue().catch(() => {}); });
  await page.goto(url + "#/import");
  await page.waitForSelector("h1");
  const go = (r) => page.evaluate((h) => { location.hash = h; }, "#/" + r);
  const stillImport = async (from) => {
    const got = await page.evaluate(() => [document.querySelector("main h1")?.textContent, document.querySelector("aside").textContent]);
    if (got[0] !== "Import" || got[1] !== "") fail(`${from} drew over Import: heading "${got[0]}", side panel "${got[1].slice(0, 60)}"`);
  };
  for (const r of ["overview", "project", "weight", "vn", "cases", "margins", "spanwise", "mil", "report", "trace", "plugins"]) {
    slow = true;
    await go(r);
    await sleep(200);
    slow = false;
    await go("import");
    await sleep(3000);
    await stillImport(`${r}, left while loading,`);
  }
  // Spanwise redraws when its charts change width, also when they leave the page.
  await go("spanwise");
  await page.waitForSelector(".sw-chart");
  await go("import");
  await sleep(1000);
  await stillImport("spanwise, left after loading,");
  // Spanwise must not take the tool list of Analyses with it.
  await go("analyses");
  await page.waitForSelector("#side .an-side");
  await go("spanwise");
  await page.waitForSelector(".sw-chart");
  await go("analyses");
  await sleep(1000);
  if (await page.locator("#side .an-side").count() !== 1) fail("analyses: no tool list after visiting Spanwise");
  // An unknown address says so instead of showing the first tool.
  for (const [r, what] of [["analyses/canard", "analysis"], ["mil/canard", "MIL tool"]]) {
    await go(r);
    await sleep(500);
    const text = await page.locator("main").innerText();
    if (!text.includes(`There is no ${what} “canard”`)) fail(`${r}: unknown address not reported: ${text.slice(0, 80)}`);
  }
  await browser.close();
  p.kill();
}

// ---- The chart exports as an image, and choosing a trace record keeps the place in the list.
if (!updateOnly) {
  const { p, url } = await start(newBin, ["ui", contract, "--port", "0"]);
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true })).newPage();
  await page.goto(url + "#/vn");
  await page.waitForSelector(".vn-chart svg");
  for (const view of ["Full load", "All"]) {
    await page.click(`[aria-label="Loading condition"] >> text="${view}"`);
    const got = page.waitForEvent("download", { timeout: 10000 }).then((d) => d.suggestedFilename(), () => null);
    await page.click(".vn-head > button");
    if (!(await got)?.endsWith(".png")) fail(`vn: Export PNG of "${view}" downloaded nothing`);
  }
  await page.goto(url + "#/trace");
  await page.waitForSelector(".tr-tbl tr[tabindex]");
  const row = page.locator(".tr-tbl tr[tabindex]").nth(30);
  await row.focus();
  const top = await page.locator(".tr-scroll").evaluate((e) => e.scrollTop);
  await page.keyboard.press("Enter");
  const now = await page.evaluate(() => [document.querySelector(".tr-scroll").scrollTop, document.activeElement.className]);
  if (Math.abs(now[0] - top) > 2 || now[1] !== "tr-sel") fail(`trace: choosing a row moved the list from ${top} to ${now[0]}, focus on "${now[1]}"`);
  await browser.close();
  p.kill();
}

// ---- An analysis that did not compute still shows the warnings that say why.
if (!updateOnly) {
  const transport = path.join(path.dirname(contract), "transport_far25.toml");
  const { p, url } = await start(newBin, ["ui", transport, "--port", "0"]);
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.goto(url + "#/analyses/oei");
  await page.selectOption("#an-mil-class", "VF");
  await page.click("#an-run");
  await page.waitForSelector(".an-out .banner.e");
  if (!(await page.locator(".an-out").innerText()).includes("this engine is skipped")) fail("analyses: 'see the warnings' with no warnings shown");
  await browser.close();
  p.kill();
}

// ---- Stop on the gust screen tells the server to stop computing.
if (!updateOnly) {
  const flexible = path.join(path.dirname(contract), "transport_far25_flexible.toml");
  const { p, url } = await start(newBin, ["ui", flexible, "--port", "0"]);
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.goto(url + "#/gust");
  await page.click("#gu-run");
  await sleep(1000);
  const stopped = page.waitForResponse((r) => r.url().endsWith("/api/stop"), { timeout: 15000 });
  await page.click("#gu-stop");
  if ((await stopped).status() !== 200) fail("gust: the server did not accept Stop");
  await page.waitForSelector("text=Stopped. Press Run analysis", { timeout: 5000 }).catch(() => fail("gust: no 'Stopped' message"));
  await page.screenshot({ path: path.join(out, "gust-stopped.png") });
  await browser.close();
  p.kill();
}

// ---- What the Windows screen test of 0.5.0 asked for: plain paths, the Load cases inputs, the MIL
// check of the roll, and a clear message for a missing field.
if (!updateOnly) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "alder-screens-"));
  const exe = path.resolve(newBin);
  const text = fs.readFileSync(contract, "utf8");
  const example = (name) => fs.readFileSync(path.join(path.dirname(contract), name), "utf8");
  const write = (name, body, from = text) => {
    if (body === from) fail(`${name}: the example no longer has the text this check edits`);
    fs.writeFileSync(path.join(tmp, name), body);
  };
  fs.writeFileSync(path.join(tmp, "wing.toml"), text);
  const gear = example("light_twin_gear_far23.toml");
  write("piston.toml", gear.replaceAll("power_w = 190000.0", "power_w = 190000.0\nrpm = 2700.0"), gear);
  // SYNTHETIC aileron data, as in crates/alder-cli/tests/ui_cases_inputs.rs.
  write("mil.toml", text.replace('cert_basis = "far23"', 'cert_basis = "none"')
    + "\n[aileron]\neta_start = 0.6\neta_end = 0.95\nmax_deflection_deg = 15.0\ncl_delta_per_rad = 0.12\ncl_p = -0.45\n");
  write("nomtow.toml", text.replace(/^mtow_kg.*\r?\n/m, ""));

  const browser = await chromium.launch();
  const open = async (file, route) => {
    // A file name alone, so that the app works the folders out itself.
    const { p, url } = await start(exe, ["ui", file, "--port", "0"], {}, tmp);
    const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
    await page.goto(url + "#/" + route);
    return { p, url, page };
  };
  const shows = (page, sel, what) => page.waitForSelector(sel, { timeout: 30000 })
    .then(() => true, () => { fail(what); return false; });
  const shot = (page, name) => page.screenshot({ path: path.join(out, name + ".png"), fullPage: true });

  {
    const { p, page } = await open("wing.toml", "report");
    await page.waitForSelector("#rf-out-r");
    const dir = await page.inputValue("#rf-out-r");
    console.log("report output folder: " + dir);
    if (dir.includes("\\\\?\\") || !path.isAbsolute(dir) || path.basename(dir) !== "alder_out")
      fail("report: the output folder shown is " + dir);
    await page.click('button[role=radio]:text-is("HTML")');
    await page.click('button:text-is("Generate report")');
    if (await shows(page, ".rf-files", "report: no files listed after Generate report")) {
      const listed = await page.locator(".rf-files").first().innerText();
      if (listed.includes("\\\\?\\")) fail("report: a written file is shown with \\\\?\\: " + listed);
    }
    await shot(page, "report-folder");
    p.kill();
  }
  {
    const { p, url, page } = await open("piston.toml", "cases/engine");
    await page.fill("#cases-m-cylinders", "6");
    await page.click("#cases-m-go");
    await shows(page, "text=×1.33 (6 cylinders)", "cases: 6 cylinders did not change the piston torque factor");
    await shot(page, "cases-cylinders");
    await page.goto(url + "#/cases/ground");
    await page.fill("#cases-m-n_inertia", "3.4");
    await page.click("#cases-m-go");
    await shows(page, "text=n = 3.40", "cases: the drop-test n was not used for the gear cases");
    await shot(page, "cases-gear-n");
    p.kill();
  }
  {
    const { p, page } = await open("mil.toml", "cases/roll");
    await page.click("#cases-rules-mil");
    await page.selectOption("#cases-m-class", "VU");
    await page.fill("#cases-m-basic_kg", "1500");
    await page.click("#cases-m-go");
    await shows(page, '[aria-label^="Rolling acceleration and check of the roll"] tbody tr:has-text("check, full opposite control")',
      "cases: no MIL check-of-the-roll rows");
    if (await page.inputValue("#cases-m-basic_kg") !== "1500") fail("cases: the MIL basic mass was not kept");
    await shot(page, "cases-mil-check");
    p.kill();
  }
  {
    const clear = (t) => t.includes("missing or wrong field") && t.includes("mtow_kg") && !t.includes("not valid");
    const { p, page } = await open("nomtow.toml", "cases");
    await shows(page, "text=Could not compute the load cases.", "missing mtow_kg: Load cases shows no error");
    const seen = await page.locator("main").innerText();
    if (!clear(seen)) fail("missing mtow_kg: the screen says: " + seen.slice(0, 300));
    await shot(page, "missing-mtow");
    p.kill();
    const cli = spawnSync(exe, ["validate", "nomtow.toml"], { cwd: tmp, encoding: "utf8" });
    if (cli.status !== 1 || !clear(cli.stderr)) fail(`missing mtow_kg: 'alder validate' exit ${cli.status}: ${cli.stderr}`);
  }
  await browser.close();
}

// ---- Part 2: the in-app update, end to end against a local release server or the real one.
{
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "alder-upd-"));
  // Characters that mean something to Windows' cmd, which restarts the app after the update.
  const awkward = path.join(tmp, "installed R&D (100%) %TEMP% ^x");
  const installed = path.join(awkward, win ? "alder.exe" : "alder");
  fs.mkdirSync(awkward);
  const project = path.join(awkward, "wing R&D.toml");
  fs.copyFileSync(contract, project);
  fs.copyFileSync(oldBin, installed);
  if (!win) fs.chmodSync(installed, 0o755);
  const oldHash = sha(installed), newHash = sha(newBin);
  const ver = execFileSync(newBin, ["--version"]).toString().trim().replace("alder v", "");
  let srv, release;
  const env = {};
  if (!real) {
    const target = execFileSync("rustc", ["-vV"]).toString().match(/host: (\S+)/)[1];
    const asset = `alder-v${ver}-${target}.${win ? "zip" : "tar.gz"}`;
    const stage = path.join(tmp, "stage", `alder-v${ver}`);
    fs.mkdirSync(stage, { recursive: true });
    fs.copyFileSync(newBin, path.join(stage, win ? "alder.exe" : "alder"));
    const archive = path.join(tmp, asset);
    // Zip with forward-slash entry names, as the release workflow's zips have (GNU tar on the
    // Windows runner cannot write zips).
    if (win) execFileSync("python", ["-c", "import sys,zipfile; z=zipfile.ZipFile(sys.argv[1],'w'); z.write(sys.argv[2], sys.argv[3]); z.close()", archive, path.join(stage, "alder.exe"), `alder-v${ver}/alder.exe`]);
    else execFileSync("tar", ["-czf", archive, "-C", path.dirname(stage), `alder-v${ver}`]);
    const sums = `${sha(archive)}  ${asset}\n`;
    srv = createServer((q, r) => {
      if (q.url.endsWith("/SHA256SUMS")) r.end(sums);
      else if (q.url.endsWith("/" + asset)) r.end(fs.readFileSync(archive));
      else { r.statusCode = 404; r.end(); }
    });
    await new Promise((r) => srv.listen(0, "127.0.0.1", r));
    const base = `http://127.0.0.1:${srv.address().port}/`;
    release = JSON.stringify({
      tag_name: "v" + ver, name: "ALDER v" + ver, body: "### Added\n- Verified update release", html_url: "https://example.test/r",
      prerelease: false, draft: false,
      assets: [{ name: asset, browser_download_url: base + asset }, { name: "SHA256SUMS", browser_download_url: base + "SHA256SUMS" }],
    });
    env.ALDER_UPDATE_ALLOW_PREFIX = base;
  }
  const { p, url } = await start(installed, ["ui", project, "--port", "0"], env);
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.route("https://api.github.com/**", async (r) => {
    if (!real) return r.fulfill({ status: 200, contentType: "application/json", body: release });
    const res = await r.fetch();
    if (res.ok()) return r.fulfill({ response: res });
    // Shared runner addresses often hit GitHub's anonymous rate limit; ask again with the job token.
    console.log("GitHub answered " + res.status() + " anonymously; using the job token for the release description");
    return r.fulfill({ response: await r.fetch({ headers: { ...r.request().headers(), authorization: "Bearer " + process.env.GH_TOKEN } }) });
  });
  // 0.1.0's server can leave a request unanswered, so reload until the older copy's page is up.
  for (let i = 0; i < 4; i++) {
    await page.goto(url + "#/overview", { timeout: 20000 }).catch(() => {});
    if (await page.waitForSelector("h1", { timeout: 15000 }).then(() => true, () => false)) break;
  }
  await page.click("#st-update");
  await page.waitForSelector("text=is available", { timeout: 15000 }).catch(() => fail("update dialog never showed 'available'"));
  await page.screenshot({ path: path.join(out, "update-1-available.png") });
  const held = [await hold(url, false), await hold(url, false), await hold(url, true)];
  await page.click('dialog button:has-text("Update and restart")');
  await sleep(300);
  await page.screenshot({ path: path.join(out, "update-2-installing.png") }).catch(() => {});
  // After the restart the page reloads itself on the new version.
  const onNewVersion = (timeout) => page.waitForFunction((v) => document.getElementById("st-ver")?.textContent.includes(v), ver, { timeout });
  try {
    // The reloaded page is served by the new program.
    await onNewVersion(60000);
    await page.waitForFunction(() => !document.querySelector("#main .state"), null, { timeout: 15000 }).catch(() => {});
    await sleep(800);
    await page.screenshot({ path: path.join(out, "update-3-after-restart.png") });
  } catch {
    fail("the page did not come back on v" + ver + " after the update");
    console.log("---- alder output ----\n" + log + "\n---- processes ----");
    try { console.log(execFileSync(win ? "tasklist" : "ps", win ? [] : ["aux"]).toString().split("\n").filter((l) => /alder/i.test(l)).join("\n")); } catch {}
    try { console.log("/api/shell after update:", await (await fetch(url + "api/shell")).text()); } catch (e) { console.log("port not answering:", String(e)); }
    await page.screenshot({ path: path.join(out, "update-3-FAILED.png") }).catch(() => {});
  }
  await sleep(3000);
  for (const h of held) {
    if (!h.closed) fail(`a ${h.what} connection opened before the update is still open after the restart`);
    h.s.destroy();
  }
  if (sha(installed) !== newHash) fail(`installed binary was not replaced (hash ${sha(installed)} is not the new build's)`);
  else console.log("installed binary replaced: old " + oldHash.slice(0, 8) + " -> new " + newHash.slice(0, 8));
  try {
    const shell = await (await fetch(url + "api/shell", { signal: AbortSignal.timeout(5000) })).json();
    if (shell.project !== path.basename(project)) fail(`after the restart the open project is ${shell.project}, not ${path.basename(project)}`);
  } catch (e) { fail("no answer after the restart: " + e); }
  await browser.close();
  srv?.close();
  p.kill();
  // The restarted copy is a separate detached process; the runner is discarded after the job.
}
console.log(failures.length ? `${failures.length} failure(s)` : "all checks passed");
process.exit(failures.length ? 1 : 0);

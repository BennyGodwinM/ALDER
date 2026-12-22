// Drives `alder ui` in real browsers on the CI runner (Windows, macOS) and saves screenshots.
// Usage: node verify.mjs <old-binary> <new-binary> <out-dir> <contract.toml>
//   old-binary: a DEBUG build whose version is lower than new-binary's (debug builds accept
//               ALDER_UPDATE_ALLOW_PREFIX, which lets the update fetch from a local server).
//   new-binary: the build offered as the update.
// Exit 1 if any screen logs a console/page error, overflows an iPad-size viewport, or the
// update does not replace the binary and come back on the new version.
import { chromium, webkit, devices } from "playwright";
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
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

let log = "";
function start(bin, args, env = {}) {
  const p = spawn(bin, args, { env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
  p.stderr.on("data", (d) => { log += d; });
  p.stdout.on("data", (d) => { log += d; });
  return new Promise((res, rej) => {
    let buf = "";
    p.stdout.on("data", (d) => { buf += d; const m = buf.match(/http:\/\/127\.0\.0\.1:\d+\//); if (m) res({ p, url: m[0] }); });
    p.on("exit", (c) => rej(new Error("alder exited early: " + c)));
    setTimeout(() => rej(new Error("alder did not print its URL")), 30000);
  });
}

// ---- Part 1: every screen, in Chromium and WebKit, desktop and iPad size.
const ROUTES = ["overview", "project", "import", "weight", "vn", "cases", "margins", "spanwise", "report", "trace", "plugins", "update"];
const matrix = [
  ["chromium-desktop", chromium, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-desktop", webkit, { viewport: { width: 1440, height: 900 } }, false],
  ["webkit-ipad", webkit, { ...devices["iPad Pro 11"] }, true],
  ["chromium-ipad", chromium, { viewport: { width: 834, height: 1194 }, hasTouch: true, isMobile: true }, true],
];
{
  const { p, url } = await start(newBin, ["ui", contract, "--port", "0"]);
  for (const [name, type, ctxOpts, ipad] of matrix) {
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
      const real = errs.filter((e) => !(r === "update" && /Failed to load resource|fetch|NetworkError|Load failed/i.test(e)));
      if (real.length) fail(`${name} ${r}: ${real.join(" | ")}`);
    }
    await browser.close();
  }
  p.kill();
}

// ---- Part 2: the in-app update, end to end against a local release server.
{
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "alder-upd-"));
  const installed = path.join(tmp, "installed", win ? "alder.exe" : "alder");
  fs.mkdirSync(path.dirname(installed));
  fs.copyFileSync(oldBin, installed);
  if (!win) fs.chmodSync(installed, 0o755);
  const oldHash = sha(installed), newHash = sha(newBin);
  const target = execFileSync("rustc", ["-vV"]).toString().match(/host: (\S+)/)[1];
  const ver = execFileSync(newBin, ["--version"]).toString().trim().replace("alder v", "");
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
  const srv = createServer((q, r) => {
    if (q.url.endsWith("/SHA256SUMS")) r.end(sums);
    else if (q.url.endsWith("/" + asset)) r.end(fs.readFileSync(archive));
    else { r.statusCode = 404; r.end(); }
  });
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  const base = `http://127.0.0.1:${srv.address().port}/`;
  const release = JSON.stringify({
    tag_name: "v" + ver, name: "ALDER v" + ver, body: "### Added\n- Verified update release", html_url: "https://example.test/r",
    prerelease: false, draft: false,
    assets: [{ name: asset, browser_download_url: base + asset }, { name: "SHA256SUMS", browser_download_url: base + "SHA256SUMS" }],
  });
  const { p, url } = await start(installed, ["ui", contract, "--port", "0"], { ALDER_UPDATE_ALLOW_PREFIX: base });
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.route("https://api.github.com/**", (r) => r.fulfill({ status: 200, contentType: "application/json", body: release }));
  await page.goto(url + "#/overview");
  await page.waitForSelector("h1");
  await page.click("#st-update");
  await page.waitForSelector("text=is available", { timeout: 15000 }).catch(() => fail("update dialog never showed 'available'"));
  await page.screenshot({ path: path.join(out, "update-1-available.png") });
  await page.click("text=Update and restart");
  await sleep(300);
  await page.screenshot({ path: path.join(out, "update-2-installing.png") }).catch(() => {});
  // After the restart the page reloads itself on the new version.
  try {
    await page.waitForFunction((v) => document.getElementById("st-ver")?.textContent.includes(v), ver, { timeout: 60000 });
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
  if (sha(installed) !== newHash) fail(`installed binary was not replaced (hash ${sha(installed)} is not the new build's)`);
  else console.log("installed binary replaced: old " + oldHash.slice(0, 8) + " -> new " + newHash.slice(0, 8));
  await browser.close();
  srv.close();
  p.kill();
  // The restarted copy is a separate detached process; the runner is discarded after the job.
}
console.log(failures.length ? `${failures.length} failure(s)` : "all checks passed");
process.exit(failures.length ? 1 : 0);

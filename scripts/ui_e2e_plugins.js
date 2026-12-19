// Headless click-through of the plugin manager (`alder ui`): install, use, override, update, remove.
// usage: NODE_PATH=$(npm root -g) node scripts/ui_e2e_plugins.js [path/to/alder] [screenshot-dir]
// Needs Node and Playwright with Chromium. Builds its packages and contract in a temp folder and starts and
// stops its own server. Exits 1 on any failed step or unexpected page error. Not part of CI.
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const alder = process.argv[2] || path.join(root, 'target/release/alder');
const shots = process.argv[3] || null;
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'alder-e2e-'));
const home = path.join(tmp, 'home'); fs.mkdirSync(home);
const ex = path.join(root, 'examples/plugins/example-spec');
const v11 = path.join(tmp, 'v11');
fs.cpSync(ex, v11, { recursive: true });
fs.writeFileSync(path.join(v11, 'plugin.toml'), fs.readFileSync(path.join(v11, 'plugin.toml'), 'utf8').replace('1.0.0', '1.1.0'));
const exc = path.join(root, 'examples/plugins/example-compute');
for (const d of [ex, v11, exc]) execFileSync(alder, ['plugin', 'pack', d, '--out', tmp], { stdio: 'ignore' });
const t = fs.readFileSync(path.join(root, 'examples/plugin_light_twin.toml'), 'utf8');
const contract = path.join(tmp, 'c.toml');
fs.writeFileSync(contract, t.slice(0, t.indexOf('[[plugins]]')) + t.slice(t.indexOf('[aircraft]')));
const port = 20000 + Math.floor(Math.random() * 20000);
const srv = spawn(alder, ['ui', contract, '--port', String(port)], { env: { ...process.env, HOME: home, USERPROFILE: home, ALDER_APPROVALS: path.join(home, 'approved.toml') }, stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
(async () => {
  let failed = null; const errs = [];
  const b = await chromium.launch();
  try {
    await sleep(1500);
    const p = await b.newPage({ viewport: { width: 1280, height: 800 } });
    p.on('pageerror', e => errs.push('pageerror ' + e.message));
    p.on('response', r => { if (r.status() >= 400 && !r.url().endsWith('/api/param')) errs.push(r.status() + ' ' + r.url()); });
    p.on('dialog', d => d.accept());
    const shot = async n => { if (shots) { fs.mkdirSync(shots, { recursive: true }); await p.screenshot({ path: path.join(shots, n + '.png') }); } };
    const up = async f => { await p.setInputFiles('#file', path.join(tmp, f)); await p.waitForSelector('text=Install plugin'); };
    await p.goto(`http://127.0.0.1:${port}/#/plugins`);
    await p.waitForSelector('text=No plugins installed'); await shot('1-empty');
    await up('com.example.str-001-1.0.0.alderplugin'); await shot('2-inspect');
    await p.click('button.primary:has-text("Install")'); await p.waitForSelector('text=1 plugin installed');
    await p.click('button:has-text("Use in this project")'); await p.waitForSelector('text=Stop using in this project');
    const inp = p.locator('input[id^="pf-"]').first();
    await inp.fill('4.2'); await inp.press('Enter'); await p.waitForSelector('text=Reset to default'); await shot('3-override');
    await inp.fill('99'); await inp.press('Enter'); await p.waitForSelector('.msg.e', { timeout: 5000 });
    if (!(await p.locator('.msg.e').first().innerText()).startsWith('Outside the range')) throw new Error('no range message');
    await up('com.example.str-001-1.1.0.alderplugin');
    await p.click('button.primary:has-text("Install")'); await p.waitForSelector('text=2 plugins installed');
    await p.click('tr:has-text("1.0.0")'); await p.waitForSelector('text=Use version 1.1.0 in this project'); await shot('4-update-offer');
    await p.click('button:has-text("Use version 1.1.0 in this project")'); await p.waitForSelector('text=This project now uses');
    const c = fs.readFileSync(contract, 'utf8');
    if (!/version = "1\.1\.0"/.test(c) || !/n_pos = 4\.2/.test(c)) throw new Error('contract not updated with the override carried: ' + c.slice(c.indexOf('[[plugins]]'), c.indexOf('[[plugins]]') + 300));
    await p.click('tr:has-text("1.0.0")'); await p.waitForSelector('button:has-text("Remove this version")'); await shot('5-remove-offer');
    await p.click('button:has-text("Remove this version")'); await p.waitForSelector('text=1 plugin installed'); await shot('6-removed');
    if (await p.locator('button:has-text("Remove this version")').count() !== 0) throw new Error('a pinned plugin offers Remove');
    // Tier 3: a plugin with a WebAssembly module must be approved before it can be used.
    await up('com.example.str-002-1.0.0.alderplugin');
    await p.waitForSelector('text=This plugin runs code'); await shot('7-inspect-code');
    await p.click('button.primary:has-text("Install")'); await p.waitForSelector('text=2 plugins installed');
    await p.click('tr:has-text("EX-STR-002"), tr:has-text("compute module")'); await p.waitForSelector('text=Runs code'); await shot('8-approve-offer');
    if (!(await p.locator('button:has-text("Use in this project")').isDisabled())) throw new Error('unapproved code can be used');
    await p.click('button:has-text("Review and approve code")'); await p.waitForSelector('text=Code approved'); await shot('9-approved');
    if (await p.locator('button:has-text("Use in this project")').isDisabled()) throw new Error('approved code cannot be used');
    if (errs.length) throw new Error('unexpected errors: ' + JSON.stringify(errs));
    console.log('plugin manager click-through: ok');
  } catch (e) { failed = e; console.error('FAIL', e.message); }
  await b.close(); srv.kill(); fs.rmSync(tmp, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})();

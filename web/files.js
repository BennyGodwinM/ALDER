// Browser build only: save the open contract back to a file on disk. Chrome and Edge have the File
// System Access API, so ALDER can write the file you opened; other browsers download a copy.
let handle = null;

// Another tab opening a project changes what the engine holds, so this tab forgets its file.
const tabs = "BroadcastChannel" in window ? new BroadcastChannel("alder-web") : null;
if (tabs) tabs.onmessage = () => { handle = null; };

export const canWriteBack = typeof window.showSaveFilePicker === "function";
const TYPES = [{ description: "ALDER contract", accept: { "text/plain": [".toml"] } }];

/** A project was opened: `h` is the file it came from, if the browser gave us one. */
export function opened(h) {
  handle = h || null;
  if (tabs) tabs.postMessage("opened");
}

/** Ask for a contract file, keeping the right to write it back. Null if cancelled. */
export async function pick() {
  try {
    const [h] = await window.showOpenFilePicker({ types: TYPES });
    return { file: await h.getFile(), handle: h };
  } catch (e) {
    if (e.name === "AbortError") return null;
    throw e;
  }
}

/** Write the open contract (file name `name`) to disk. Returns the file written, or null if cancelled. */
export async function save(name) {
  try {
    // The picker and the permission prompt need the click that brought us here, so they come first.
    let target = handle;
    if (target && target.requestPermission && (await target.requestPermission({ mode: "readwrite" })) !== "granted") target = null;
    if (!target) target = await window.showSaveFilePicker({ suggestedName: name, types: TYPES });
    const shell = await (await fetch("api/shell")).json();
    if (shell.project !== name) throw new Error("Another tab opened a different project. Reload this page, then save.");
    const r = await fetch("api/web/contract?name=" + encodeURIComponent(name));
    if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error || "Request failed.");
    const bytes = await r.arrayBuffer();
    const w = await target.createWritable();
    await w.write(bytes);
    await w.close();
    handle = target;
    return target.name;
  } catch (e) {
    if (e.name === "AbortError") return null;
    throw e;
  }
}

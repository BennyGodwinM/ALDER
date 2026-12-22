// First visit: install the service worker, then reload into the app it serves.
(async () => {
  const m = document.getElementById("m");
  const fail = (t) => { m.className = "e"; m.textContent = t; };
  if (!window.WebAssembly) return fail("This browser cannot run ALDER (it needs WebAssembly). Use a current Chrome, Edge, Firefox or Safari, or run 'alder ui' on your computer.");
  // No service worker (some private windows and in-app browsers, lockdown modes, plain http):
  // the page runs the engine itself.
  const direct = () => location.replace("nosw.html" + location.hash);
  if (!("serviceWorker" in navigator) || !window.isSecureContext) return direct();
  try {
    const reg = await navigator.serviceWorker.register("sw.js", { type: "module", scope: "./" });
    await navigator.serviceWorker.ready;
    if (!navigator.serviceWorker.controller) await new Promise((r) => { navigator.serviceWorker.addEventListener("controllerchange", r, { once: true }); setTimeout(r, 4000); });
    // Leaving while the update check is still fetching sw.js makes WebKit report a page error.
    await Promise.race([reg.update().catch(() => {}), new Promise((r) => setTimeout(r, 3000))]);
    location.replace("./");
  } catch (e) {
    console.warn("[alder] no service worker:", e);
    direct();
  }
})();

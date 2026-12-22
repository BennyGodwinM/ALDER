// First visit: install the service worker, then reload into the app it serves.
(async () => {
  const m = document.getElementById("m");
  const fail = (t) => { m.className = "e"; m.textContent = t; };
  if (!("serviceWorker" in navigator) || !window.isSecureContext) {
    return fail("This browser cannot run ALDER offline here (it needs service workers and HTTPS or localhost). Use a current Chrome, Edge, Firefox or Safari, or run 'alder ui' on your computer.");
  }
  try {
    const reg = await navigator.serviceWorker.register("sw.js", { type: "module", scope: "./" });
    await navigator.serviceWorker.ready;
    if (!navigator.serviceWorker.controller) await new Promise((r) => { navigator.serviceWorker.addEventListener("controllerchange", r, { once: true }); setTimeout(r, 4000); });
    // Leaving while the update check is still fetching sw.js makes WebKit report a page error.
    await Promise.race([reg.update().catch(() => {}), new Promise((r) => setTimeout(r, 3000))]);
    location.replace("./");
  } catch (e) {
    fail("Could not start ALDER in this browser: " + e.message + " Reload the page to try again, or run 'alder ui' on your computer.");
  }
})();

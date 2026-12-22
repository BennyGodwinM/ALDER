// For browsers without service workers (some private windows and in-app browsers, lockdown modes,
// plain http): run the engine in the page itself and answer the app's `api/` requests from it.
// Nothing else changes, but ALDER then needs a connection to load.
(() => {
  const real = window.fetch.bind(window);
  const api = new URL("api/", location.href).pathname;
  let engine = null;
  const runtime = () => engine || (engine = (async () => {
    const { Runtime } = await import("./runtime.js");
    const response = await real("alder-web.wasm");
    return new Runtime(await WebAssembly.compile(await response.arrayBuffer()));
  })().catch((e) => { engine = null; throw e; }));

  window.fetch = async (input, init) => {
    const req = new Request(input, init);
    const url = new URL(req.url);
    if (url.origin !== location.origin || !url.pathname.startsWith(api)) return real(input, init);
    const body = req.method === "GET" ? new Uint8Array() : new Uint8Array(await req.arrayBuffer());
    const r = await (await runtime()).request(
      { method: req.method, url: "/api/" + url.pathname.slice(api.length) + url.search, token: "web", file_name: req.headers.get("X-File-Name") },
      body,
    );
    return new Response(r.body, { status: r.status, headers: { "Content-Type": r.content_type } });
  };

  // Plain links to engine files would ask the static host: hand over the file instead.
  document.addEventListener("click", (e) => {
    const a = e.target.closest && e.target.closest('a[href^="api/"]');
    if (!a) return;
    e.preventDefault();
    ALDER.saveFile(a.getAttribute("href"), a.textContent);
  });

  window.ALDER_NO_SW = { reset: async () => (await runtime()).reset() };
})();

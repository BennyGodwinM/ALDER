"use strict";
// Traceability screen. Owner: the trace work item. Edit only this file (and tests/trace.rs, docs/src/ui/trace.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/07-traceability-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/trace.rs.
(() => {
const { el } = ALDER;
ALDER.register("trace", {
  title: "Traceability",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Traceability"),
      el("div", {class: "sub"}, "From every number back to its clause, equation, input and source page."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/07-traceability-desktop")));
  },
});
})();

"use strict";
// Load cases screen. Owner: the cases work item. Edit only this file (and tests/cases.rs, docs/src/ui/cases.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/04-load-cases-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/cases.rs.
(() => {
const { el } = ALDER;
ALDER.register("cases", {
  title: "Load cases",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Load cases"),
      el("div", {class: "sub"}, "The load case table with clauses, factors and the governing case per item."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/04-load-cases-desktop")));
  },
});
})();

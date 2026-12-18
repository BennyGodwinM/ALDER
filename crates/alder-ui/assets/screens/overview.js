"use strict";
// Project overview screen. Owner: the overview work item. Edit only this file (and tests/overview.rs, docs/src/ui/overview.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/15-project-overview-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/overview.rs.
(() => {
const { el } = ALDER;
ALDER.register("overview", {
  title: "Project overview",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Project overview"),
      el("div", {class: "sub"}, "Summary of the open project: status, issues, governing cases."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/15-project-overview-desktop")));
  },
});
})();

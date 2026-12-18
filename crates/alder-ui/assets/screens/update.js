"use strict";
// Update screen. Owner: the update work item. Edit only this file (and tests/update.rs, docs/src/ui/update.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/08-update-dialog-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/update.rs.
(() => {
const { el } = ALDER;
ALDER.register("update", {
  title: "Update",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Update"),
      el("div", {class: "sub"}, "Update available: release notes, accept or later."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/08-update-dialog-desktop")));
  },
});
})();

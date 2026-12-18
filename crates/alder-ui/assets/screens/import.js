"use strict";
// Import screen. Owner: the import work item. Edit only this file (and tests/import.rs, docs/src/ui/import.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/02-import-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/import.rs.
(() => {
const { el } = ALDER;
ALDER.register("import", {
  title: "Import",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Import"),
      el("div", {class: "sub"}, "Bring in an AVIDES or ORION export, or fill the native contract by hand."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/02-import-desktop")));
  },
});
})();

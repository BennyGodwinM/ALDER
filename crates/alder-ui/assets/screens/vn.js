"use strict";
// V-n diagram screen. Owner: the vn work item. Edit only this file (and tests/vn.rs, docs/src/ui/vn.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/03-vn-desktop (empty: 14, light: 16, iPad: 09)
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/vn.rs.
(() => {
const { el } = ALDER;
ALDER.register("vn", {
  title: "V-n diagram",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "V-n diagram"),
      el("div", {class: "sub"}, "Manoeuvre and gust envelope with the governing point and its working."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/03-vn-desktop (empty: 14, light: 16, iPad: 09)")));
  },
});
})();

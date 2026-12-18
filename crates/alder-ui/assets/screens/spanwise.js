"use strict";
// Spanwise loads screen. Owner: the spanwise work item. Edit only this file (and tests/spanwise.rs, docs/src/ui/spanwise.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/05-spanwise-desktop (iPad: 11)
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/spanwise.rs.
(() => {
const { el } = ALDER;
ALDER.register("spanwise", {
  title: "Spanwise loads",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Spanwise loads"),
      el("div", {class: "sub"}, "Shear, bending moment and torque along the wing for the critical cases."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/05-spanwise-desktop (iPad: 11)")));
  },
});
})();

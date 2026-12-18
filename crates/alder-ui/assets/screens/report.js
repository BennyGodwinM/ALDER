"use strict";
// Report & FEA screen. Owner: the report work item. Edit only this file (and tests/report.rs, docs/src/ui/report.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/06-report-fea-desktop (iPad: 12)
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/report.rs.
(() => {
const { el } = ALDER;
ALDER.register("report", {
  title: "Report & FEA",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Report & FEA"),
      el("div", {class: "sub"}, "Technical report export and FEA deck export (Nastran, Abaqus, ANSYS, CalculiX)."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/06-report-fea-desktop (iPad: 12)")));
  },
});
})();

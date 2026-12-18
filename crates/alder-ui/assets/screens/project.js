"use strict";
// Project editor screen. Owner: the project work item. Edit only this file (and tests/project.rs, docs/src/ui/project.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/01-project-editor-desktop (light: 17, iPad: 10)
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/project.rs.
(() => {
const { el } = ALDER;
ALDER.register("project", {
  title: "Project editor",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Project editor"),
      el("div", {class: "sub"}, "Edit the aircraft, masses, structure and the other contract tables."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/01-project-editor-desktop (light: 17, iPad: 10)")));
  },
});
})();

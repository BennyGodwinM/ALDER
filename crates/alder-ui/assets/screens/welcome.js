"use strict";
// Welcome screen. Owner: the welcome work item. Edit only this file (and tests/welcome.rs, docs/src/ui/welcome.md).
// Mockup: /mnt/project-files/loadsdev/ui-mockups-avides/13-welcome-empty-desktop
// Contract with the shell: ALDER.register(id, {title, render(ctx)}). ctx = {main, side, el, post, get, state}.
// Render explicit loading, empty, error and populated states. Data comes from /api/* routes in crates/alder-ui/src/api/welcome.rs.
(() => {
const { el } = ALDER;
ALDER.register("welcome", {
  title: "Welcome",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Welcome"),
      el("div", {class: "sub"}, "Open a project or start a new one."),
      el("div", {class: "card ph"}, el("b", {}, "Not built yet"),
        el("span", {class: "sub mock"}, "Placeholder. Design: ui-mockups-avides/13-welcome-empty-desktop")));
  },
});
})();

// Studio: the portable release's own panels. One mod, four views by `props().view`:
//   bar          the row at the bottom left: update, orchestrate, flow, web, mods, integrations
//   orchestrate  hand a goal to a lead agent that splits it between workers
//   mods         find, review, install, remove and share mods
//   update       how far an update is
import { View } from "gpui-kit";
import { props } from "herdr";
import { Bar } from "./bar.js";
import { Mods } from "./mods.js";
import { Orchestrate } from "./orchestrate.js";
import { Update } from "./update.js";

const VIEWS = { bar: Bar, mods: Mods, orchestrate: Orchestrate, update: Update };

export default class Studio extends View {
  init(_props, cx) {
    this.view = new (VIEWS[props()?.view] ?? Bar)(cx);
  }

  render(cx) {
    return this.view.render(cx);
  }
}

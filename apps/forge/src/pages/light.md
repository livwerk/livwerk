<!-- light; lights; lamp; lamps; light bulb; lampshade; table lamp; candle; lantern; spotlight; spot; glowing from inside; light shining through cloth; dark room; dim the room; evening; dusk; night scene; too dark; too bright -->
# Light: lamps, shades, dim rooms, evening

```js
import { ball, box, cyl, lathe, render } from "livwerk"

const table = box("table", { size: [1.2, 0.04, 0.7], of: "walnut" }).at([0, -0.04, 0])
const pole = cyl("pole", { radius: 0.008, height: 0.3, of: "brass" }).on(table)
const bulb = ball("bulb", { radius: 0.03, mat: { color: "#ffd9a0", glow: 30 } }).on(pole)
lathe("shade", { profile: [[0.14, 0], [0.09, 0.18], [0.088, 0.18], [0.138, 0], [0.14, 0]], of: "linen" }).at([0, 0.25, 0], { float: true })
render("cinematic", { look: bulb, frame: 0.08, light: 0.15, size: [1280, 960] })
```

- `glow: 30`: a bulb that lights what is around it, in its own color. 3 only looks lit. Other color: `glow: { color: "#ffb060", power: 30 }` or `{ temperature: 2700, power: 30 }`.
- `linen cotton silk satin paper` let light through. Any other look: `mat: { color, soft: 0.5, soft_color: color, two_sided: true }`.
- `render(style, { light, glow, exposure })`: `light` 1 is normal, 0.1 a dark room; `glow` scales every lamp; `exposure` 1 is twice as bright.
- Evening: `const sky = air({ sun: { left: 60, up: 6 }, clouds: 0.4 })`, night: `air({ night: true })`; give `sky` to `render` or `shot`. All settings: `help sky options`.
- Switch on during a film: `keys(bulb, { glow: [[0, 0], [1, { color: "#ffd9a0", power: 30 }]] })`.
- A beam without a visible bulb: `help light.set`.

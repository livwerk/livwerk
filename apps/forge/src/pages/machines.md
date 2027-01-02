<!-- gears; wheel; wheels; axle; drives; clockwork; something that turns -->
# Machines: wheels, axles, gear trains

`.hinge("axis")` turns a piece around its own axis without end. `.drives` links two of them; only the first is moved.

```js
import { cyl, go, look } from "livwerk"

const brass = look({ color: "#d3a55b", metal: 1, rough: 0.28 })
const wheel = (x, r) => cyl("wheel", { radius: r, height: 0.01, mat: brass }).lay("front").center([x, 0.1, 0]).hinge("axis")
const [big, small] = [wheel(0, 0.06), wheel(0.08, 0.02)]
big.drives(small, -60 / 20)
go(big, { joint: 360, for: 6 })
```

Ratio: turns of the second for one of the first, negative for meshing gears. A group needs `spots: { axis: hub.axis }`. Real teeth, trains and a clock: the clockwork package in the astronomical clock example.

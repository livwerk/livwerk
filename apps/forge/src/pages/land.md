<!-- island; erosion; hills; mountain; valley; cliff; grass; meadow; field; grass field; green hills -->
# Land: eroded hills, islands, valleys and cliffs

land(name, options) makes one piece of ground with slopes cut by running water, and colors it: rock on steep faces, grass, sand near the sea, snow on top. For worlds of several kilometers use world() instead (help worlds).

```js
import { air, box, land } from "livwerk"

const isle = land("isle", { shape: "cliffs", size: 260, height: 26, seed: 4, hold: [{ at: [20, -10], radius: 7, y: 19, blend: 8 }] })
box("hut", { size: [6, 3, 5], mat: { color: "#d8d2c4", rough: 0.9 } }).at([20, isle.level(20, -10), -10])
air({ hour: 17, clouds: 0.5, sea: { height: 1 } })
```

level(x, z)  height of the ground there; slope(x, z)  rise over run, 1 is 45 degrees
shape   hills, island, valley, or cliffs: a plateau that drops into the sea
size, height  in meters; cells  samples along one side, default 256
erode   0 is smooth, 0.5 default, 1.5 is deeply cut; rough  from rolling 0 to ridged 1
sea     water level, default 0; snow  height where snow begins
hold    level places to build on: at, radius, blend, and y; without y the place keeps its height
grass, rock, sand  colors

Scatter trees or stones with crowd() at points you check with level and slope. In the realtime view real grass grows on the green parts, waves break along the shore, and rock and soil get fine detail up close.

## falls: waterfalls
<!-- waterfall; water falling down a cliff -->

waterfall(name, { from, to, width, spread, seed }) drops a sheet of water from a lip to its foot. In the realtime view it flows, breaks up on the way down and throws mist.

## growth: a tree that grows
<!-- growth; sprout; a plant grows; time lapse -->

Build the tree with ages, then let it sprout. The oak, birch and pine in @livwerk/trees have real leaves: sprout(Oak({ ages: 8 }), { for: 8 }).

```js
import { livwerk, look, solid, sprout } from "livwerk"

livwerk.mesh.tree({ id: "oak", height: 6, seed: 3, grow: 8, bark: look({ color: "#6b5645", rough: 0.95 }).mat, leaf: { many: 3000, size: 0.12 } })
sprout(solid("oak"), { for: 8 })
```

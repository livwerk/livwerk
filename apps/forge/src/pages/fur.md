<!-- hair; plush; feathers; fluffy; furry animal; fur coat; cat; dog; whiskers -->
# Fur: plush, down and animal coats

fur(piece, options) grows real strands on a finished surface. Pictures and films render every strand with its own gloss, shine-through and shadow. Elsewhere it is a thin preview mesh. The coat follows its piece when it moves, bends or is animated.

```js
import { ball, fur, group, render } from "livwerk"

const body = ball("body", { radius: 0.05, mat: { color: "#8a4f1c", rough: 0.9 } })
const eyes = [-1, 1].map((s) => ball("eye", { radius: 0.007, mat: { color: "#0a0706", rough: 0.08, coat: 1 } })
  .center([s * 0.02, 0.078, 0.046], { float: true, through: true }))
const coat = fur(body, { length: 0.013, color: "#d98a35", tip: "#ffe2a0", comb: "bottom", clear: eyes })
group("toy", [body, ...eyes, coat])
render("studio", { look: body, from: { left: 20, up: 12 }, frame: 0.7, spp: 128 })
```

Give the piece under the fur the color of the roots. One fur over several pieces covers them as one body: fur([head, body], …).

## shape: length, density, tufts, curls
<!-- long hair; bald spot -->

length  meters, default 7% of the size      width  strand thickness in meters; more than 700,000 strands grow wider by themselves
thick   1 is a full coat, 0.3 is sparse     density  strands per square centimeter instead
vary    uneven length, 0 to 1               clump  strands gather into tufts, 0 to 1
fluff   strands point every which way       frizz  small kinks          curl  spirals, 0 to 3
wisps   a few long thin hairs that soften the outline, 0 to 1      ruffle  soft lumps and stray directions, 0 to 1
comb    direction it lies in: "bottom", { back: 1 } or [x, y, z]
lean    how flat it lies, 0 to 1            droop  how far it hangs     taper  thin tips

Chick down: fluff 0.9, frizz 1, vary 0.75, clump 0.25, lean 0.3, taper 0.4, wisps 0.7, ruffle 0.7, pale color and tip close together. Plush: vary 0.1, clump 0.1, lean 0. Lamb: curl 1.6, clump 0.8.

## color: roots, tips, patches, bare spots
<!-- spots and stripes -->

color and tip are the two ends, shade the variation between strands. rough and soft widen the gloss along and around a strand, gloss scales it.
clear: [eyes, beak]   no fur inside these pieces, shorter fur next to them; gap adds a margin in meters
mask, long and paint are functions of a surface point { at, to }, in the coordinates of the piece:
  mask   share of strands, 0 to 1
  long   factor of length
  paint  a color, [color, tip] or undefined for the usual one

```js
import { ball, fur } from "livwerk"

const body = ball("body", { radius: 0.05, mat: { color: "#5a4636", rough: 0.9 } })
fur(body, {
  length: 0.01, color: "#6d5442", tip: "#a58667",
  mask: ({ at }) => at[1] > -0.04 ? 1 : 0,
  long: ({ at }) => 1 + 8 * Math.max(0, at[1]),
  paint: ({ at, to }) => to[2] > 0.5 && at[1] < 0.01 ? "#f3ead8" : undefined,
})
```

## motion: inertia, wind, contact
<!-- fur in the wind -->

In a film the coat swings with its piece, bends in wind({ left: 4 }) and is pressed aside by other pieces, cloth included. Pictures settle it against what it touches.
stiff   0 is floppy, 1 springs back at once, default 0.5      drag   how soon it comes to rest
sway: false keeps the combed shape.

## wet: soaked fur
<!-- wet fur -->

wet: 0.8 darkens the fur, pulls it into points and lets it hang. In a film it can change: wet: [[0, 0], [1, 0], [1.3, 1], [6, 0.2]] as [seconds, amount].
wet(body) from help liquids works too: poured or splashed water soaks the fur only where it lands.

## cost: strands and memory
<!-- fur is slow -->

The number of strands drawn follows the distance of the camera: far away fewer and wider strands replace many thin ones. One film shot keeps one level. The result of film.shot and film.still lists strands and memory. Above 1.5 GB of GPU memory strands are thinned out automatically.

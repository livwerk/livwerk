<!-- organic; sculpting; face; statue; muscles; body; ears and a face; head of an animal -->
# Sculpting: organic forms, strokes, hands, folds, hair

1. Block out with union(…, { blend }) from balls and limbs: help booleans blend. Keep head, hands and clothes separate.
2. Refine with strokes. Coordinates are world meters; with view, points are [x, y] on that side.

```js
import { ball, limb, livwerk, look, union } from "livwerk"

const clay = look({ color: "#c98d6b", rough: 0.8 })
const skull = ball("skull", { radius: [0.075, 0.1, 0.09] }).at([0, 0.1, 0])
const neck = limb("neck", { path: [[0, 0, -0.02], [0, 0.13, -0.01]], radius: [0.05, 0.045] })
const head = union("head", skull, neck, { blend: 0.03, mat: clay })
livwerk.sculpt.stroke({ id: head.build(), sym: "x", view: "front", strokes: [
  { brush: "draw", path: [[0.032, 0.215]], r: 0.016, depth: -0.008 },
  { brush: "clay", path: [[0.01, 0.238], [0.03, 0.242], [0.05, 0.235]], r: 0.008, depth: 0.004 },
  { brush: "crease", path: [[0, 0.16], [0.02, 0.163]], r: [0.003, 0.004, 0.002], depth: -0.003 },
] })
```

build() finishes the piece and returns its id for livwerk.* commands. Place and dress it before that.

Brushes: draw inflate clay flatten scrape fill smooth pinch crease grab stamp noise mask. Rows of folds, feathers or scales: many strokes at once with together: true.
Hands: help sculpt.hand. Cloth folds: help sculpt.folds. Fur and grass: help mesh.hair, with a mat from look({ color, rough: 0.36, strand: true }).

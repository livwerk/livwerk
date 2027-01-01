# Trees: broadleaf, pine, bare

livwerk.mesh.tree grows a tree, root at the origin. Height and seed alone give a broadleaf tree without leaves. stems: trunk and main limbs as paths. crown: clouds the twigs grow into. Colors are linear RGB, 0 to 1.

```js
import { livwerk, look } from "livwerk"

livwerk.mesh.tree({
  id: "maple", height: 6.4, seed: 5, fine: 1.4, flare: 0.8,
  bark: look({ color: "#6b5645", rough: 0.95 }).mat,
  leaf: { many: 7000, size: 0.1, colors: [[0.42, 0.03, 0.02], [0.9, 0.3, 0.05]] },
})
```

Pine: straight trunk, level limbs, flat clouds.

```js
import { cosd, livwerk, look, sind } from "livwerk"

const stems = [{ path: [[0, -0.4, 0], [0, 0, 0], [0.5, 3, 0], [0.4, 6, 0]] }]
const crown = []
for (const [i, [y, long]] of [[2.1, 2.2], [3.2, 3], [4.2, 2.7], [5.2, 2], [6, 0.9]].entries()) {
  const on = (t, up) => [0.3 + sind(i * 137) * long * t, y + up, cosd(i * 137) * long * t]
  stems.push({ path: [on(0, 0), on(0.3, -0.12), on(1, 0.4)] })
  for (const t of [0.45, 0.75, 1]) crown.push({ at: on(t, 0.4 * t), size: [0.85, 0.13, 0.85], hollow: 0 })
}
livwerk.mesh.tree({
  id: "pine", height: 6.4, stems, crown, open: 0.68, apart: 3, power: 2.05, full: 0.7, taper: 1,
  bark: look({ color: "#5a4636", rough: 0.95 }).mat,
  leaf: { many: 20000, size: 0.06, up: 0.8, deep: 1, colors: [[0.03, 0.09, 0.03], [0.07, 0.16, 0.05]] },
})
```

Bare winter tree: crown clouds at the limb ends, points: 4000, wander: 0.45, no leaf. Airy crown: light: {}. leaf.round: 0.7 turns leaf shading outward, softer light. Ready oak, birch and pine: the trees package in the woodland example. Distant trees: thin: 0.02, twigs: {}.
Many trees: help repetition crowd. Every option: help mesh.tree.

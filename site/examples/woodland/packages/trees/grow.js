import { group, livwerk, rand, solid } from "livwerk"
import { sprigs } from "./sprigs.js"

export const params = {
  height: (value, min, max) => ({ value, min, max, unit: "m" }),
  seed: { value: 1, min: 1, max: 9999, step: 1, note: "Another number, another tree" },
  lush: { value: 1, min: 0, max: 1.6, note: "How many leaves; 0 is a bare tree" },
  detail: { value: 1, min: 0.1, max: 2, note: "1 for a tree near the camera, 0.2 for a wood of hundreds with up to 12,000 triangles each" },
  ages: { value: 0, min: 0, max: 24, step: 1, note: "Younger shapes to keep for sprout(tree), which plays the growth; 8 is plenty" },
}
export const WOOD = { physics: { density: 650, friction: 0.6 } }

export const chance = (seed) => {
  let n = seed * 613 + 17
  const roll = () => rand(n++)
  return { roll, both: (k = 1) => (roll() * 2 - 1) * k, between: (a, b) => a + (b - a) * roll() }
}

let count = 0
export function grow(kind, { seed, height, detail, lush, ages, leaf, ...shape }) {
  const id = "tree-" + kind + "-" + ++count, card = lush > 0 && sprigs(kind), size = leaf.scale * Math.min(2.1, detail ** -0.45), rough = Math.sqrt(detail)
  livwerk.mesh.tree({
    id, seed, height, grow: ages, wind: true, roots: 6, rough: 0.0011 * height, tile: 1.1, ...shape,
    fine: Math.max(0.62, Math.min(1.6, rough)), thin: shape.thin / rough ** 1.3, points: Math.round(shape.points * (0.4 + 0.6 * Math.min(1, rough))),
    ...(card && { leaf: { rows: 1, fold: detail < 0.5 ? 0 : 0.14, droop: 0.14, round: 0.7, warm: 0.6, deep: 0.1, dark: [-0.2 * height, 0.35 * height], ...leaf, mat: card.mat, cells: card.cells, many: Math.round(leaf.many * detail * lush), scale: [size * 0.8, size * 1.2] } }),
  })
  return group(kind, [solid("tree", id)], { spots: { base: [0, 0, 0] } })
}

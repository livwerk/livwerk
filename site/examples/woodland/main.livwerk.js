import { crowd, cyl, look, params, rand, solid, sprout } from "livwerk"
import Birch from "@livwerk/trees/birch"
import Oak from "@livwerk/trees/oak"
import Pine from "@livwerk/trees/pine"

const { seed, lush, detail, growing } = params({
  seed: { value: 1, min: 1, max: 99, step: 1, note: "Grows other trees" },
  lush: { value: 1, min: 0, max: 1.4, note: "How many leaves" },
  detail: { value: 0.6, min: 0.2, max: 2, note: "Detail of the five trees in front" },
  growing: { value: false, note: "The trees in front start as saplings and grow up in 10 seconds" },
})
const turf = look({ color: "#6a7d3e", rough: 0.97, on: [{ noise: 2600, color: "#85804a", mix: 0.5 }, { noise: 240, color: "#50652f", mix: 0.5, bump: 6 }] })
const lawn = cyl("clearing", { radius: 19, height: 0.9, round: 0.35, mat: turf }).at([0, -0.9, 0])

const ages = growing ? 8 : 0, base = { by: "base" }
const front = [
  Oak({ seed, lush, detail, ages, height: 9.5 }).at([-5.5, 0, 1], base),
  Birch({ seed: seed + 1, lush, detail, ages, height: 11, stems: 3 }).at([6.5, 0, 2.5], base),
  Birch({ seed: seed + 2, lush, detail, ages, height: 8.5 }).at([10.5, 0, -1.5], base),
  Pine({ seed: seed + 3, lush, detail, ages, height: 14 }).at([1, 0, -5], base),
]
if (growing) front.forEach((tree) => sprout(tree, { for: 10 }))

const wood = [Pine, Oak, Birch, Pine].map((Tree, i) => Tree({ seed: seed + 10 + i, lush, detail: 0.2 }).named("far tree " + (i + 1)))
crowd("wood", wood, Array.from({ length: 22 }, (_, i) => {
  const turn = 2.05 + (i / 21) * 2.2 + 0.1 * (rand(i) - 0.5), far = 11.5 + 5.5 * rand(i + 40)
  return { at: [Math.sin(turn) * far, 0, Math.cos(turn) * far], spin: 360 * rand(i + 80), scale: 0.75 + 0.35 * rand(i + 120), kind: i % 4 }
}))

const tuft = (name, color, many, tall) => {
  const pos = [], tris = []
  for (let i = 0; i < many; i++) {
    const a = i * 2.4, r = 0.05 * Math.sqrt(i), lean = 0.22 * tall * (0.4 + rand(i + many)), h = tall * (0.6 + 0.5 * rand(i * 3)), [x, z, u, v] = [Math.sin(a) * r, Math.cos(a) * r, Math.cos(a) * 0.006, -Math.sin(a) * 0.006], n = pos.length
    const on = (t) => [x + Math.sin(a) * lean * t * t, h * t, z + Math.cos(a) * lean * t * t]
    for (const t of [0, 0.5]) for (const s of [-1, 1]) pos.push([on(t)[0] + s * u, on(t)[1], on(t)[2] + s * v])
    pos.push(on(1))
    tris.push([n, n + 1, n + 3], [n, n + 3, n + 2], [n + 2, n + 3, n + 4])
  }
  return solid(name, { pos, tris, mat: look({ color, rough: 0.85, soft: 0.5, two_sided: true, each: { color: 0.15 } }) })
}
crowd("grass", [[tuft("grass", "#7f9443", 16, 0.24), 3], [tuft("tall grass", "#a09a56", 11, 0.42), 1]], { on: lawn.top, count: 7800, scale: [0.5, 1.2], turn: "any", lean: 4, sink: 0.015, area: Array.from({ length: 40 }, (_, i) => [18.2 * Math.sin(i * 0.157), 18.2 * Math.cos(i * 0.157)]), clump: 0.5, seed: 5 })

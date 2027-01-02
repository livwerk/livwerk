import { cosd, group, limb, livwerk, look, mat, mm, rand, sind, solid } from "livwerk"
import { flat } from "./flat.js"
import { stone } from "./skins.js"

export const part = {
  name: "Garden pond",
  provide: "garden.pond",
  note: "Water, bed, a rim of boulders, lily pads and carp. The water lies at height 0; cut the ground with shore()",
  params: {
    size: { value: 3.4, min: 1, max: 12, unit: "m", note: "Length from left to right" },
    depth: { value: 0.45, min: 0.15, max: 1.5, unit: "m" },
    seed: { value: 1, min: 1, max: 999, step: 1 },
    pads: { value: 9, min: 0, max: 40, step: 1 },
    carp: { value: 4, min: 0, max: 12, step: 1 },
    moss: { value: 0.5, min: 0, max: 1 },
  },
  physics: { density: 1000 },
}

export const shore = ({ size = 3.4, seed = 1, grow = 0 } = {}) => Array.from({ length: 64 }, (_, i) => {
  const a = (i / 64) * 360, k = 1 + 0.13 * sind(2 * a + seed * 47) + 0.07 * sind(3 * a + seed * 91) + 0.03 * sind(5 * a + seed * 17)
  return [(size / 2 + grow) * k * sind(a), (size * 0.33 + grow) * k * cosd(a)]
})

const at = (size, seed, turn, k) => { const l = shore({ size, seed }), [x, z] = l[((Math.round((turn / 360) * 64) % 64) + 64) % 64]; return [x * k, z * k] }

export const koi = (name, long, seed = 1) => {
  const body = limb("body", { path: [[0, 0, long * 0.46], [0, long * 0.012, long * 0.34], [0, 0, long * 0.1], [0, 0, -long * 0.2], [0, 0, -long * 0.38]], radius: [0.022, 0.07, 0.088, 0.052, 0.018].map((r) => r * long), mat: look({ name: "carp " + seed, color: "#f1ebe0", rough: 0.25, coat: 0.6, on: [{ noise: [long * 260, long * 420], color: seed % 3 ? "#d8431c" : "#1f2024", mix: 0.97, amount: 0.34 + 0.16 * rand(seed), seed }] }) })
  const fin = look({ name: "carp fin", color: "#f3d9c6", rough: 0.4, soft: 0.7, two_sided: true }), leaf = (id, pts, y) => flat(id, pts.map((p) => p.map((v) => v * long)), y, { depth: long * 0.006, round: 0, mat: fin })
  const tail = leaf("tail", [[0, -0.36], [-0.05, -0.43], [-0.13, -0.6], [-0.03, -0.53], [0, -0.51], [0.03, -0.53], [0.13, -0.6], [0.05, -0.43]], 0)
  const sides = [1, -1].map((s) => leaf("fin", [[s * 0.06, 0.24], [s * 0.17, 0.2], [s * 0.2, 0.13], [s * 0.08, 0.16]], -long * 0.02))
  return group(name, [body, tail, ...sides])
}

let count = 0
export default ({ size, depth, seed, pads, carp, moss }) => {
  const id = ++count, line = shore({ size, seed, grow: 0.05 }), pos = [], tris = [], rows = [[1, mm(30)], [0.97, -depth * 0.3], [0.86, -depth * 0.72], [0.6, -depth * 0.95], [0.25, -depth]]
  for (const [k, y] of rows) for (const [i, [x, z]] of line.entries()) pos.push([x * k, y + (y < -0.1 ? depth * 0.1 * (rand(i * 7 + Math.round(k * 100)) - 0.5) : 0), z * k])
  const mid = pos.push([0, -depth, 0]) - 1
  for (let j = 0; j + 1 < rows.length; j++) for (let i = 0; i < 64; i++) { const a = j * 64 + i, b = j * 64 + ((i + 1) % 64); tris.push([a, b + 64, b], [a, a + 64, b + 64]) }
  for (let i = 0; i < 64; i++) tris.push([4 * 64 + i, mid, 4 * 64 + ((i + 1) % 64)])
  const bed = solid("bed", { pos, tris, mat: look({ name: "pond bed", color: "#4c4a3c", rough: 1, two_sided: true, on: [{ noise: [40, 70], color: "#6d6a55", mix: 0.6, bump: 5 }, { noise: [12, 16], color: "#2f3022", mix: 0.5 }] }) })
  const wet = flat("water", shore({ size, seed, grow: 0.02 }), 0, { depth: depth * 1.02, round: 0, mat: mat.water({ clarity: 1.6 }) })
  const shapes = [1, 2, 3, 4].map((k) => { const name = "pond-rock-" + id + "-" + k; livwerk.stone.rock({ id: name, size: [0.34, 0.24, 0.28], seed: seed * 10 + k, mat: stone("#7f7d75", moss).mat }); livwerk.uv.box({ id: name, into: "uv" }); return solid("boulder", name) })
  const far = Math.PI * size * 0.84, many = Math.round(far / 0.27), rim = Array.from({ length: many }, (_, i) => {
    const turn = (i / many) * 360, [x, z] = at(size, seed, turn, 1 + 0.1 / size), s = 0.75 + 0.6 * rand(seed * 31 + i)
    return (i < 4 ? shapes[i] : shapes[i % 4].clone()).named("boulder " + (i + 1)).grow(s).at([x, -0.1 * s, z], { spin: 360 * rand(i * 5 + seed), float: true, through: true })
  })
  const green = look({ name: "lily pad", color: "#4f7a3a", rough: 0.35, coat: 0.25, on: { noise: [14, 20], color: "#7a9a4a", mix: 0.4 } }), disc = (r) => Array.from({ length: 25 }, (_, i) => { const a = 14 + (332 * i) / 24; return [r * sind(a), r * cosd(a)] }).concat([[0, r * 0.1]])
  const lilies = Array.from({ length: pads }, (_, i) => { const r = 0.07 + 0.06 * rand(seed + i * 3), turn = 60 * Math.floor(i / 4) + 150 * rand(i + 9) * 0.35 + 200, [x, z] = at(size, seed, turn, 0.5 + 0.3 * rand(i * 13 + seed)); const a = 360 * rand(i * 17); return flat("lily pad", disc(r).map(([u, v]) => [x + u * cosd(a) + v * sind(a), z - u * sind(a) + v * cosd(a)]), mm(4), { key: i + 1, depth: mm(3), round: mm(1), mat: green }) })
  const fish = Array.from({ length: carp }, (_, i) => { const [x, z] = at(size, seed, 97 * i + 40, 0.25 + 0.3 * rand(i * 11 + seed)); return koi("carp " + (i + 1), 0.3 + 0.14 * rand(i + seed), i + seed).center([x, -depth * (0.22 + 0.16 * rand(i * 3)), z], { spin: 97 * i + 120, float: true, through: true }) })
  return group("pond", [bed, wet, ...rim, ...lilies, ...fish])
}

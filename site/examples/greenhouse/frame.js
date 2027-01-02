import { box, cyl, group, look, rand, solid, tube } from "livwerk"

export const HALF = 4, LONG = 6.5, EAVES = 2.9, BASE = 0.62, RIDGE = 5.9, BAY = 1.3
const iron = look({ name: "painted iron", color: "#3d5d54", rough: 0.55, size: 512, on: [{ noise: [60, 180], color: "#5d7a6d", mix: 0.35 }, { noise: [9, 14], color: "#7a4a2c", mix: 0.16, rough: 0.9 }] })
const brick = look({ name: "brick", color: "#8f4f3a", rough: 0.92, on: [{ grid: [215, 72], shift: 0.5, gap: 10, color: "#a59a8a", bump: 5 }, { noise: [180, 90], color: "#6e3a2b", mix: 0.45 }] })
const stone = look({ name: "cap stone", color: "#9c968a", rough: 0.9, on: { noise: 140, color: "#7f7a6e", mix: 0.5, bump: 3 } })
export const glass = look({ name: "glass", color: "#dfece6", rough: 0.06, alpha: 0.16, two_sided: true })

const sub = (a, b) => a.map((v, i) => v - b[i]), cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], unit = (a) => { const l = Math.hypot(...a); return a.map((v) => v / l) }
const along = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t)

export const bars = (name, list, wide, deep, mat = iron) => {
  const pos = [], tris = []
  for (const [a, b, out] of list) {
    const way = unit(sub(b, a)), side = unit(cross(out, way)), n = pos.length
    for (const end of [a, b]) for (const [s, d] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) pos.push(end.map((v, i) => v + side[i] * s * wide / 2 + out[i] * d * deep / 2))
    for (let k = 0; k < 4; k++) { const l = (k + 1) % 4; tris.push([n + k, n + l, n + 4 + l], [n + k, n + 4 + l, n + 4 + k]) }
    tris.push([n, n + 2, n + 1], [n, n + 3, n + 2], [n + 4, n + 5, n + 6], [n + 4, n + 6, n + 7])
  }
  return solid(name, { pos, tris, mat, float: true })
}

const panes = (name, quads, seed) => {
  const pos = [], tris = []
  for (const [k, q] of quads.entries()) {
    const out = unit(cross(sub(q[2], q[0]), sub(q[3], q[1]))), n = pos.length
    q.forEach((p, i) => pos.push(p.map((v, d) => v + out[d] * 0.006 * (rand(seed + k * 7 + i) - 0.5))))
    for (let i = 1; i < q.length - 1; i++) tris.push([n, n + i, n + i + 1])
  }
  return solid(name, { pos, tris, mat: glass, float: true })
}

const X = [1, 0, 0], slope = unit([RIDGE - EAVES, HALF, 0]), roofAt = (s, x, z) => [s * x, RIDGE - (RIDGE - EAVES) * x / HALF, z]
const many = Math.round(2 * LONG / BAY), bays = Array.from({ length: many + 1 }, (_, i) => -LONG + i * BAY), fine = Array.from({ length: many * 3 + 1 }, (_, i) => -LONG + i * BAY / 3)
const rise = (x) => RIDGE - (RIDGE - EAVES) * Math.abs(x) / HALF

export const shell = ({ open = 0.35, door = 1.7, tall = 2.35 }) => {
  const sides = [-1, 1].flatMap((s) => {
    const out = [s, 0, 0], lean = [s * slope[0], slope[1], 0], vent = 0.9
    const wall = fine.slice(1).flatMap((z, i) => [[BASE + 0.08, 1.72], [1.72, EAVES]].map(([a, b]) => [[s * HALF, a, fine[i]], [s * HALF, a, z], [s * HALF, b, z], [s * HALF, b, fine[i]]]))
    const roof = fine.slice(1).flatMap((z, i) => [[vent, 2], [2, 3], [3, HALF + 0.12]].map(([a, b]) => [roofAt(s, a, fine[i]), roofAt(s, a, z), roofAt(s, b, z), roofAt(s, b, fine[i])]))
    return [
      panes("glass wall", wall, 3 + s), panes("glass roof", roof, 11 + s),
      bars("glazing bars", [...fine.map((z) => [[s * HALF, BASE, z], [s * HALF, EAVES, z], out]), ...fine.map((z) => [roofAt(s, 0.1, z), roofAt(s, HALF + 0.12, z), lean])], 0.022, 0.04),
      bars("rails", [[[s * HALF, 1.72, -LONG], [s * HALF, 1.72, LONG], out], [roofAt(s, 2, -LONG), roofAt(s, 2, LONG), lean], [roofAt(s, 3, -LONG), roofAt(s, 3, LONG), lean], [roofAt(s, vent, -LONG), roofAt(s, vent, LONG), lean]], 0.035, 0.05),
      bars("gutter", [[[s * (HALF + 0.1), EAVES - 0.02, -LONG - 0.06], [s * (HALF + 0.1), EAVES - 0.02, LONG + 0.06], out]], 0.11, 0.14),
      bars("posts", bays.map((z) => [[s * HALF, BASE, z], [s * HALF, EAVES, z], out]), 0.07, 0.09), bars("rafters", bays.map((z) => [roofAt(s, 0, z), roofAt(s, HALF, z), lean]), 0.055, 0.11),
    ]
  })
  const ends = [-1, 1].flatMap((s) => {
    const z = s * LONG, out = [0, 0, s], gap = s > 0 ? door / 2 : 0, cols = Array.from({ length: 13 }, (_, i) => -HALF + i * HALF / 6)
    const quads = cols.slice(1).flatMap((x, i) => {
      const a = cols[i], mid = Math.abs((a + x) / 2) < gap, low = mid ? tall : BASE + 0.08
      return [[low, Math.max(low, 1.72)], [Math.max(low, 1.72), EAVES]].filter(([p, q]) => q > p + 0.01).map(([p, q]) => [[a, p, z], [x, p, z], [x, q, z], [a, q, z]]).concat([[[a, EAVES, z], [x, EAVES, z], [x, rise(x), z], [a, rise(a), z]]])
    })
    const rays = Array.from({ length: 9 }, (_, i) => { const t = (i + 1) * Math.PI / 10, c = Math.cos(t), n = Math.sin(t), far = (RIDGE - EAVES) / (n + Math.abs(c) * (RIDGE - EAVES) / HALF); return [[1.05 * c, EAVES + 1.05 * n, z], [far * c, EAVES + far * n, z], out] })
    return [
      panes("glass end", quads, 21 + s),
      bars("end bars", [...cols.map((x) => [[x, Math.abs(x) < gap - 0.01 ? tall : BASE, z], [x, EAVES, z], out]), ...rays], 0.026, 0.045),
      bars("end rails", [[[-HALF, EAVES, z], [HALF, EAVES, z], out], [[-HALF, 1.72, z], [-gap, 1.72, z], out], [[gap, 1.72, z], [HALF, 1.72, z], out], [[-HALF, EAVES, z], [0, RIDGE, z], out], [[0, RIDGE, z], [HALF, EAVES, z], out]], 0.06, 0.09),
      tube("fan", { path: Array.from({ length: 17 }, (_, i) => [1.05 * Math.cos(i * Math.PI / 16), EAVES + 1.05 * Math.sin(i * Math.PI / 16), z]), radius: 0.02, mat: iron }),
    ]
  })
  const arches = bays.slice(1, -1).filter((_, i) => i % 2 === 0).flatMap((z) => [-1, 1].map((s) => tube("arch", { path: [[s * (HALF - 0.05), 2.1, z], [s * (HALF - 0.3), 2.85, z], [s * (HALF - 0.95), 3.38, z], [s * 2, 4.05, z]], radius: 0.022, mat: iron })))
  const ties = bars("ties", bays.slice(1, -1).filter((_, i) => i % 2 === 0).map((z) => [[-2.75, 3.68, z], [2.75, 3.68, z], [0, 1, 0]]), 0.02, 0.02)
  const crest = bars("ridge", [[[0, RIDGE, -LONG], [0, RIDGE, LONG], [0, 1, 0]]], 0.1, 0.16)
  const vents = bays.slice(1).flatMap((z, i) => [-1, 1].map((s) => {
    const a = bays[i] + 0.05, b = z - 0.05, lift = i % 3 === 1 ? open : 0, hang = (x) => { const p = roofAt(s, x, 0), d = (x - 0.08) * lift; return [p[0] + s * slope[0] * d, p[1] + slope[1] * d + 0.03] }
    const [p, q] = [hang(0.08), hang(0.9)], lean = [s * slope[0], slope[1], 0], at = (e, zz) => [e[0], e[1], zz]
    return group("roof vent", [panes("glass vent", [[at(p, a), at(p, b), at(q, b), at(q, a)]], 40 + i), bars("vent frame", [[at(p, a), at(q, a), lean], [at(p, b), at(q, b), lean], [at(p, a), at(p, b), lean], [at(q, a), at(q, b), lean]], 0.03, 0.04)], { float: true })
  }))
  const plinth = [
    ...[-1, 1].map((s) => box("brick wall", { size: [0.24, BASE - 0.06, 2 * LONG + 0.24], round: 0, mat: brick }).at([s * HALF, 0, 0])), box("brick wall", { size: [2 * HALF - 0.24, BASE - 0.06, 0.24], round: 0, mat: brick }).at([0, 0, -LONG]),
    ...[-1, 1].map((s) => box("brick wall", { size: [HALF - door / 2 - 0.14, BASE - 0.06, 0.24], round: 0, mat: brick }).at([s * (HALF + door / 2 - 0.1) / 2, 0, LONG])),
    ...[-1, 1].map((s) => box("cap", { size: [0.32, 0.07, 2 * LONG + 0.32], round: 0.012, mat: stone }).at([s * HALF, BASE - 0.06, 0])), box("cap", { size: [2 * HALF - 0.32, 0.07, 0.32], round: 0.012, mat: stone }).at([0, BASE - 0.06, -LONG]),
    ...[-1, 1].map((s) => box("cap", { size: [HALF - door / 2 - 0.16, 0.07, 0.32], round: 0.012, mat: stone }).at([s * (HALF + door / 2 - 0.16) / 2, BASE - 0.06, LONG])),
  ]
  const leaf = (s) => {
    const w = door / 2 - 0.02, x = s * (w / 2 + 0.005), y = (v) => 0.03 + v, out = [0, 0, 1], z = LONG, quads = [0, 1].flatMap((i) => [[0.62, 1.2], [1.2, 1.78], [1.78, tall - 0.1]].map(([a, b]) => { const l = x - w / 2 + 0.06 + i * (w / 2 - 0.06), r = l + w / 2 - 0.06; return [[l, y(a), z], [r, y(a), z], [r, y(b), z], [l, y(b), z]] }))
    return group(s > 0 ? "left door" : "right door", [
      bars("stiles", [[[x - w / 2 + 0.03, y(0), z], [x - w / 2 + 0.03, tall, z], out], [[x + w / 2 - 0.03, y(0), z], [x + w / 2 - 0.03, tall, z], out], ...[0.03, 0.59, tall - 0.06].map((v) => [[x - w / 2, y(v), z], [x + w / 2, y(v), z], out]), ...[1.2, 1.78].map((v) => [[x - w / 2, y(v), z], [x + w / 2, y(v), z], out])], 0.06, 0.05),
      bars("door bar", [[[x, y(0.6), z], [x, tall - 0.06, z], out]], 0.025, 0.04), box("kick plate", { size: [w - 0.1, 0.52, 0.02], round: 0, mat: iron }).center([x, y(0.31), z]), panes("glass door", quads, 60 + s),
      cyl("knob", { radius: 0.024, height: 0.05, mat: look({ color: "#b58a46", metal: 1, rough: 0.32 }) }).lay("front").center([x - s * (w / 2 - 0.05), 1.05, z + 0.05]),
    ], { float: true }).hinge(s > 0 ? "left" : "right", [0, 100])
  }
  const jambs = bars("door frame", [[[-door / 2 - 0.03, 0, LONG], [-door / 2 - 0.03, tall + 0.03, LONG], [0, 0, 1]], [[door / 2 + 0.03, 0, LONG], [door / 2 + 0.03, tall + 0.03, LONG], [0, 0, 1]], [[-door / 2 - 0.06, tall + 0.03, LONG], [door / 2 + 0.06, tall + 0.03, LONG], [0, 0, 1]]], 0.08, 0.11)
  const finials = [-1, 1].map((s) => group("finial", [cyl("spike", { radius: 0.028, top: 0.004, height: 0.6, mat: iron }).at([0, 0, 0]), cyl("collar", { radius: 0.05, height: 0.05, round: 0.015, mat: iron }).at([0, 0.1, 0])]).at([0, RIDGE + 0.06, s * LONG], { float: true }))
  return { pieces: [...plinth, ...sides, ...ends, ...arches, ties, crest, ...vents, jambs, ...finials], doors: [leaf(1), leaf(-1)] }
}

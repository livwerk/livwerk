import { box, cosd, cyl, look, rand, rod, sind, solid, tube } from "livwerk"

const gray = look({ color: "#8d8474", rough: 0.9, on: { grid: [180, 4000], gap: 8, color: "#4f4639", bump: 4 } })
const bark = look({ color: "#6a5340", rough: 0.97, on: { noise: [40, 260], bump: 8, mix: 0.5, color: "#3e2f24" } }), cut = look({ color: "#c9a673", rough: 0.85 })
const tar = look({ color: "#3a332c", rough: 0.85 }), cord = look({ color: "#cfc6b2", rough: 0.9 }), iron = look({ color: "#2a2b2c", rough: 0.55, metal: 0.6 })

export const woodpile = () => {
  const round = { pos: [], tris: [] }, ends = { pos: [], tris: [] }, SIDES = 9
  for (let row = 0; row < 7; row++) for (let i = 0; i < 15 - (row % 2); i++) {
    const r = 0.066 + 0.016 * rand(row * 20 + i), x = -1.12 + (i + (row % 2) * 0.5) * 0.16, y = 0.1 + row * 0.135, out = 0.03 * rand(i + row * 31), turn = 40 * rand(i * 7 + row)
    const ring = (z, k) => Array.from({ length: SIDES }, (_, n) => [x + k * r * cosd(turn + n * 360 / SIDES), y + k * r * sind(turn + n * 360 / SIDES), z]), n = round.pos.length, m = ends.pos.length
    round.pos.push(...ring(-0.24 + out, 1), ...ring(0.24 + out, 1))
    ends.pos.push(...ring(0.241 + out, 1), ...ring(-0.241 + out, 1))
    for (let k = 0; k < SIDES; k++) {
      const l = (k + 1) % SIDES
      round.tris.push([n + k, n + l, n + SIDES + l], [n + k, n + SIDES + l, n + SIDES + k])
      if (k > 0 && k < SIDES - 1) ends.tris.push([m, m + k, m + k + 1], [m + SIDES, m + SIDES + k + 1, m + SIDES + k])
    }
  }
  return [
    solid("logs", { ...round, mat: bark }), solid("cut ends", { ...ends, mat: cut }),
    ...[-1.3, 1.3].flatMap((x) => [-0.26, 0.26].map((z) => box("post", { size: [0.08, 1.5 + (z < 0 ? -0.18 : 0), 0.08], round: 0, mat: gray }).at([x, -0.1, z]))),
    solid("cover", { pos: [[-1.5, 1.24, -0.46], [1.5, 1.24, -0.46], [1.5, 1.48, 0.5], [-1.5, 1.48, 0.5], [-1.5, 1.28, -0.46], [1.5, 1.28, -0.46], [1.5, 1.52, 0.5], [-1.5, 1.52, 0.5]], tris: [[0, 1, 2], [0, 2, 3], [4, 6, 5], [4, 7, 6], [0, 5, 1], [0, 4, 5], [3, 2, 6], [3, 6, 7], [0, 3, 7], [0, 7, 4], [1, 5, 6], [1, 6, 2]], mat: gray }),
    cyl("block", { radius: 0.24, height: 0.5, mat: bark }).at([1.9, -0.05, 0.5]), cyl("face", { radius: 0.23, height: 0.01, mat: cut }).at([1.9, 0.45, 0.5]),
  ]
}

const sheet = (name, x, w, h, color, seed) => {
  const pos = [], tris = [], nx = 14, ny = 6
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) {
    const u = i / nx, v = j / ny
    pos.push([x + (u - 0.5) * w, 1.86 - 0.05 * Math.sin(u * Math.PI) - v * h, v * (0.07 * Math.sin(u * 15 + seed) + 0.16 * v)])
  }
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    const a = j * (nx + 1) + i
    tris.push([a, a + nx + 1, a + 1], [a + 1, a + nx + 1, a + nx + 2])
  }
  return solid(name, { pos, tris, mat: look({ color, rough: 0.95, two_sided: true }) })
}
export const washing = () => [
  ...[-2.9, 2.9].flatMap((x) => [rod("post", { radius: 0.045, height: 2.3, mat: gray }).at([x, -0.3, 0]), box("arm", { size: [0.06, 0.06, 0.9], round: 0, mat: gray }).center([x, 1.9, 0])]),
  ...[-0.36, 0, 0.36].map((z) => tube("line", { path: [[-2.9, 1.92, z], [-1.4, 1.84, z], [0, 1.81, z], [1.4, 1.84, z], [2.9, 1.92, z]], radius: 0.006, mat: cord })),
  sheet("sheet", -1.5, 1.6, 1.15, "#e7e4da", 1), sheet("towel", 0.05, 0.75, 0.9, "#8fa9b5", 2.3), sheet("blanket", 1.35, 1.3, 1.05, "#b45a45", 4),
]

export const pier = () => [
  box("deck", { size: [2.1, 0.07, 24], round: 0, mat: gray }).at([0, -0.07, 12]),
  ...Array.from({ length: 7 }, (_, i) => i * 3.8 + 0.6).flatMap((z, i) => [
    ...[-0.95, 0.95].map((x) => cyl("pile", { radius: 0.13, height: 6.6, mat: tar }).at([x * 1.05, i % 2 ? -6 : -6.3, z])),
    box("beam", { size: [2.3, 0.16, 0.14], round: 0, mat: tar }).at([0, -0.24, z]),
  ]),
  rod("lamp post", { radius: 0.05, height: 2.9, mat: iron }).at([-0.9, 0, 23.4]), box("lantern", { size: [0.2, 0.28, 0.2], round: 0.02, mat: look({ color: "#ffe0ac", glow: { color: "#ffbd70", power: 1.6 } }) }).at([-0.9, 2.9, 23.4]),
  cyl("hat", { radius: 0.19, top: 0.03, height: 0.13, mat: iron }).at([-0.9, 3.18, 23.4]),
  ...[6, 13, 20].map((z) => cyl("bollard", { radius: 0.08, height: 0.38, mat: iron }).at([0.85, 0, z])),
]

export const rowboat = (color) => () => {
  const long = 4.4, n = 14, m = 8, pos = [], tris = []
  const rib = (k, out) => {
    const t = k / n, s = t * 2 - 1, wide = 0.78 * (1 - Math.abs(s) ** 2.6) + (s < 0 ? 0.3 * (1 - Math.abs(s) ** 9) * -s : 0) + 0.02, rise = 0.5 + 0.22 * s * s, keel = 0.3 * Math.max(0, s) ** 5
    for (let i = 0; i <= m; i++) {
      const a = (i / m) * 180, c = cosd(a), q = sind(a) ** 0.7
      pos.push([(wide - out) * Math.sign(c) * Math.abs(c) ** 0.75, rise - (rise - keel - out) * q - out * 0.2, s * (long / 2 - out)])
    }
  }
  const skin = (from, flip) => {
    for (let k = 0; k < n; k++) for (let i = 0; i < m; i++) {
      const a = from + k * (m + 1) + i, b = a + m + 1
      tris.push(...(flip ? [[a, b, a + 1], [a + 1, b, b + 1]] : [[a, a + 1, b], [a + 1, b + 1, b]]))
    }
  }
  for (let k = 0; k <= n; k++) rib(k, 0)
  for (let k = 0; k <= n; k++) rib(k, 0.035)
  skin(0, false)
  skin((n + 1) * (m + 1), true)
  const half = (n + 1) * (m + 1)
  for (let k = 0; k < n; k++) for (const i of [0, m]) {
    const a = k * (m + 1) + i, b = a + m + 1
    tris.push([a, b, half + a], [b, half + b, half + a])
  }
  return [
    solid("hull", { pos, tris, mat: look({ color, rough: 0.55, two_sided: true }) }),
    ...[-1.1, 0.15, 1.2].map((z, i) => box("bench", { size: [[1.35, 1.5, 1.1][i], 0.04, 0.26], round: 0, mat: gray }).at([0, 0.34, z])),
    ...[-1, 1].map((s) => tube("oar", { path: [[s * 0.35, 0.44, -1.5], [s * 0.5, 0.47, 1.5]], radius: 0.022, mat: gray })),
    ...[-1, 1].map((s) => box("blade", { size: [0.13, 0.02, 0.5], round: 0, mat: gray }).center([s * 0.515, 0.475, 1.7])),
  ]
}

const flat = (name, many, wide, one, mat) => {
  const pos = [], tris = []
  for (let i = 0; i < many; i++) {
    const r = wide * Math.sqrt(rand(i * 3 + 1)), a = 360 * rand(i * 7 + 2), at = [sind(a) * r, 0.012 + 0.02 * rand(i), cosd(a) * r], n = pos.length
    for (const p of one(i)) pos.push([p[0] + at[0], p[1] + at[1], p[2] + at[2]])
    tris.push([n, n + 1, n + 2], [n, n + 2, n + 3])
  }
  return solid(name, { pos, tris, mat })
}
export const litter = () => {
  const leaf = (size, seed) => (i) => {
    const s = size * (0.7 + 0.6 * rand(i + seed)), t = 360 * rand(i * 5 + seed), lift = 0.35 * s * rand(i * 9 + seed), at = (u, v, y) => [cosd(t) * u * s + sind(t) * v * s, y, -sind(t) * u * s + cosd(t) * v * s]
    return [at(0, -0.5, 0), at(0.32, 0.05, lift), at(0, 0.5, lift * 0.4), at(-0.32, 0.05, lift)]
  }
  const twig = (i) => { const l = 0.12 + 0.2 * rand(i), t = 360 * rand(i + 77), at = (u, v) => [cosd(t) * u + sind(t) * v, 0.006, -sind(t) * u + cosd(t) * v]; return [at(-0.004, -l), at(0.004, -l), at(0.003, l), at(-0.003, l)] }
  const dry = (color) => look({ color, rough: 0.9, two_sided: true })
  return [flat("brown leaves", 70, 1.15, leaf(0.075, 1), dry("#7b5a34")), flat("yellow leaves", 38, 1.2, leaf(0.065, 40), dry("#b08a3c")), flat("twigs", 16, 1.1, twig, dry("#57452f"))]
}

export const gravel = () => {
  const pos = [], tris = [], ring = [[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]]
  for (let i = 0; i < 46; i++) {
    const r = 1.1 * Math.sqrt(rand(i * 3 + 5)), a = 360 * rand(i * 7 + 9), s = 0.018 + 0.05 * rand(i * 11) ** 3, t = 360 * rand(i + 3), n = pos.length, x = sind(a) * r, z = cosd(a) * r
    for (const [u, , v] of ring) pos.push([x + (cosd(t) * u + sind(t) * v) * s, 0, z + (cosd(t) * v - sind(t) * u) * s * 0.75])
    for (const [u, , v] of ring) pos.push([x + (cosd(t) * u + sind(t) * v) * s * 0.66, s * 0.7, z + (cosd(t) * v - sind(t) * u) * s * 0.5])
    for (let k = 0; k < 4; k++) tris.push([n + k, n + (k + 1) % 4, n + 4 + k], [n + (k + 1) % 4, n + 4 + (k + 1) % 4, n + 4 + k])
    tris.push([n + 4, n + 5, n + 6], [n + 4, n + 6, n + 7])
  }
  return solid("gravel", { pos, tris, mat: look({ color: "#8c877c", rough: 0.95, two_sided: true }) })
}

export const flowers = (color, seed) => () => {
  const stem = [[], []], head = [[], []]
  for (let i = 0; i < 26; i++) {
    const r = 0.75 * Math.sqrt(rand(seed + i * 3)), a = 360 * rand(seed + i * 7), h = 0.24 + 0.2 * rand(seed + i), x = sind(a) * r, z = cosd(a) * r, n = stem[0].length
    stem[0].push([x - 0.004, 0, z], [x + 0.004, 0, z], [x + 0.02, h, z + 0.02])
    stem[1].push([n, n + 1, n + 2])
    const m = head[0].length, s = 0.013 + 0.007 * rand(seed + i * 5)
    for (let k = 0; k < 5; k++) head[0].push([x + 0.02 + sind(k * 72) * s, h + 0.006, z + 0.02 + cosd(k * 72) * s])
    head[0].push([x + 0.02, h - 0.004, z + 0.02])
    for (let k = 0; k < 5; k++) head[1].push([m + k, m + (k + 1) % 5, m + 5])
  }
  return [solid("stems", { pos: stem[0], tris: stem[1], mat: look({ color: "#55702f", rough: 0.9, two_sided: true }) }), solid("petals", { pos: head[0], tris: head[1], mat: look({ color, rough: 0.8, two_sided: true }) })]
}

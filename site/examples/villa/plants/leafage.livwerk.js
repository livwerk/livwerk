import { livwerk } from "livwerk"
import { add, cross, dice, dot, mix, mul, noise, smooth, sub, unit } from "../lib/mesh.livwerk.js"

const { sin, cos, exp, abs, PI, min, max, floor, round } = Math
const UP = [0, 1, 0]
const wave = (x, y, z) => noise(x, y, z) * 2 - 1

export const curve = (pts, per = 8) => {
  const out = []
  for (let i = 0; i + 1 < pts.length; i++) {
    const a = pts[max(0, i - 1)], b = pts[i], c = pts[i + 1], d = pts[min(pts.length - 1, i + 2)]
    for (let k = 0; k < per; k++) { const t = k / per, t2 = t * t, t3 = t2 * t; out.push([0, 1, 2].map((q) => 0.5 * (2 * b[q] + (c[q] - a[q]) * t + (2 * a[q] - 5 * b[q] + 4 * c[q] - d[q]) * t2 + (3 * b[q] - a[q] - 3 * c[q] + d[q]) * t3))) }
  }
  return [...out, pts[pts.length - 1]]
}

export const clay = () => {
  const m = { pos: [], uv: [], color: [], tris: [] }
  m.put = (p, uv, c) => { m.pos.push(p); m.uv.push(uv); m.color.push([...c.slice(0, 3).map((x) => round(255 * min(1, max(0, x)))), 255]); return m.pos.length - 1 }
  return m
}
export const send = (id, m, mat, crease = 75) => { livwerk.mesh.raw({ id, pos: m.pos, tris: m.tris.flat(), uv: m.uv, color: m.color, mat, crease }); return id }

const leafSkin = (id, seed, mat, top, vein) => {
  const m = clay(), W = 40, H = 120, r = dice(seed), pairs = 11 + floor(3 * r()), slip = 0.12 * r(), at = (i, j) => j * (W + 1) + i
  for (let j = 0; j <= H; j++) for (let i = 0; i <= W; i++) {
    const s = (i / W) * 2 - 1, t = j / H, run = (t - 0.2 * abs(s) ** 1.25) * pairs + (s < 0 ? slip : 0) * pairs * 0.3, off = abs(run - round(run)), rib = exp(-((s / 0.045) ** 2)), fine = exp(-((off / 0.07) ** 2)) * (1 - abs(s) ** 4) * smooth(0, 0.08, t), web = wave(s * 16, t * 60, seed) * 0.5 + wave(s * 34, t * 130, seed + 3) * 0.5
    const age = 0.5 + 0.5 * wave(s * 1.7, t * 3, seed + 5), c = mix(mul(mix(top[0], top[1], age), 1 + 0.2 * web + 0.16 * smooth(0.1, 0.45, off)), vein, min(1, 0.72 * rib + 0.17 * fine))
    m.put([s * 0.25, t, 0.012 * smooth(0, 0.4, off) * (1 - abs(s) ** 3) - 0.016 * rib + 0.0025 * web], [0, 0], mix(c, [0.16, 0.19, 0.045], 0.45 * smooth(0.9, 1, abs(s))))
  }
  for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) m.tris.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)], [at(i, j), at(i + 1, j + 1), at(i, j + 1)])
  return send(id, m, mat, 180)
}

let cells
export const palmLeaf = () => cells ??= (() => {
  livwerk.mat.set({ name: "leafBase", color: "#ffffff", two_sided: true, set: { "surf.rough": 0.42 } })
  const ids = [0, 1, 2, 3].map((k) => leafSkin("leafSkin" + k, 11 + k * 7, "leafBase", [[0.03, 0.062, 0.017], [0.062, 0.102, 0.029]], [0.17, 0.225, 0.09]))
  const card = livwerk.bake.card({ into: "palmLeaf", size: [256, 512], maps: 1024, cols: 4, cells: ids.map((id) => ({ ids: [id], from: "front" })), cut: 0.05 })
  livwerk.mesh.delete({ ids })
  livwerk.mat.set({ name: "palmLeaf", set: { "surf.trans": 0.4, "surf.trans_color": "#8fb436" } })
  return card.cells.map(({ uv: [a, b, x, y] }) => { const e = 0.03 * (x - a), f = 0.02 * (y - b); return [a + e, b + f, x - e, y - f] })
})()

const turn = (v, axis, a) => add(add(mul(v, cos(a)), cross(axis, v), sin(a)), axis, dot(axis, v) * (1 - cos(a)))
const ROWS = 9, STEP = Array.from({ length: ROWS + 1 }, (_, i) => 1 - (1 - i / ROWS) ** 1.4), WIDE = STEP.map((t, i) => (i === ROWS ? 0 : max(0.05, sin(PI * t ** 1.28) ** 0.78 * (0.72 + 0.28 * smooth(0, 0.4, t)))))

const blade = (m, at, dir, face, { long, wide, droop, tone }, cell, r) => {
  const phase = 6 * r(), roll = 0.8 * (r() - 0.5), list = []
  let d = unit(dir), x = turn(unit(cross(d, face), [1, 0, 0]), d, roll), p = at
  for (let i = 0; i <= ROWS; i++) {
    const t = STEP[i], far = (STEP[i + 1] ?? 1) - t, n = cross(x, d), w = wide * WIDE[i] * 0.5, cup = 0.36 - 0.22 * t, lift = (s) => w * cup + 0.07 * wide * sin(phase + t * 7 + s) * smooth(0, 0.5, t)
    const put = (s) => m.put(s ? add(add(p, x, s * w * cos(cup)), n, lift(s * 1.3)) : p, [cell[0] + (cell[2] - cell[0]) * (0.5 + 0.5 * s * (WIDE[i] > 0.2 ? 1 : 0.6)), cell[3] - (cell[3] - cell[1]) * t], mul(tone, 0.92 + 0.12 * t))
    list.push(i === ROWS ? [put(0)] : [put(-1), put(0), put(1)])
    d = unit(turn(d, x, -droop * (0.35 + 1.3 * t) * far))
    p = add(p, d, long * far)
  }
  for (let i = 0; i < ROWS; i++) {
    const a = list[i], b = list[i + 1]
    if (b.length === 1) m.tris.push([a[0], a[1], b[0]], [a[1], a[2], b[0]])
    else m.tris.push([a[0], a[1], b[1]], [a[0], b[1], b[0]], [a[1], a[2], b[2]], [a[1], b[2], b[1]])
  }
}

export const stalk = (m, pts, rad, sides, tone, { tile = 0.3, bump = 0 } = {}) => {
  let was, run = 0, s = unit(cross(sub(pts[1], pts[0]), [0.13, 0.2, 1]), [1, 0, 0])
  pts.forEach((p, i) => {
    const d = unit(sub(pts[min(i + 1, pts.length - 1)], pts[max(0, i - 1)])), k = i / (pts.length - 1), w = rad(k)
    s = unit(sub(s, mul(d, dot(s, d))))
    const b = cross(d, s)
    if (i) run += Math.hypot(...sub(p, pts[i - 1]))
    const now = Array.from({ length: sides + 1 }, (_, q) => { const a = ((q % sides) / sides) * 2 * PI, o = add(mul(s, cos(a)), b, sin(a)), g = bump ? w * bump * wave(p[0] * 34 + o[0] * 2, p[1] * 13, p[2] * 34 + o[2] * 2) : 0; return m.put(add(p, o, w + g), [(q / sides) * max(1, round((2 * PI * w) / tile)), run / tile], tone(k)) })
    if (was) for (let q = 0; q < sides; q++) m.tris.push([was[q], was[q + 1], now[q + 1]], [was[q], now[q + 1], now[q]])
    was = now
  })
  const end = m.put(add(pts.at(-1), unit(sub(pts.at(-1), pts.at(-2))), rad(1) * 0.4), [0.5, run / tile], tone(1))
  for (let q = 0; q < sides; q++) m.tris.push([was[q], was[q + 1], end])
}

const palm = (green, stems, from, dir, long, size, r) => {
  const q = () => r() * 2 - 1, out = unit(dir), flat = unit([out[0], 0, out[2]], [1, 0, 0]), pts = curve([from, add(add(from, out, long * 0.4), UP, long * 0.05), add(add(from, out, long * 0.8), UP, long * (0.04 - 0.1 * r())), add(add(from, out, long), flat, long * 0.1)], 2)
  stalk(stems, pts, (t) => 0.0024 - 0.0009 * t, 5, () => [0.13, 0.19, 0.045])
  const tip = pts.at(-1), up = unit(add(add(UP, flat, 0.45 + 0.5 * q()), [0.45 * q(), 0, 0.45 * q()])), e1 = unit(sub(flat, mul(up, dot(flat, up)))), e2 = cross(up, e1), n = 5 + floor(2.6 * r()), sweep = 1.75 + 0.6 * r(), limp = 0.1 + 0.75 * r(), hue = 0.78 + 0.5 * r(), young = r() < 0.16, skins = palmLeaf()
  for (let i = 0; i < n; i++) {
    const a = (i / (n - 1) - 0.5) * 2 * sweep + 0.09 * q(), k = 1 - 0.42 * (abs(a) / sweep) ** 1.6, d = add(add(mul(e1, cos(a)), e2, sin(a)), up, 0.12 - 0.1 * k + 0.22 * q()), l = size * k * (0.92 + 0.16 * r())
    blade(green, add(tip, unit(d), 0.0008), d, up, { long: l, wide: l * (0.35 + 0.08 * r()), droop: limp + 0.55 * r(), tone: young ? [1.4 * hue, 1.25 * hue, 1.05 * hue] : [hue, hue, hue] }, skins[floor(4 * r())], r)
  }
}

export const shoot = (wood, green, stems, pts, w0, w1, tone, { from, gap, size, tip = 3 }, r) => {
  stalk(wood, pts, (t) => w0 + (w1 - w0) * t ** 0.8, 10, tone, { bump: 0.07 })
  const run = [0]
  for (let i = 1; i < pts.length; i++) run.push(run[i - 1] + Math.hypot(...sub(pts[i], pts[i - 1])))
  const all = run.at(-1), a0 = 6 * r()
  const put = (at, a, k) => {
    let i = 1
    while (i < pts.length - 1 && run[i] < at) i++
    const p = mix(pts[i - 1], pts[i], (at - run[i - 1]) / (run[i] - run[i - 1])), way = unit(sub(pts[i], pts[i - 1])), s = unit(cross(way, [0.3, 0.1, 1])), b = cross(way, s), out = add(mul(s, cos(a)), b, sin(a))
    palm(green, stems, p, add(add(mul(way, 0.3 + 1.1 * k), out), UP, 0.35), size * (1.35 - 0.75 * k) * (0.75 + 0.5 * r()), size * (1.08 - 0.34 * k) * (0.8 + 0.32 * r()), r)
  }
  let n = 0
  for (let at = from * all; at < all * 0.97; at += gap * (0.75 + 0.5 * r())) put(at, a0 + n++ * 2.4 + 0.5 * (r() - 0.5), 0.55 * (at / all) ** 2)
  for (let i = 0; i < tip; i++) put(all * 0.999, a0 + (n + i) * 2.4, 0.6 + (0.4 * i) / tip)
}

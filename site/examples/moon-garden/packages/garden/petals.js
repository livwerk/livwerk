import { animate, cosd, crowd, look, rand, sind, solid } from "livwerk"
import { petal } from "./blossom.js"

const model = (name, long) => {
  const pos = [], tris = petal(long, (p) => pos.push(p) - 1, (x, y, z) => [x, z + 0.0006, y - long / 2], () => [1, 1, 1]), faces = []
  for (let i = 0; i < tris.length; i += 3) faces.push(tris.slice(i, i + 3))
  return solid(name, { pos, tris: faces, mat: look({ name: "petal", color: "#f1bcc6", rough: 0.75, soft: 0.8, two_sided: true }), float: true })
}

export const lying = (name, { on, count = 400, long = 0.02, seed = 1, ...rule }) => crowd(name, model(name + " petal", long), { on, count, sink: 0, turn: "any", lean: 9, scale: [0.7, 1.2], seed, ...rule })

export const falling = ({ count = 60, center = [0, 0, 0], area = [4, 3], high = 3.5, speed = 0.55, wind = 0.35, long = 0.02, seed = 1 } = {}) => Array.from({ length: count }, (_, i) => {
  const r = (k) => rand(seed * 1009 + i * 17 + k), x0 = (r(0) - 0.5) * area[0], z0 = (r(1) - 0.5) * area[1], v = speed * (0.75 + 0.5 * r(2)), lap = high / v, start = r(3) * lap, sway = 0.1 + 0.12 * r(4), beat = 150 + 130 * r(5), turn = 360 * r(6)
  const way = (t) => { const u = (t + start) % lap, k = u / lap; return [x0 + wind * (u - lap / 2) + sway * sind(beat * u + turn), high * (1 - k), z0 + sway * 0.7 * cosd(beat * 0.8 * u + turn)] }
  const home = way(0), piece = model("falling petal", long * (0.75 + 0.5 * r(7))).center(home.map((v, k) => v + center[k]), { float: true })
  return animate(piece, (t) => { const p = way(t); return { to: { left: p[0] - home[0], up: p[1] - home[1], front: p[2] - home[2] }, spin: turn + 210 * t * (r(8) - 0.5), lean: { front: 55 * sind(beat * t + turn), left: 48 * cosd(beat * 0.7 * t) } } }) ?? piece
})

import { attach, ball, cosd, go, group, look, mat, mm, sind, solid, tube } from "livwerk"
import { noise, smooth } from "@livwerk/clay"
import { DETAIL } from "./skins.js"
import { tassel } from "./tassel.js"

export const part = {
  name: "Velvet cushion",
  provide: "furnishing.cushion",
  note: "One closed pillow with a twisted welt, a button and four tassels. soften() makes it give way",
  params: {
    size: { value: 0.19, min: 0.1, max: 0.7, unit: "m" },
    height: { value: 0.062, min: 0.03, max: 0.25, unit: "m" },
    tuft: { value: 0.42, min: 0, max: 0.8, note: "How deep the button sits" },
    tassel: { value: 0.036, min: 0, max: 0.15, unit: "m", note: "Length of the tassels, 0 leaves them out" },
    detail: DETAIL,
    color: { value: "#6d1626", role: "velvet" },
    gold: { value: "#c0903f", role: "thread" },
  },
  physics: { density: 120, friction: 0.7 },
}

export function soften(cushion, { at = 0, stiff = 0.16, pin = "bottom" } = {}) {
  const pillow = cushion.inner("pillow")
  for (const piece of ["welt", "button", "tassel"].flatMap((name) => cushion.select({ name }))) attach(piece, pillow)
  go(pillow, { at, jelly: true, stiff, pin })
  return pillow
}

export default ({ size, height, tuft, tassel: fringe, detail, color, gold }) => {
  const near = detail >= 0.7, n = near ? 76 : 34, half = size / 2 - mm(3), seam = height * 0.42, plan = (u, v) => [half * u * (1 - 0.07 * (1 - v * v) * Math.abs(u) ** 3), half * v * (1 - 0.07 * (1 - u * u) * Math.abs(v) ** 3)]
  const puff = (u, v, up) => {
    const full = ((1 - u ** 4) * (1 - v ** 4)) ** 0.44, r = Math.hypot(u, v), a = Math.atan2(v, u), edge = Math.max(Math.abs(u), Math.abs(v)), along = Math.abs(u) > Math.abs(v) ? v : u
    const pull = up ? 1 - tuft * Math.exp(-((r / 0.2) ** 2)) : 1, crease = up ? 0.11 * smooth(0.02, 0.14, r) * (1 - smooth(0.2, 0.95, r)) * Math.max(0, Math.cos(4 * a + 0.7 * Math.sin(a * 3))) ** 7 : 0
    const pucker = 0.05 * smooth(0.55, 0.9, edge) * (1 - smooth(0.96, 1, edge)) * Math.sin(along * 21 + 3 * noise(u * 2, 1, v * 2)), loose = 0.05 * noise(u * 2.2 + 9, 4, v * 2.2)
    return full * (pull * (1 + loose) - crease + pucker)
  }
  const pos = [], tris = [], index = [[], []]
  for (const side of [0, 1]) for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) {
    const rim = i % n === 0 || j % n === 0, k = j * (n + 1) + i
    if (side && rim) { index[1][k] = index[0][k]; continue }
    const [u, v] = [i, j].map((x) => sind(90 * ((2 * x) / n - 1))), [x, z] = plan(u, v)
    index[side][k] = pos.push([x, side ? Math.max(0, seam - height * 0.66 * puff(u, v)) : seam + (height - seam) * 1.04 * (rim ? 0 : puff(u, v, true)), z]) - 1
  }
  for (const side of [0, 1]) for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const [a, b, c, d] = [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]].map(([x, y]) => index[side][y * (n + 1) + x])
    tris.push(...(side ? [[a, b, c], [a, c, d]] : [[a, c, b], [a, d, c]]))
  }
  const pillow = solid("pillow", { pos, tris, crease: 80, mat: mat.velvet({ color }) }), thread = look({ name: "gold thread " + gold, color: gold, rough: 0.6, sheen: 0.1 })
  const loop = (t) => { const q = ((t % 4) + 4) % 4, k = (q % 1) * 2 - 1, [u, v] = [[k, -1], [1, k], [-k, 1], [-1, -k]][Math.floor(q)], trim = 1 - 0.04 * Math.abs(k) ** 24, [x, z] = plan(u * trim, v * trim); return [x * 1.012, seam, z * 1.012] }
  const pieces = near ? 48 : 24, sides = near ? 24 : 6, lobes = Array.from({ length: sides }, (_, i) => { const a = (i * 360) / sides, r = mm(2.3) * (1 + (near ? 0.24 : 0.16) * cosd(a * 3)); return [r * cosd(a), r * sind(a)] })
  const welt = Array.from({ length: pieces }, (_, i) => tube("welt", { key: i + 1, path: Array.from({ length: near ? 7 : 4 }, (_, k, last = near ? 6 : 3) => loop(((i + k / last) * 4) / pieces)), up: [0, 1, 0], section: lobes, twist: 120, curve: false, mat: thread }))
  const button = ball("button", { radius: [mm(7), mm(3.4), mm(7)], mat: thread }).center([0, seam + (height - seam) * 1.04 * (1 - tuft) + mm(1.2), 0], { through: true })
  const corners = fringe ? [45, 135, 225, 315].map((a, i) => tassel({ length: fringe, width: fringe * 0.5, color: gold, seed: i + 1, threads: 60, detail }).named("tassel").frame({ at: [half * 0.985 * Math.SQRT2 * cosd(a), seam, half * 0.985 * Math.SQRT2 * sind(a)], up: [-cosd(a) * cosd(34), sind(34), -sind(a) * cosd(34)], front: [cosd(a) * sind(34), cosd(34), sind(a) * sind(34)] })) : []
  return group("cushion", [pillow, ...welt, button, ...corners], { through: true })
}

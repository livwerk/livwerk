import { box, tube } from "livwerk"
import { slides, walls } from "../plan.livwerk.js"
import { paint } from "../stock.livwerk.js"

const eased = (l) => l.flatMap(([x, y, r], i) => !r ? [[x, y]] : [l.at(i - 1), l[(i + 1) % l.length]].map(([p, q]) => { const k = r / Math.hypot(p - x, q - y); return [x + (p - x) * k, y + (q - y) * k] }))
const E = 0.0014
const JAMB = eased([[-0.004, -0.062], [0.0535, -0.062, E], [0.0535, -0.0405], [0.0505, -0.0405], [0.0505, -0.036], [0.056, -0.036], [0.056, 0.036], [0.0505, 0.036], [0.0505, 0.0405], [0.0535, 0.0405], [0.0535, 0.062, E], [-0.004, 0.062]])
const MULLION = eased([[-0.026, -0.05, E], [-0.0017, -0.05], [-0.0017, -0.044], [0.0017, -0.044], [0.0017, -0.05], [0.026, -0.05, E], [0.026, 0.05, E], [0.0017, 0.05], [0.0017, 0.044], [-0.0017, 0.044], [-0.0017, 0.05], [-0.026, 0.05, E]])
const SLIM = MULLION.map(([x, y]) => [x, y > 0 ? y - 0.016 : y])
const BEAM = eased([[-0.054, -0.0395, E], [0.054, -0.0395, E], [0.054, 0.0395, E], [-0.054, 0.0395, E]])
const BEAD = (s) => [[0, 0.0125], [0.015, 0.0125], [0.015, 0.0245], [0.0125, 0.0285], [0.0112, 0.029], [0, 0.029]].map(([x, y]) => [x, s * y])
const SEAL = (s) => [[0.012, 0.0056], [0.0192, 0.0056], [0.0195, 0.0092], [0.0168, 0.0122], [0.012, 0.0126]].map(([x, y]) => [x, s * y])
const STILE = eased([[0, -0.019], [0.062, -0.019, E * 2], [0.062, 0.019, E * 2], [0, 0.019]])
const SILL = eased([[-0.062, 0], [0.062, 0], [0.062, 0.022, E], [0.052, 0.03, E], [-0.052, 0.03, E], [-0.062, 0.022, E]])
const TRACK = eased([[-0.062, 0], [0.094, 0], [0.094, 0.024, E], [0.0815, 0.027], [0.0815, 0.013], [0.0295, 0.013], [0.0295, 0.03, E], [-0.052, 0.03, E], [-0.062, 0.022, E]])
const { frame, rubber, spacer, glass } = paint

const glaze = (w, h) => {
  const flat = w.axis === "x", n = flat ? [0, 0, 1] : [1, 0, 0], P = (a, y, d = 0) => (flat ? [a, y, w.at + d] : [w.at + d, y, a]), way = (l) => (flat ? l : [...l].reverse())
  const along = (name, section, a0, a1, y, d, mat) => tube(name, { path: (flat ? [a1, a0] : [a0, a1]).map((a) => P(a, y, d)), section, up: [0, 1, 0], crease: 12, mat })
  const upright = (name, section, a, y0, y1, d, mat) => tube(name, { path: [P(a, y0, d), P(a, y1, d)], section, up: n, crease: 12, mat })
  const around = (name, section, [a0, a1, y0, y1], d, mat) => tube(name, { path: way([P(a0, y0, d), P(a1, y0, d), P(a1, y1, d), P(a0, y1, d)]), section, up: n, crease: 12, loop: true, mat })
  const block = (name, a0, a1, y0, y1, d0, d1, mat, round = 0) => { const p = P(a0, y0, d0), q = P(a1, y1, d1); return box(name, { size: p.map((x, i) => Math.abs(q[i] - x)), round, mat }).center(p.map((x, i) => (x + q[i]) / 2)) }
  const sheet = (a0, a1, y0, y1, d) => block("pane", a0, a1, y0, y1, d - 0.0005, d + 0.0005, glass)
  const moving = slides.filter((p) => p.axis === w.axis && p.at === w.at && Math.abs(p.y - h.y0) < 0.1 && p.a >= h.a - 0.05 && p.b <= h.b + 0.05), f = 0.056, base = h.y0 + 0.03, tall = h.y1 - h.y0 > 4, beam = h.y0 + 3, W = h.b - h.a
  tube("jamb", { path: way([P(h.b, base), P(h.b, h.y1), P(h.a, h.y1), P(h.a, base)]), section: JAMB, up: n, crease: 12, mat: frame, through: true })
  along("sill", moving.length ? TRACK : SILL, h.a, h.b, h.y0, 0, frame)
  const lite = (a0, a1, y0, y1) => {
    for (const s of [-1, 1]) { around("bead", BEAD(s), [a0, a1, y0, y1], 0, frame); around("seal", SEAL(s), [a0, a1, y0, y1], 0, rubber) }
    around("spacer", [[0.018, -0.0045], [0.0238, -0.0045], [0.0238, 0.0045], [0.018, 0.0045]], [a0, a1, y0, y1], 0, spacer)
    sheet(a0, a1, y0, y1, 0)
  }
  for (let i = 0; i < h.pane; i++) {
    const a = h.a + (W * i) / h.pane, b = h.a + (W * (i + 1)) / h.pane, open = moving.some((s) => (s.a + s.b) / 2 > a && (s.a + s.b) / 2 < b), a0 = i ? a + 0.026 : a + f, b0 = i + 1 < h.pane ? b - 0.026 : b - f, top = tall ? beam - 0.005 : h.y1 - f
    if (i) upright("mullion", moving.length ? SLIM : MULLION, a, base, h.y1 - f, 0, frame)
    if (tall) { along("beam", BEAM, a0 - 0.0006, b0 + 0.0006, beam + 0.035, 0, frame); lite(a0, b0, beam + 0.075, h.y1 - f) }
    if (!open) { lite(a0, b0, base, top); continue }
    const next = i + 1 < h.pane ? 1 : -1, d = 0.055, go = (b - a) * next * 0.94, [s0, s1, u0, u1] = [a + go, b + go, base + 0.004, top - 0.004]
    around("sash", STILE, [s0, s1, u0, u1], d, frame)
    block("sashFoot", s0 + 0.0615, s1 - 0.0615, u0 + 0.0615, u0 + 0.09, d - 0.0185, d + 0.0185, frame, 0.0016)
    sheet(s0 + 0.062, s1 - 0.062, u0 + 0.09, u1 - 0.062, d)
    for (const s of [-1, 1]) {
      const g = next > 0 ? s0 + 0.031 : s1 - 0.031, e = s * 0.019
      block("handlePlate", g - 0.015, g + 0.015, h.y0 + 0.9, h.y0 + 1.18, d + e, d + e + s * 0.004, frame, 0.0018)
      tube("handle", { path: [P(g, h.y0 + 0.94, d + e), P(g, h.y0 + 0.94, d + e + s * 0.034), P(g, h.y0 + 1.14, d + e + s * 0.034), P(g, h.y0 + 1.14, d + e)], radius: 0.0062, curve: false, mat: frame })
    }
  }
}

export default (which = Object.keys(walls)) => {
  for (const name of which) for (const h of walls[name].holes) if (h.kind === "glass") glaze(walls[name], h)
}

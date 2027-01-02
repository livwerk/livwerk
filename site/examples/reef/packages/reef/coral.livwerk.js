import { add, clay, cross, dice, fbm, linear, mix, noise, params, scale, send, smooth, unit } from "./mesh.js"

const KINDS = ["staghorn", "brain", "fan", "table", "tube"]
export const part = {
  name: "Coral",
  provide: "reef.coral",
  note: "Five growth forms: " + KINDS.join(", ") + ". Origin on the ground, the foot goes a little below",
  params: params(0.5, "#d98a5b", { kind: { value: "staghorn", note: KINDS.join(", ") }, tip: { value: "#f6e3c4", role: "tip" }, glow: { value: 0, min: 0, max: 20, note: "Shines in the color of the tips, for the deep sea" } }),
  physics: { density: 1700, friction: 0.8 },
}

const { abs, cos, max, min, PI, round, sin, sqrt } = Math

const staghorn = (m, { size, body, pale, d, r }) => {
  const sides = max(5, round(7 * sqrt(d))), grow = (from, way, long, thick, level) => {
    const steps = max(3, round(5 * sqrt(d))), pts = [from], bend = [r.both(0.25), 0.16, r.both(0.25)]
    for (let i = 1; i <= steps; i++) { way = unit(add(way, bend, 0.35 / steps * 2)); pts.push(add(pts[i - 1], way, long / steps)) }
    const ends = level === 0, tone = r.both(0.09)
    m.tube(pts, (t) => thick * (1 - 0.34 * t) * (1 + 0.07 * sin(t * 21 + thick * 900)), sides, (t, k) => mix(scale(body, 0.72 + 0.4 * (4 - level) / 4 + tone + 0.1 * (k % 2)), pale, ends ? smooth(0.55, 1, t) * 0.9 : 0))
    if (ends) return
    const kids = level > 2 ? 3 : 2
    for (let i = 0; i < kids; i++) { const a = (i / kids) * 2 * PI + r.both(0.7), side = unit(cross(way, [0.3, 0.2, 0.9])), up = cross(way, side), out = add(scale(side, cos(a)), up, sin(a)); grow(add(pts.at(-1), way, -thick * 0.4), unit(add(add(way, out, r.between(0.5, 0.85)), [0, 0.25, 0])), long * r.between(0.7, 0.92), thick * 0.74, level - 1) }
    if (r.roll() < 0.75) { const p = pts[round(steps * 0.55)], out = unit([r.both(), 0.5, r.both()]); grow(p, out, long * 0.5, thick * 0.55, 0) }
  }
  const stems = 5, deep = d < 0.5 ? 2 : 3
  for (let i = 0; i < stems; i++) { const a = (i / stems) * 2 * PI + r.both(0.4); grow([cos(a) * size * 0.05, -size * 0.06, sin(a) * size * 0.05], unit([cos(a) * 0.75, 0.8, sin(a) * 0.75]), size * 0.26, size * 0.036, deep) }
}

const brain = (m, { size, body, pale, d, seed }) => {
  const n = round(94 * sqrt(d)), R = size / 2, dark = scale(body, 0.42)
  m.grid(round(n * 0.62), n, (v, u, put) => {
    const a = 2 * PI * u, e = v * 0.66 * PI, dir = [sin(e) * cos(a), cos(e), sin(e) * sin(a)], lump = 1 + 0.1 * fbm(dir[0] * 1.6 + seed, dir[1] * 1.6, dir[2] * 1.6)
    const q = scale(dir, 4.2), wx = 1.6 * noise(q[0] * 0.9, q[1] * 0.9 + seed, q[2] * 0.9), w = abs(Math.sin(5.2 * noise(q[0] + wx, q[1] - wx, q[2] + seed * 3) + 2.5 * wx)), ridge = smooth(0.08, 0.62, w)
    const k = R * lump * (1 - 0.075 * (1 - ridge))
    put([dir[0] * k, dir[1] * k * 0.78 + R * 0.24, dir[2] * k], mix(dark, mix(body, pale, 0.35 * ridge), ridge))
  }, true)
}

const fan = (m, { size, body, pale, d, r }) => {
  const sides = max(4, round(5 * sqrt(d))), taken = [], cell = size * (d < 0.5 ? 0.045 : 0.0305), free = (p) => !taken.some((q) => (q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2 < cell * cell * 0.5)
  let tips = [{ at: [0, -size * 0.05, 0], a: PI / 2, r: size * 0.026, pts: [[0, -size * 0.05, 0]] }]
  const ways = [], limit = (p) => (p[0] / 0.56) ** 2 + ((p[1] - size * 0.5) / 0.54) ** 2 < size * size
  for (let step = 0; step < 60 && tips.length; step++) {
    const next = []
    for (const t of tips) {
      const reach = (a) => [t.at[0] + cos(a) * cell, t.at[1] + sin(a) * cell, 0.02 * size * sin(t.at[0] * 9 / size + 1) + 0.012 * size * sin(t.at[1] * 14 / size)], a = [r.both(0.25), 0.5, -0.5, 0.95, -0.95].map((k) => t.a + k).find((k) => step < 2 || (limit(reach(k)) && free(reach(k))))
      if (a === undefined) { ways.push(t); continue }
      const p = reach(a)
      taken.push(p)
      t.pts.push(p)
      Object.assign(t, { at: p, a: a + (PI / 2 - a) * 0.06 })
      next.push(t)
      if (step > 1 && r.roll() < 0.8) { const s = r.roll() < 0.5 ? 1 : -1; next.push({ at: p, a: a + s * r.between(0.55, 0.95), r: t.r * 0.72, pts: [p] }) }
    }
    tips = next
  }
  ways.push(...tips)
  for (const w of ways) if (w.pts.length > 1) m.tube(w.pts, (t) => max(size * 0.0035, w.r * (1 - 0.55 * t)), w.r < size * 0.009 ? 3 : sides, (t) => mix(body, pale, 0.25 * smooth(0.6, 1, t)), (t) => { const p = w.pts[round(t * (w.pts.length - 1))]; return [0.15 * max(0, p[1] / size) ** 1.5, 0, 0.3 + 0.2 * p[0] / size] })
}

const table = (m, { size, body, pale, d, r, seed }) => {
  const R = size / 2, top = size * 0.3, lift = (x, z) => { const q = Math.hypot(x, z) / R; return top + size * 0.05 * q * q + size * 0.02 * noise(x * 7 / size, seed, z * 7 / size) }, edge = (a) => R * (0.9 + 0.1 * noise(cos(a) * 1.6 + seed, sin(a) * 1.6, 3))
  m.tube([[0, -size * 0.05, 0], [0, size * 0.1, 0], [0, top * 0.8, 0], [0, top - size * 0.012, 0]], (t) => size * (0.09 - 0.05 * sin(PI * min(1, t * 1.15)) + 0.22 * smooth(0.55, 1, t) * 0.6), 12, () => scale(body, 0.55))
  const n = round(40 * sqrt(d))
  for (const up of [1, -1]) m.grid(8, n, (v, u, put) => { const a = up * 2 * PI * u, k = edge(a) * v, x = cos(a) * k, z = sin(a) * k; put([x, lift(x, z) - (up > 0 ? 0 : size * 0.024 * (1 - 0.75 * v)), z], scale(body, up > 0 ? 0.6 : 0.45)) }, true)
  const many = round(260 * d)
  for (let i = 0; i < many; i++) { const a = i * 2.39996 + r.both(0.1), k = edge(a) * 0.98 * sqrt((i + 0.5) / many), x = cos(a) * k, z = sin(a) * k, h = size * r.between(0.035, 0.07), out = k / R; m.tube([[x, lift(x, z) - size * 0.01, z], [x + cos(a) * h * 0.25 * out, lift(x, z) + h * 0.5, z + sin(a) * h * 0.25 * out], [x + cos(a) * h * 0.7 * out, lift(x, z) + h, z + sin(a) * h * 0.7 * out]], (t) => size * 0.013 * (1 - 0.4 * t), 5, (t) => mix(body, pale, smooth(0.35, 1, t) * 0.85)) }
}

const tubes = (m, { size, body, pale, d, r }) => {
  const sides = max(8, round(14 * sqrt(d))), many = 8
  for (let i = 0; i < many; i++) {
    const a = i * 2.4, far = size * 0.13 * sqrt(i), h = size * r.between(0.45, 0.95) * (1 - 0.045 * i), w = size * r.between(0.05, 0.075), lean = [cos(a) * 0.22 * (i > 0), 1, sin(a) * 0.22 * (i > 0)], on = (t) => [cos(a) * far + lean[0] * h * t * t, -size * 0.05 + h * t, sin(a) * far + lean[2] * h * t * t], steps = max(6, round(10 * sqrt(d)))
    const pts = Array.from({ length: steps + 1 }, (_, k) => on(k / steps)), wall = (t) => w * (0.8 + 0.28 * t + 0.05 * sin(t * 24 + i)), tone = r.both(0.1)
    const inner = Array.from({ length: 4 }, (_, k) => on(1 - k * 0.11))
    const A = m.tube(pts, wall, sides, (t, k) => mix(scale(body, 0.7 + 0.35 * t + tone - 0.1 * (k % 2)), pale, 0.55 * smooth(0.88, 1, t)), undefined, true), B = m.tube(inner, (t) => wall(1) * (0.72 - 0.16 * t), sides, (t) => scale(body, 0.5 * (1 - 0.85 * t)), undefined, true), lip = A + steps * sides
    for (let k = 0; k < sides; k++) { const q = (k + 1) % sides; m.tris.push(lip + k, lip + q, B + ((sides - q) % sides), lip + k, B + ((sides - q) % sides), B + ((sides - k) % sides)) }
  }
}

export default ({ size, seed, detail, color, tip, kind, glow }) => {
  const make = { staghorn, brain, fan, table, tube: tubes }[kind]
  if (!make) throw new Error("kind expects " + KINDS.join(", ") + ", got " + kind)
  const m = clay()
  make(m, { size, seed, d: detail, body: linear(color), pale: linear(tip), r: dice(seed) })
  return send("coral", [[kind, m, "matte", { sway: kind === "fan", glow, tint: tip }]])
}

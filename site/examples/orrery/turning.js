import { solid } from 'livwerk'

export const pi = Math.PI, tau = 2 * pi
export const seq = (n, fn) => Array.from({ length: n }, (_, i) => fn(i))
export const polar = (r, a, x = 0, y = 0) => [x + r * Math.cos(a), y + r * Math.sin(a)]
export const clock = (a, across, out) => [out * Math.sin(a) + across * Math.cos(a), out * Math.cos(a) - across * Math.sin(a)]
export const point = ([x, y, z]) => [-x / 1000, (y + 224) / 1000, z / 1000]
export const blank = () => ({ pos: [], tris: [] })
export const cast = (name, mesh, mat, crease = 38) => solid(name, {
  pos: mesh.pos.map(point), tris: mesh.tris.map(([a, b, c]) => [a, c, b]), mat, crease, float: true, through: true,
})

export function skin(m, rows, loop = true, close = true) {
  const base = m.pos.length, n = rows[0].length
  for (const row of rows) m.pos.push(...row)
  for (let i = 0; i < rows.length - !close; i++) {
    const a = base + i * n, b = base + ((i + 1) % rows.length) * n
    for (let j = 0; j < n - !loop; j++) {
      const k = (j + 1) % n
      m.tris.push([a + j, a + k, b + k], [a + j, b + k, b + j])
    }
  }
}

export function turn(m, profile, n = 144, place = (x, y, z) => [x, y, z], a = 0, span = tau) {
  const closed = span === tau
  skin(m, profile.map(([r, h]) => seq(n + !closed, i => place(...polar(r, a + span * i / n), h, i))), closed)
}

export const offset = (x, y, z = 0) => (u, v, w) => [u + x, v + y, w + z]
export const rolled = (r, z, t, n = 6) => seq(n, i => polar(t, tau * i / n, r, z))
export const bevel = (inner, outer, z, h, b) => [
  [inner + b, z], [outer - b, z], [outer, z + b], [outer, z + h - b],
  [outer - b, z + h], [inner + b, z + h], [inner, z + h - b], [inner, z + b],
]
export function band(m, r, z, w, h, n = 144, place, a, span) {
  const i = r - w / 2, o = i + w
  const profile = w < 1 ? [[i, z], [o, z], [o, z+h], [i, z+h]] : bevel(i, o, z, h, Math.min(h, w)*0.32)
  turn(m, profile, n, place, a, span)
}
export function cap(m, shape, z, h, b = 0.25, center, crown = 0) {
  const n = shape.length
  const [x, y] = center || [0, 1].map(k => shape.reduce((s, p) => s + p[k], 0) / n)
  let outline = shape
  if (shape.reduce((d, [u, v], i) => d + u * shape[(i + 1) % n][1] - v * shape[(i + 1) % n][0], 0) < 0) outline = shape.slice().reverse()
  const base = m.pos.length
  const cuts = b ? [[1, z], [1, z + h * 0.7], [1 - b, z + h]] : [[1, z], [1, z + h]]
  skin(m, cuts.map(([t, w]) => outline.map(([u, v]) => [x + (u - x) * t, y + (v - y) * t, w])), true, false)
  const c = m.pos.length, top = c - n
  m.pos.push([x, y, z], [x, y, z + h + crown])
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n
    m.tris.push([c, base + j, base + i], [c + 1, top + i, top + j])
  }
}
export function stud(m, x, y, z, r, h, n = 18, crown = 0) {
  cap(m, seq(n, i => polar(r, tau * i / n, x, y)), z, h, r < 1 ? 0 : 0.18, [x, y], crown)
}
export function strip(m, a, b, z, w, h, end = w) {
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]) * 2
  const u = (a[1] - b[1]) / l, v = (b[0] - a[0]) / l
  const side = ([x, y], k) => [x + k * u, y + k * v]
  cap(m, [side(a, w), side(b, end), side(b, -end), side(a, -w)], z, h, w < 1.25 ? 0 : 0.12)
}
export function star(m, x, y, z, r, count = 4, a = 0, h = 0.6) {
  cap(m, seq(count * 2, i => polar(i % 2 ? r * 0.31 : r, a + i * pi / count, x, y)), z, h, 0, [x, y], h)
}

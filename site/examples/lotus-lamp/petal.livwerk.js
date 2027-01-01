import { cyl, group, solid } from "livwerk"

const through = (stops, v) => {
  const i = Math.min(Math.floor(v * (stops.length - 1)), stops.length - 2), t = v * (stops.length - 1) - i, at = (k) => stops[Math.min(Math.max(k, 0), stops.length - 1)]
  const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)]
  return b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * b - a - 3 * c + d)))
}

export default (name, { height, ring, belly, share, mat, pin }) => {
  const across = 12, up = 26, thick = 0.0011, pos = [], tris = []
  const reach = [ring, ring + belly * 0.62, ring + belly, ring + belly * 0.84, ring + belly * 0.3, ring * 0.42]
  const wide = [0.42, 0.86, 0.98, 0.94, 0.66, 0.03]
  for (const inner of [0, 1]) for (let j = 0; j <= up; j++) for (let i = 0; i <= across; i++) {
    const v = j / up, a = (i / across * 2 - 1) * share * through(wide, v), r = through(reach, v) - inner * thick
    pos.push([r * Math.sin(a), 0.0012 + height * (1 - (1 - v) ** 1.15), r * Math.cos(a) - ring])
  }
  const row = across + 1, back = row * (up + 1), quad = (a, b, c, d) => tris.push([a, b, c], [a, c, d])
  for (let j = 0; j < up; j++) for (let i = 0; i < across; i++) {
    const a = j * row + i
    quad(a, a + 1, a + row + 1, a + row)
    quad(back + a + 1, back + a, back + a + row, back + a + row + 1)
  }
  for (let j = 0; j < up; j++) for (const [a, flip] of [[j * row, 1], [j * row + across, 0]]) flip ? quad(back + a, a, a + row, back + a + row) : quad(a, back + a, back + a + row, a + row)
  for (let i = 0; i < across; i++) {
    quad(back + i, back + i + 1, i + 1, i)
    quad(up * row + i, up * row + i + 1, back + up * row + i + 1, back + up * row + i)
  }
  const knuckle = cyl("knuckle", { radius: 0.0024, height: 0.008, mat: pin }).lay("left").center([0, 0, 0])
  const middle = [0, 1, 2].map((k) => (Math.min(...pos.map((p) => p[k])) + Math.max(...pos.map((p) => p[k]))) / 2)
  return group(name, [knuckle, solid("leaf", { pos, tris, crease: 50, mat }).center(middle, { through: true })])
}

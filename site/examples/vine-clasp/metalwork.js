import { cosd, lerp, sind } from "livwerk"
import { add, cross, dot, grid, range, simplify, sub, unit } from "./geometry.js"

const radiusAt = (r, t) => (typeof r === "function" ? r(t) : r)

export const wire = (m, line, radius, { sides = 10, shut = false, fine = 1, top } = {}) => {
  const n = line.length, rows = shut ? n : n - 1
  const all = range(rows + 1, (i) => [...line[i % n], radiusAt(radius, i / rows)])
  const kept = top ? range(rows + 1, (i) => i) : simplify(all, 0.03 / fine ** 2)
  const at = (i) => all[kept[i]], count = kept.length
  const round = Math.max(5, Math.round(sides * [0.6, 0.8, 1.4][fine - 1]))
  let side = null
  const rings = range(count, (i) => {
    const before = at(i ? i - 1 : shut ? count - 2 : 0), after = at(i < count - 1 ? i + 1 : shut ? 1 : i)
    const way = unit(sub(after, before))
    side ??= cross(way, Math.abs(way[1]) > 0.8 ? [1, 0, 0] : [0, 1, 0])
    side = unit(add(side, way, -dot(side, way)))
    const up = cross(way, side), [x, y, z, r] = at(i)
    return range(round, (k) => {
      const a = (360 * k) / round, p = add(add([x, y, z], side, cosd(a) * r), up, sind(a) * r)
      return top ? [p[0], p[1], Math.min(p[2], top(kept[i] / rows))] : p
    })
  })
  const base = grid(m, rings, { shut: true })
  if (shut) return
  const last = base + (count - 1) * round
  for (let k = 1; k + 1 < round; k++) m.tris.push([base, base + k + 1, base + k], [last, last + k, last + k + 1])
}

export const ring = (m, center, radius, bar, { x = [1, 0, 0], y = [0, 1, 0], long = 1, count = 48, ...more } = {}) =>
  wire(m, range(count, (i) => add(add(center, x, radius * long * cosd((360 * i) / count)), y, radius * sind((360 * i) / count))), bar, { shut: true, ...more })

export const bead = (m, center, radius, fine = 1) => {
  const n = [6, 8, 14][fine - 1], half = n / 2
  grid(m, range(half + 1, (j) => range(n, (i) => {
    const t = (180 * j) / half, a = (-360 * i) / n, wide = radius * Math.max(0.001, sind(t))
    return add(center, [wide * cosd(a), wide * sind(a), radius * cosd(t)])
  })), { shut: true })
}

export const tendril = (m, from, heading, size, { hand = 1, turns = 1.45, radius = 0.32, fine = 1 } = {}) => {
  const line = [from], steps = 120
  for (let i = 1; i <= steps; i++) {
    const t = i / steps, a = heading + hand * turns * 360 * t ** 1.25
    const step = ((size * 5.29) / steps) * (0.25 + (1 - t) ** 0.95)
    line.push(add(line.at(-1), [cosd(a) * step, sind(a) * step, 0]))
  }
  const raised = line.map(([x, y, z], i) => [x, y, z + 0.4 * sind((180 * i) / steps)])
  wire(m, raised, (t) => lerp(radius, 0.14, t), { sides: 11, fine })
  bead(m, raised.at(-1), 0.3, fine)
}

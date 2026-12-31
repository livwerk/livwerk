import { cosd, sind } from "livwerk"
import { add, grid, mesh, range, sub, unit, cross, dot } from "./geometry.js"
import { ring } from "./metalwork.js"
import { melee } from "./stones.js"

export const CURB = { wide: 3.9, bar: 1.02, long: 4.9, pitch: 2.6 }
export const SNAKE = { radius: 0.56, pitch: 0.3, long: 3.6 }

export const curbLink = (fine) => {
  const m = mesh(), [turns, sides] = [[22, 7], [40, 9], [72, 16]][fine - 1]
  const a = (CURB.long - CURB.bar) / 2, b = (CURB.wide - CURB.bar) / 2, flat = 0.84
  const line = range(turns, (i) => {
    const e = (360 * i) / turns, x = a * Math.sign(cosd(e)) * Math.abs(cosd(e)) ** 0.85, y = b * Math.sign(sind(e)) * Math.abs(sind(e)) ** 0.9
    const w = (50 * x) / a
    return [x, y * cosd(w), y * sind(w)]
  })
  const pressed = ([x, y, z]) => [x, y, (z / (1 + Math.abs(z / flat) ** 3) ** (1 / 3)) * 1.08]
  const rows = range(turns + 1, (i) => {
    const p = line[i % turns], way = unit(sub(line[(i + 1) % turns], line[(i + turns - 1) % turns]))
    const out = unit(add(p, way, -dot(p, way))), side = cross(way, out)
    return range(sides, (j) => pressed(add(add(p, out, (CURB.bar / 2) * cosd((360 * j) / sides)), side, (CURB.bar / 2) * sind((360 * j) / sides))))
  })
  grid(m, rows, { shut: true })
  return m
}

export const snakeSegment = (fine, station) => {
  const gold = mesh(), gems = mesh(), { radius: r, pitch, long } = SNAKE
  const sides = [8, 12, 18][fine - 1], profile = fine > 1 ? [[0.8, -0.5], [0.965, -0.34], [1, 0], [0.965, 0.34], [0.8, 0.5]] : [[0.84, -0.5], [1, 0], [0.84, 0.5]]
  const count = Math.round(long / pitch)
  for (let i = 0; i < count; i++) {
    const x = (i + 0.5) * pitch - long / 2
    if (station && Math.abs(x) < 0.6) continue
    grid(gold, profile.map(([out, along]) => range(sides, (j) => {
      const e = (360 * j) / sides
      return [x + along * pitch * 1.1 + 0.24 * (Math.abs(cosd(e)) - 0.5), out * r * cosd(e), out * r * 0.86 * sind(e)]
    })), { shut: true })
  }
  if (station) {
    melee(gems, [0, 0, 0.45], 0.62)
    ring(gold, [0, 0, 0.37], 0.68, 0.13, { count: 24, sides: 8, fine })
    ring(gold, [0, 0, -0.05], 0.55, 0.24, { count: 24, sides: 8, fine })
  }
  return { gold, gems }
}

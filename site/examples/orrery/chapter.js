import { cyl, group } from 'livwerk'
import { tau, clock, point, blank, cast, turn, band, bevel, rolled, stud, cap, strip } from './turning.js'

const numerals = ['XII', 'I', 'II', 'III', 'IIII', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI']
const widths = { X: 13, V: 14, I: 6 }
function roman(m, text, a) {
  let cursor = -text.split('').reduce((n, c) => n + widths[c], 0) / 2
  const point = (x, y) => clock(a, x * (121 + y) / 121, 121 + y)
  const stroke = (x, y, u, v, w) => strip(m, point(x, y), point(u, v), 3.8, w, 1.08)
  for (const c of text) {
    const w = widths[c], x = cursor + w / 2
    if (c === 'I') stroke(x, -9, x, 9, 2.52)
    if (c === 'V') {
      stroke(x-5.25, 9, x, -9, 2.72)
      stroke(x+5.5, 9, x, -9, 1.1)
    }
    if (c === 'X') {
      stroke(x-4.8, 9, x+4.8, -9, 2.82)
      stroke(x+4.8, 9, x-4.8, -9, 1.14)
    }
    for (const y of [-8.94, 8.94]) {
      const serif = (u, k) => stroke(u-k, y, u+k, y, 1.0)
      if (c === 'I') serif(x, 2.7)
      else if (c === 'X') {
        serif(x-4.8, 2.5)
        serif(x+4.8, 2.5)
      } else if (y > 0) {
        serif(x-5.2, 2.65)
        serif(x+5.2, 2.65)
      }
    }
    cursor += w
  }
}

export function chapter(p) {
  const plate = blank(), rail = blank(), marks = blank(), indexes = blank(), hours = blank()
  turn(plate, [[104, 1.65], [144, 1.65], [144, 3.9], [104, 3.9]], 144)
  turn(rail, [[99, -5], [105, -5], [106, 2], [106, 4.4], [104, 5.6], [102, 5.6], [99, 1]], 144)
  turn(rail, rolled(107.4, 4, 0.67), 168)
  for (const r of [109, 133, 140]) band(marks, r, 3.8, 0.52, 0.45)
  for (let i = 0; i < 120; i++) {
    const a = i * tau / 120
    if (i % 10 === 0) {
      roman(hours, numerals[i / 10], a)
      cap(indexes, [[0, 131.7], [2.3, 136.7], [0, 141.3], [-2.3, 136.7]].map(([x, y]) => clock(a, x, y)), 3.89, 1.3, 0.08, clock(a, 0, 136.7), 1.2)
    } else {
      strip(marks, clock(a, 0, i%2 ? 137.5 : 133), clock(a, 0, 140), 3.82, i%2 ? 0.5 : 0.97, 0.55)
    }
    if (i % 10 === 5) stud(indexes, ...clock(a, 0, 120), 3.87, 1.6, 0.9, 12, 0.55)
  }
  cast('Chapter ring', plate, p.dial)
  cast('Rehaut', rail, p.polish, 47)
  cast('Railway minutes', marks, p.ink)
  cast('Lozenge indices', indexes, p.brass)
  cast('Roman hours', hours, p.ink)
}

function arbor(p, name, z, parts) {
  const collet = cyl('collet', { radius: 0.0052, height: 0.0016, mat: p.polish, float: true, through: true }).lay('front').center(point([0, 0, z]))
  return group(name, [collet, ...parts], { spots: { axis: collet.axis } }).hinge('axis')
}

function pointer(p, a, long) {
  const parts = []
  const outline = blank(), fill = blank(), jewel = blank()
  const l = long ? 138 : 98, z = long ? 15 : 10, h = long ? 1.9 : 2.4
  const at = (x, y) => clock(a, x, y)
  const ring = (r, y, w) => band(outline, r, z, w, h, 48, (u, v, t)=>[...at(u, v+y), t])
  const r = long ? 5.8 : 8.5, center = l - (long ? 21 : 24)
  strip(outline, at(0, -9), at(0, center-r+0.9), z, long ? 6 : 8, h, long ? 3.4 : 4.5)
  strip(fill, at(0, 12), at(0, center-r-1.1), z+h-0.1, long ? 2.6 : 3.9, 0.5, 0.95)
  ring(r, center, long ? 2.5 : 3.4)
  const start = center+r-1
  cap(outline, [at(-2, start), at(0, l), at(2, start)], z, h, 0.11, at(0, start+2), 1.4)
  if (long) {
    strip(outline, at(0, -8), at(0, -26), z, 3.9, h, 2.3)
    ring(5, -30, 2.2)
    stud(jewel, ...at(0, -30), z, 3.97, 1.7, 20, 0.75)
    parts.push(cast('counterweight', jewel, p.ruby))
  }
  const name = long ? 'Minute' : 'Hour'
  parts.push(cast('hand', outline, p.polish), cast('inlay', fill, p.pearl))
  return arbor(p, name, z + h / 2, parts)
}

function sweep(p) {
  const needle = blank(), gold = blank(), z = 18
  strip(needle, [0, -27], [0, 137], z, 2.5, 0.86, 1.18)
  band(needle, 5.4, z, 2.15, 0.86, 36, (x, y, t) => [x, y-32, t])
  band(gold, 3.96, z, 0.85, 0.96, 36, (x, y, t) => [x, y-32, t])
  cap(needle, [[-2.3, 127], [0, 140], [2.3, 127], [0, 124]], z, 0.92, 0.12)
  stud(gold, 0, 128, z+0.9, 1.24, 0.4)
  return arbor(p, 'Second', z + 0.4, [cast('hand', needle, p.vermilion), cast('trim', gold, p.polish)])
}

export function hands(p, hour, minute) {
  const sun = blank(), axle = blank(), stone = blank()
  for (let i = 0;i < 24;i++) {
    const a = tau*i/24
    cap(sun, [clock(a, -2.1, 12), clock(a, 0, i%2 ? 19 : 26), clock(a, 2.1, 12)], 5, 1.8, 0.08, clock(a, 0, 15), 1.8)
  }
  turn(sun, [[2, 3], [12, 3], [14, 5], [14, 7], [13, 8], [11, 9], [2, 9]], 64)
  stud(axle, 0, 0, -31, 5.5, 49, 32)
  stud(axle, 0, 0, 16.4, 9.1, 3.15, 48)
  turn(sun, rolled(7.3, 19, 1.4, 8), 48)
  turn(stone, [[0.2, 18], [6, 18], [6, 20], [5.3, 21.5], [3.3, 23], [0.2, 23.1]], 16)
  cast('Sunburst', sun, p.brass)
  cast('Pinion', axle, p.polish)
  cast('Pivot ruby', stone, p.ruby, 12)
  return { hour: pointer(p, tau * (hour + minute/60) / 12, false), minute: pointer(p, tau * minute / 60, true), second: sweep(p) }
}

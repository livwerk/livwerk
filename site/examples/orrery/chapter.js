import { cast } from './cast.js'
import { tau, clock, blank, turn, band, rolled, stud, cap, strip } from './turning.js'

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
  const sun = blank(), axle = blank()
  for (let i = 0;i < 24;i++) {
    const a = tau*i/24
    cap(sun, [clock(a, -2.1, 12), clock(a, 0, i%2 ? 19 : 26), clock(a, 2.1, 12)], 5, 1.8, 0.08, clock(a, 0, 15), 1.8)
  }
  turn(sun, [[2, 3], [12, 3], [14, 5], [14, 7], [13, 8], [11, 9], [2, 9]], 64)
  stud(axle, 0, 0, -31, 5.5, 50, 32)
  cast('Sunburst', sun, p.brass)
  cast('Pinion', axle, p.polish)
}

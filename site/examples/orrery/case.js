import { cast } from './cast.js'
import { pi, tau, blank, turn, rolled, bevel, strip, star } from './turning.js'

export function casework(p) {
  const body = blank(), rim = blank(), burnished = blank(), back = blank(), grooves = blank()
  turn(body, [[0.4, -56], [145, -56], [151, -54], [154, -51], [154, -2], [150, 2], [102, 2], [102, -39], [0.4, -39]])
  turn(back, [[0.3, -40], [104, -40], [104, -33], [0.3, -33]])
  turn(rim, [[142, 0], [153, -4], [158, -4], [159, -3], [159, 4], [157, 7], [153, 10], [148, 10], [144, 8], [142, 5]], 156)
  turn(body, bevel(147, 153, 9, 1.8, 0.48), 156)
  turn(burnished, rolled(146.5, 9, 1.3), 156)
  turn(burnished, rolled(154, 9, 1.35), 156)
  turn(burnished, rolled(158.5, -4, 1.1), 156)
  turn(rim, bevel(149, 158, -51, 7, 1.7), 156)
  turn(rim, bevel(148, 154.8, -56, 3, 0.85))
  turn(burnished, rolled(139, -55, 2.1))
  turn(rim, bevel(152, 155, -41, 2.5, 0.65))
  turn(rim, bevel(152, 155, -10, 2.5, 0.65))
  for (let i = 0; i < 132; i++) {
    const a = tau * i / 132
    const x = Math.cos(a), y = Math.sin(a)
    turn(grooves, [[0.3, -37], [1.55, -35], [1.55, -14], [0.3, -12]], 5,
      (u, v, z) => [154 * x + u, 154 * y + v, z])
  }
  for (let i = 0; i < 96; i++) {
    const a = tau * i / 96, x = Math.cos(a), y = Math.sin(a)
    const at = (r, t) => [r * x - t * y, r * y + t * x]
    if (i % 8) strip(burnished, at(148.4, -0.6), at(151.6, 0.6), 10.68, 0.68, 0.45)
    else star(burnished, ...at(150, 0), 10.72, 2.65, 4, a)
  }
  cast('Drum', body, p.case)
  cast('Reeding', grooves, p.reed, 78)
  cast('Bezel', rim, p.brass)
  cast('Milled border', burnished, p.polish, 65)
  return cast('Movement bed', back, p.deep)
}

export function meridian(p) {
  const yoke = blank(), trim = blank(), inserts = blank(), caps = blank(), lines = blank()
  const at = (x, y, z) => [x, y, z - 24]
  const arc = (m, profile) => turn(m, profile, 92, at, pi, pi)
  arc(yoke, bevel(167, 183, -13, 26, 2.2))
  arc(inserts, bevel(171, 179, 12.3, 1.8, 0.65))
  arc(inserts, bevel(182, 184, -8, 16, 0.85))
  for (const r of [169.7, 180.3]) arc(trim, rolled(r, 12.7, 1.25))
  for (const z of [-10, 10]) arc(trim, rolled(182.7, z, 1.0))
  for (let i = 4; i < 177; i++) {
    const a = i * pi / 180, x = -Math.cos(a), y = -Math.sin(a)
    const tick = r => [r * x, r * y]
    const d = i % 5 ? 1.2 : 3.3
    strip(lines, tick(175 - d), tick(175 + d), -9.96, i % 5 ? 0.51 : 1.15, 0.38)
  }
  for (const s of [1, -1]) {
    const axis = (x, y, z) => [s * z, y, -24 - s * x]
    turn(yoke, [[0.5, 151], [13, 151], [13, 161], [9, 164], [9, 185], [13, 187], [13, 190], [10, 193], [0.5, 193]], 48, axis)
    turn(trim, rolled(12.8, 159, 1.8), 48, axis)
    turn(caps, bevel(0.25, 10, 192, 4, 1), 48, axis)
    const end = (x, y, z) => [x + s * 175, y, z - 24]
    turn(yoke, bevel(0.5, 12.5, -15, 30, 1.75), 48, end)
    turn(trim, rolled(10.1, 15, 1.25), 48, end)
    turn(caps, [[0.15, 14], [8.6, 14], [8.6, 15], [7.8, 17], [5, 19], [0.15, 20]], 36, end)
    strip(lines, [175*s-4, -2], [175*s+4, 2], -5.55, 1.4, 1.68)
  }
  cast('Meridian', yoke, p.brass)
  cast('Rails', trim, p.polish, 65)
  cast('Meridian scale', inserts, p.case)
  cast('Trunnions', caps, p.reed, 45)
  cast('Degrees', lines, p.light)
}

export function plinth(p) {
  const stone = blank(), trim = blank(), feet = blank()
  const build = (m, profile, depth = 0.5) => turn(m, profile, 80, (x, y, z) => {
    const r = Math.hypot(x, y), k = r / (x ** 4 + y ** 4) ** 0.25
    return [x*k, z - 224, -24 - depth*y*k]
  })
  build(trim, [[1, 8], [142, 8], [143, 9], [143, 12], [1, 12]])
  build(stone, [[0.5, 10], [141, 10], [146, 13], [146, 16], [142, 20], [138, 21], [138, 32], [135, 35], [128, 37], [1, 37]])
  build(trim, [[136, 19], [143, 19], [143, 20], [141, 22], [137, 22]])
  build(trim, bevel(136, 139, 29, 2, 0.48))
  build(trim, [[0.5, 36], [132, 36], [129, 39], [126, 40], [0.5, 40]])
  build(stone, [[1, 39], [106, 39], [98, 41], [83, 45], [66, 53], [59, 58], [1, 58]], 0.42)
  build(trim, [[1, 54], [63, 54], [64, 55], [64, 58], [62, 59], [1, 59]], 0.42)
  for (const s of [1, -1]) for (const t of [1, -1]) {
    const foot = (x, y, z) => [s * 100 + x, z - 224, t * 39 - y - 24]
    turn(feet, [[0.2, 0], [12, 0], [16, 1], [18, 4], [17, 6], [13, 9], [0.2, 9]], 40, foot)
    turn(trim, rolled(17.7, 4, 0.85), 28, foot)
  }
  cast('Foot and saddle', stone, p.case)
  cast('Stepped mouldings', trim, p.polish, 48)
  cast('Toupie feet', feet, p.brass, 48)
}

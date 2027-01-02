import { cast } from './cast.js'
import { pi, tau, seq, polar, blank, skin, turn, band, rolled, stud, cap, offset, strip, star } from './turning.js'

function moon(p, phase) {
  const night = blank(), crescent = blank(), gold = blank(), ticks = blank()
  const y = 56, r = 23, local = offset(0, y)
  const tilt = -0.34, orient = (x, v, z) => [x*Math.cos(tilt)-v*Math.sin(tilt), y+v*Math.cos(tilt)+x*Math.sin(tilt), z]
  stud(night, 0, y, -2.4, 29, 3, 84)
  turn(gold, rolled(29, 0.5, 1.38), 88, local)
  band(ticks, 23.8, 0.4, 0.62, 0.92, 80, local)
  for (let i = 0;i < 60;i++) {
    const ends = d => polar(d, tau*i/60, 0, y)
    strip(ticks, ends(i%5 ? 26.5 : 24.9), ends(28.1), 0.52, i%5 ? 0.45 : 0.96, 0.55)
  }
  const rows = seq(65, i => {
    const a = (i / 64 - 0.5) * (pi - 0.02), x = r*Math.cos(a), v = r*Math.sin(a)
    const left = x*(1 - phase*2)
    return [[left, 0.35], [left, 1.6], [(left+x)*0.5, 2.4], [x, 1.6], [x, 0.35]].map(([u, z]) => orient(u, v, z))
  })
  skin(crescent, rows, true, false)
  for(const [x, v, s] of [[-13, 4, 2.9], [-5, -8, 1.9], [-8, 13, 1.3], [-17, -5, 1.3]]) {
    if (x+s < (1-phase*2)*Math.sqrt(r*r-v*v)) star(ticks, ...orient(x, v, 0.55), s)
  }
  cast('Lunar aperture', night, p.deep)
  cast('Moon phase', crescent, p.pearl, 47)
  cast('Lunar bezel', gold, p.polish, 65)
  cast('Synodic scale', ticks, p.light)
}

export function firmament(p, phase) {
  const sky = blank(), arc = blank(), ecliptic = blank(), stars = blank(), tiny = blank()
  const d = 130, r = 130, outer = 102, cut = -outer*outer/(2*d)
  const a = Math.acos((cut+d)/r), b = Math.asin(cut/outer)
  const boundary = [
    ...seq(120, i => polar(outer, b+(pi-2*b)*i/120)),
    ...seq(80, i => polar(r, pi/2+a-a*2*i/80, 0, -d)),
  ]
  cap(sky, boundary, -6, 3.5, 0, [0, 36])
  const horizon = offset(0, -d)
  turn(arc, [[r-3, -6], [r+3, -6], [r+3, 0], [r+2, 1.1], [r-2, 1.1], [r-3, 0]], 84, horizon, pi/2-a, a*2)
  turn(arc, rolled(r-3, 0.5, 0.86), 84, horizon, pi/2-a, a*2)
  for (let i = -45;i <= 45;i++) {
    const at = w => polar(w, pi/2+i*a/45, 0, -d)
    strip(stars, at(r-1.85), at(r+(i%5 ? 0.24 : 2.05)), 1.04, i%5 ? 0.58 : 1, 0.44)
  }
  const orbit = (rx, ry, y, angle) => {
    const proj = (x, v, z) => [x*Math.cos(angle)-v*Math.sin(angle), y+x*Math.sin(angle)+v*Math.cos(angle), z]
    const at = (u, v, w) => proj(u, v*ry/rx, w)
    turn(ecliptic, [[rx-0.33, -2.7], [rx+0.33, -2.7], [rx+0.33, -2.07], [rx-0.33, -2.07]], 144, at)
    return a => at(...polar(rx, a), -2.45)
  }
  const high = orbit(74, 31, 42, -0.32), low = orbit(87, 25, 29, 0.23)
  const small = orbit(56, 41, 45, 0.21)
  for (const [at, u, size] of [[low, -2.36, 2.65], [high, 2.65, 2.1], [high, 0.27, 4.2], [small, 2.09, 2.5], [high, -0.93, 1.85], [low, 2.85, 1.7]]) {
    const [x, y, z] = at(u)
    stud(stars, x, y, z, size, 1.1, 14, 1.1)
    band(ecliptic, size+1.7, z, 0.68, 0.54, 22, offset(x, y))
  }
  const constellations = [
    [[-87, 21], [-76, 30], [-63, 28], [-55, 39], [-49, 55], [-36, 61]],
    [[32, 72], [42, 62], [55, 67], [61, 53], [73, 52]],
    [[52, 1], [62, 9], [67, -4], [81, -10], [87, 4], [67, -4]],
    [[-74, -17], [-63, -7], [-52, -8], [-42, 3]],
  ]
  for (const line of constellations) line.forEach(([x, y], i) => {
    if (i) strip(ecliptic, line[i-1], [x, y], -2.45, 0.55, 0.39)
    if(i%3 === 1) star(stars, x, y, -2.4, 4.1, 4, 0, 0.92)
    else stud(stars, x, y, -2.44, 1.27, 0.74, 8, 0.35)
  })
  for(const [x, y, s] of [[-34, 79, 4.2], [14, 91, 3.6], [34, 25, 5.8], [-31, 16, 3.3], [-84, 1, 3.5], [90, 17, 4.4]]) {
    star(stars, x, y, -2.47, s, 4, 0, 0.75)
    star(stars, x, y, -2.46, s*0.6, 4, pi/4, 0.55)
  }
  let state = 146
  const next = () => (state = state*16807%2147483647)/2147483647
  for (let i = 0;i < 370;i++) {
    const x = next()*196-98, y = next()*133-35
    if (Math.hypot(x, y)>98 || Math.hypot(x, y-56)<32 || Math.hypot(x, y+d)<136) continue
    const size = 0.34+next()**4*0.85
    if (size>1) star(tiny, x, y, -2.45, 1.85)
    else stud(tiny, x, y, -2.52, size, 0.42, 5)
  }
  cast('Celestial vault', sky, p.sky)
  cast('Horizon', arc, p.brass)
  cast('Orbits', ecliptic, p.brass)
  cast('Wandering stars', stars, p.light)
  cast('Stardust', tiny, p.light)
  moon(p, phase)
}

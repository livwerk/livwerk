import { pi, tau, seq, polar, blank, cast, skin, turn, band, rolled, stud, strip, offset } from './turning.js'

function teeth(m, n, mod, angle, local) {
  const pitch = n * mod / 2, a = tau / n, h = mod * 1.7
  const shape = [[-0.34, -1.12], [-0.21, 0.34], [-0.12, 0.92], [0.12, 0.92], [0.21, 0.34], [0.34, -1.12]]
  const layout = seq(n, i => shape.map(([t, r]) => [angle + (i+t)*a, pitch+r*mod])).flat()
  const edge = (inset, z, inner) => layout.map(([t, r]) => local(...polar((inner ? pitch - mod*2.9 : r) + inset, t), z))
  skin(m, [edge(0, 0, true), edge(0, 0), edge(0, h-0.46), edge(-0.32, h), edge(0.3, h, true), edge(0, h-0.4, true)])
}

function wheel(train, name, x, y, z, n, angle, spokes, mat, turns, mod=2) {
  const local = offset(x, y, z), m = blank(), r = n*mod/2, h = mod*1.7
  teeth(m, n, mod, angle, local)
  band(m, r-mod*2.85, -0.15, mod*0.8, h+0.55, n*2, local)
  const hub = r*0.24
  stud(m, x, y, z-0.35, hub, h+1, 32)
  const bearing = offset(x, y), ribs = blank(), rivets = blank()
  for (let i = 0;i < spokes;i++) {
    const a = angle + i*tau/spokes
    const at = (d, t=0) => polar(d, a+t, x, y)
    const end = r - mod*2.7, k = r/10
    strip(m, at(hub*0.6), at(end), z, k*1.6, h, k*0.94)
    for (const s of [-1, 1]) strip(m, at(end*0.68), at(end, s*0.185), z+0.07, k*0.84, h*0.95, k*0.42)
    if (n>30) {
      strip(ribs, at(hub+1), at(end-1.6), z+h-0.15, 1.35, 0.55, 0.72)
      stud(rivets, ...at(r-mod*1.91), z+h-0.15, 0.95, 0.7, 10)
    }
  }
  stud(train.steel, x, y, -34, hub*0.61, z+34+h+1, 24)
  turn(train.trim, rolled(hub*0.76, z+h+0.76, 0.92, 6), 28, bearing)
  stud(train.trim, x, y, z+h, hub*0.62, 1.85, 24)
  stud(train.ruby, x, y, z+h+1.7, hub*0.45, 0.81, 18, 1.15)
  const parts = [cast(name, m, mat, 32)]
  if (ribs.pos.length) parts.push(cast(name+' ribs', ribs, train.p.polish), cast(name+' rivets', rivets, train.p.reed))
  train.shaft(name.replaceAll(' ', '')+'Shaft', x, y, turns, ...parts)
}

export function movement(p, minute, shaft) {
  const train = { shaft, p, trim: blank(), steel: blank(), ruby: blank() }
  const t = 0.11 - tau*minute/60, y = -54, v = 0.25
  const great = 660, escape = 468
  wheel(train, 'Great wheel', 0, y, -9, 38, t, 6, p.brass, great)
  for (const s of [1, -1]) {
    const a = s === 1 ? v : pi - v
    const [x, w] = polar(60, a, 0, y), angle = a+pi+((a-t)*38+pi)/22
    wheel(train, s>0?'Third wheel':'Winding wheel', x, w, -9, 22, angle, 5, p.polish, -great*38/22)
    wheel(train, s>0?'Escape wheel':'Ratchet', 38*s, -62, -18, 28, -s*0.4, 5, p.copper, escape, 1.55)
    wheel(train, s>0?'Fourth wheel':'Reverser', 36*s, -19, -23, 26, -t, 5, p.brass, -escape*28/26, 1.55)
  }
  const coil = blank()
  skin(coil, seq(309, i => {
    const a = i*tau/44, r = 6 + 0.48*a
    return [[0, -21], [1, -21], [1, -18], [0, -18]].reverse().map(([d, z]) => [...polar(r+d, a, 0, y), z])
  }), true, false)
  cast('Hairspring', coil, p.light)
  cast('Wheel edging', train.trim, p.polish, 48)
  cast('Arbors', train.steel, p.reed)
  cast('Jewels', train.ruby, p.ruby, 48)
}

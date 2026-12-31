import { box, group, look, params, scene } from "livwerk"
import Bench from '@lin/tideline'
import Tram from '@yu/tram'
import { fitWidth } from './fitWidth.js'

const { width } = params({ width: { value: 2.64, min: 2.1, max: 2.94, unit: 'm' } })
const ink = look({ color: '#193e48', metal: 0.38, rough: 0.36 })
const cream = look({ color: '#f4e4c6', rough: 0.58 })
const coral = look({ color: '#bf4833', rough: 0.34 })
const gold = look({ color: '#eab251', metal: 0.54, rough: 0.32 })
const jade = look({ color: '#61998c', rough: 0.48 })
const t = 0.08
const h = 2.12
const parts = []

function panel(name, size, at, mat, round = 0.004) {
  const p = box(name, { size: size, mat, round }).center(at)
  parts.push(p)
  return p
}

panel('platform', [width + 0.24, 0.1, 1.36], [0, -0.05, 0.22], cream, 0.02)
panel('safety line', [width + 0.16, 0.006, 0.05], [0, 0.003, 0.76], gold, 0.002)
panel('roof', [width + 0.3, 0.09, 1.22], [0, h + 0.045, 0.14], ink, 0.025)
panel('trim', [width + 0.24, 0.028, 0.018], [0, h + 0.045, 0.759], coral)

function pier(x) {
  return panel('column', [t, h, 0.6], [x, h / 2, 0], ink)
}

const left = pier((width - t) / 2)
const right = pier(-(width - t) / 2)
const center = pier((width - 3 * t) / 10)

function windowSeat(a, b, Factory, accent, count) {
  const room = scene.between(a.right, b.left)
  const seat = room.face('bottom', 0.44).inset({ left: 0.02, right: 0.02 })
  parts.push(fitWidth(seat, Factory, 'width'))
  const [x] = room.center
  const w = room.width
  panel('wall', [w, 0.86, 0.04], [x, 0.43, -0.28], jade)
  for (const y of [0.6, 0.74]) {
    panel('backrest', [w, 0.116, 0.05], [x, y, -0.235], cream, 0.012)
  }
  panel('sill', [w, 0.04, 0.14], [x, 0.88, -0.23], accent)
  panel('lintel', [w, 0.16, 0.08], [x, h - 0.08, -0.26], cream)
  const fringe = room.face('back', 0.08).inset({ top: 0.16 }).face('top', 0.42)
  const cells = fringe.split({ along: 'right', count, gap: 0.018 })
  cells.forEach((cell, i) => {
    const wave = 0.25 + 0.14 * Math.cos(Math.PI * i / (count - 1))
    const fin = cell.face('top', wave)
    panel('fin', fin.size, fin.center, i === count - 1 ? gold : accent, 0.012)
  })
}

windowSeat(left, center, Bench, ink, 9)
windowSeat(center, right, Tram, coral, 13)
group('platform shelter', parts)

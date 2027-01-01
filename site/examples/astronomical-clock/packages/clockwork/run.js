import { attach, go, keys, mm } from "livwerk"

export const BEAT = 0.6
const RATIO = { idler: -104 / 64, center: -64 / 96 }

const ticks = (from, secs, start, turn) => {
  const n = Math.max(1, Math.round(secs / BEAT))
  return Array.from({ length: n }, (_, i) => [[from + i * BEAT, start + i * turn], [from + i * BEAT + 0.09, start + (i + 1) * turn]]).flat()
}
const finder = (piece) => { const names = Object.keys(piece.joints()); return (name) => names.find((n) => n === name || n.endsWith("." + name)) }

export function engage(clock) {
  const [spring, idler, center] = ["great wheel", "idler", "center"].map((name) => clock.inner(name))
  spring.drives(idler, RATIO.idler)
  idler.drives(center, RATIO.center)
  return clock
}

export function fit(clock, wheel, { at = 0, secs = 0.5, from = mm(26) } = {}) {
  const clear = mm(4.6), half = 180 / 64, t = (k) => at + secs * k
  wheel.hinge("axis")
  keys(wheel, { to: [[t(0), { front: from }], [t(0.45), { front: clear }], [t(0.72), { front: clear }], [t(1), { front: 0 }]] }, { ease: "inout" })
  keys(wheel, { joint: [[t(0), half * 7], [t(0.45), half], [t(0.72), 0]] }, { ease: "inout" })
  attach(wheel, clock.inner("idler"), { at: t(1) })
  engage(clock)
  return wheel
}

export function unfold(piece, { at = 0, secs = 1.6, to = 1, stagger = 0.12, ease = "inout" } = {}) {
  const find = finder(piece)
  for (const [i, planet] of ["mars", "earth", "venus", "mercury"].entries()) {
    const late = to > 0.5 ? i * stagger : (3 - i) * stagger
    go(piece, { at: at + late, for: secs, ease, open: { [find(planet + ".arm")]: to } })
  }
  return piece
}

export function run(clock, { at = 0, secs = 12, winding = 3.6, hours = 1.5, sky = 40, swing = 2.4 } = {}) {
  const find = finder(clock), calm = at + winding, tick = 0.06
  const center = [[at, 0], [at + winding * 0.18, 360 * hours * 0.08], [at + winding * 0.8, 360 * hours * 0.96], [calm, 360 * hours]]
  const great = find("great wheel"), ratio = 96 / 104
  keys(clock, { joint: { [great]: center.map(([t, a]) => [t, a * ratio]) } })
  if (secs > winding) keys(clock, { joint: { [great]: ticks(calm, secs - winding, 360 * hours, tick).map(([t, a]) => [t, a * ratio]) } }, { ease: "linear" })
  const sway = Array.from({ length: Math.ceil(((secs - winding) / BEAT) * 4) + 1 }, (_, i) => {
    const t = (i * BEAT) / 4
    return [calm + t, swing * Math.min(1, t / 1.2) * Math.sin((Math.PI * t) / BEAT)]
  })
  if (secs > winding) keys(clock, { joint: { [find("pendulum")]: sway } })
  const turn = find("sky drive")
  if (turn && sky) keys(clock, { joint: { [turn]: [[at, 0], [at + 1.5, sky * 0.55], [at + secs, sky * (secs - 0.95)]] } })
  return clock
}

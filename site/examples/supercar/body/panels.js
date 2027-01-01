import { group, panel } from "livwerk"
import { makeBody, makeCabin, makeDeck, onto, makeBay, steps, Z } from "./skins.js"
import { makeNose } from "./nose-skin.js"
import * as L from "./seams.js"
import { inset } from "../shape/outline.js"
import { below, honeycomb } from "./honeycomb.js"
import { lines as raw } from "../shape/cuts.js"

export const buildBody = ({ paint, black, glass, mesh, lens = glass, amber = glass, gloss = black, deep = black }) => {
  const car = makeBody()
  const cabin = makeCabin()
  const deck = makeDeck(car, cabin)
  const nose = makeNose(car, onto)
  const bay = makeBay(car)
  const seam = L.splitNose(car, nose)

  const EDGE = { gap: 0.004, hem: 0.014, round: 0.0015, mat: paint, float: true }
  const hole = (l, hem, round, more = {}) => ({ ...l, gap: 0, hem, round, ...more })
  const grow = (l, k) => ({ ...l, gap: -k, hem: 0, round: 0 })

  const one = (l) => ({ ...l, both: false, through: false })
  const pair = (name, skin, o, move) => {
    let a = panel(name, { base: skin, ...o })
    if (move) a = a.shift(move)
    return group(name + " pair", [a, a.clone(name + " right").mirror()], { float: true, through: true })
  }

  const halves = (name, skin, p) => {
    const a = panel(name, { base: skin, ...p })
    return { L: a, R: a.clone(name + " right").mirror() }
  }
  const arch = { gap: 0, hem: 0.03, round: 0.006 }
  const out = {}

  out.hood = panel("hood", {
    base: car,
    ...EDGE,
    hem: 0.006,
    inside: { ...seam.lid, gap: 0.005 },
    outside: [hole(L.vent, 0.02, 0.003), hole(L.house, 0.006, 0.002, { gap: 0.004 })],
  })
  out.fender = panel("front fender", {
    base: car,
    ...EDGE,
    inside: L.side(
      [[-1.4, -0.3], [-1.4, 1.5], [1.25, 1.5], [1.25, -0.3]],
      { through: true, both: false, gap: 0, hem: 0, round: 0 },
    ),
    outside: [
      seam.lid,
      hole(L.house, 0.007, 0.002),
      { ...L.lamp, gap: 0.003 },
      { ...L.wheelF, ...arch },
      { ...L.door, hem: 0.005 },
      seam.top,
      seam.low,
      hole(L.sill, 0.012, 0.002),
      ...L.slots.map((s) => hole(s, 0.007, 0.002)),
    ],
  })
  const doorOuter = halves("door", car, {
    ...EDGE,
    hem: 0.006,
    inside: one(L.door),
    outside: [{ ...one(L.handle), gap: 0.0025, hem: 0.012, round: 0.0015 }, hole(L.house, 0.007, 0.002)],
  })
  out.quarter = panel("rear quarter", {
    base: car,
    ...EDGE,
    inside: L.side(
      [[1.25, -0.3], [1.25, 1.5], [3.9, 1.5], [3.9, -0.3]],
      { through: true, both: false, gap: 0, hem: 0, round: 0 },
    ),
    outside: [
      { ...L.house, hem: 0.01 }, { ...L.wheelR, ...arch }, { ...L.door, hem: 0.005 }, hole(L.sill, 0.012, 0.002),
      { ...L.rump, gap: 0, hem: 0.02, round: 0.005 }, hole(L.bay, 0.055, 0.004), hole(L.gill, 0.03, 0.0025),
      { ...L.fuel, gap: 0.003, hem: 0.012, round: 0.001 },
    ],
  })
  const doorHandle = halves("door handle", car, { gap: 0.0025, hem: 0.008, round: 0.0025, inside: one(L.handle), mat: paint, float: true })
  out.fuel = pair("fuel cap", car, { gap: 0.003, hem: 0.01, round: 0.001, inside: one(L.fuel), mat: paint, float: true })
  out.bay = pair("intake scoop", bay, { gap: 0.004, hem: 0.018, round: 0.002, mat: paint, inside: one(L.bayFace), float: true })
  out.deck = panel("rear deck", {
    base: deck,
    ...EDGE,
    inside: { ...L.deckRim, round: 0.0025 },
    outside: [{ ...L.lidOut, hem: 0.016 }, hole(L.quarterHole, 0.012, 0.0015, { gap: 0.001 }), ...L.fins.map((s) => hole(s, 0.007, 0.002))],
  })
  out.lid = panel("engine cover", {
    base: deck,
    ...EDGE,
    inside: { ...L.lidIn, hem: 0.016 },
    outside: [hole(L.rearGlass, 0.012, 0.0015, { gap: 0.002 })],
  })
  out.roof = panel("roof", {
    base: cabin,
    ...EDGE,
    inside: L.cabinRim,
    outside: [hole(L.shield, 0.012, 0.0015, { gap: 0.002 }), hole(L.sideGlass, 0.005, 0.0015, { gap: 0.001 })],
  })
  out.bumper = panel("front bumper", {
    base: nose,
    ...EDGE,
    hem: 0.007,
    outside: [
      seam.cut, seam.up, { ...L.lamp, gap: 0.003 }, { ...L.wheelF, ...arch }, { ...L.mouth, gap: 0, hem: 0.06, round: 0.006 },
      hole(L.chinCut, 0.012, 0.002), { ...L.marker, gap: 0.0015, hem: 0.01, round: 0.001 },
    ],
  })
  out.marker = pair("side marker", nose, { gap: 0.0015, hem: 0.006, round: 0.002, inside: one(L.marker), mat: amber, float: true })
  out.slotBed = panel("louver bed", { base: car, gap: 0, hem: 0, round: 0, inside: L.slotBed, mat: black, float: true }).shift({ down: 0.034 })
  out.finBed = panel("rear louver bed", { base: deck, gap: 0, hem: 0, round: 0, inside: L.finBed, mat: black, float: true }).shift({ down: 0.034 })
  const top = (x, s) => ({ origin: [x, 3, Z(s)], direction: [0, -1, 0] })
  const twin = (name, o) => {
    const half = honeycomb(name, { mat: mesh, ...o })
    return group(name + " pair", [half, half.clone(name + " right").mirror()], { float: true, through: true })
  }

  const vent = inset(
    raw.plan.vent.map(([s, x]) => [x, s]),
    -0.012,
  )
  out.ventNet = twin("hood vent mesh", { outline: vent, rim: 0.015, place: below(car, top, 0.016) })
  const bar = (s0, x0, x1, tilt, n, step, long) => (x, s) =>
    Math.max(
      ...steps(0, n - 1, n - 1).map((i) => {
        const t = (x - x0) / (x1 - x0)
        const a = s0 + i * step + tilt * t

        return Math.min(s - a, a + long - s, x - x0, x1 - x)
      }),
    )
  out.slotNet = twin("louver mesh", {
    open: bar(-0.25, 0.66, 0.885, 0.067, 5, 0.112, 0.079),
    box: [0.66, -0.25, 0.885, 0.35],
    w: 0.03,
    h: 0.0165,
    wall: 0.0024,
    place: below(car, top, 0.0085),
  })
  out.finNet = twin("rear louver mesh", {
    open: bar(2.44, 0.54, 0.755, 0.07, 5, 0.104, 0.074),
    box: [0.54, 2.44, 0.755, 3.01],
    w: 0.03,
    h: 0.0165,
    wall: 0.0024,
    place: below(deck, top, 0.0085),
  })
  out.gill = pair("gill bed", car, { gap: -0.006, hem: 0, round: 0, inside: one(L.gill), mat: deep, float: true }).shift({ down: 0.022 })
  out.shield = panel("windshield", { base: cabin, gap: 0.002, hem: 0, round: 0, inside: L.shield, mat: glass, float: true })
  const doorGlass = halves("side window", cabin, {
    gap: 0.002,
    hem: 0,
    round: 0,
    inside: one(L.sidePane),
    outside: [{ ...one(L.pillar), gap: 0.0015, hem: 0, round: 0 }],
    mat: glass,
    float: true,
  })
  out.grilleNet = twin("quarter mesh", {
    outline: L.quarterLine,
    rim: 0.006,
    lean: 0.3,
    w: 0.032,
    h: 0.018,
    place: below(deck, (s, y) => ({ origin: [2, y, Z(s)], direction: [-1, 0, 0] }), 0.001),
  })
  const doorPillar = halves("B pillar trim", cabin, {
    gap: 0.0015,
    hem: 0,
    round: 0,
    inside: { ...one(L.pillarIn), gap: 0.003 },
    mat: gloss,
    float: true,
  })
  out.postSeal = pair(
    "B pillar seal",
    cabin,
    { gap: 0, hem: 0, round: 0, inside: one(L.postSeal), mat: gloss, float: true },
    { left: 0.0085, down: 0.0045 },
  )
  out.rearGlass = panel("rear window", { base: deck, gap: 0.002, hem: 0, round: 0, inside: L.rearGlass, mat: glass, float: true })
  out.grille = pair("quarter grille", deck, {
    gap: 0.002,
    hem: 0,
    round: 0,
    inside: one(L.quarterGlass),
    outside: [{ ...one(L.beyond), gap: 0, hem: 0, round: 0 }],
    mat: black,
    float: true,
  }).shift({ down: 0.012 })
  out.lens = pair("headlamp lens", nose, { gap: 0.003, hem: 0, round: 0, inside: one(L.lamp), mat: lens, float: true })
  return {
    ...out,
    seam,
    doors: { L: [doorOuter.L, doorHandle.L, doorGlass.L, doorPillar.L], R: [doorOuter.R, doorHandle.R, doorGlass.R, doorPillar.R] },
    skins: { car, cabin, deck, nose, bay },
  }
}

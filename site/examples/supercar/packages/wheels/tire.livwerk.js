import { cosd, group, lathe, look, sind, solid, words } from "livwerk"
import { sidewall, sizes, specOf, surfaceOf, treadBlocks } from "./tread.js"

export const part = {
  name: "Track tire",
  provide: "vehicle.tire",
  error: 0.07,
  tags: ["wheel", "tire"],
  note: "Axle along up, outer face up, origin at the wheel center",
  params: { ...sizes, aspect: { value: 35, min: 25, max: 65, step: 5, note: "Sidewall height in percent of the width" } },
  goals: { radius: { by: "aspect", note: "Rolling radius" } },
  physics: { density: 1100, friction: 1 },
}

const through = { float: true, through: true }
const carcass = (o, curve, surface) => {
  const { flange: f, half: w, seat, R } = o
  const outer = []

  for (let s = 0; s < curve.length; s += s < w - 8 ? 22 : s < w + 40 ? 4.5 : 7) outer.push(surface.at(0, s, -surface.fade(s)).slice(0, 2))
  outer.push(curve.at(curve.length))
  const bead = [
    [f + 13.5, w + 17.4], [f + 10.5, w + 18], [f + 7.6, w + 17.2], [f + 4.6, w + 13.6], [f + 1.2, w + 12], [f - 4, w + 3], [seat + 2, w - 3.5],
    [seat + 0.4, w - 24],
  ]
  const inner = [[f, w - 14], [f + 22, w - 2], [R - 38, w + 1], [R - 20, w - 8], [R - 13, w - 28]]
  const side = [...outer, ...bead, ...inner]
  const line = [
    ...side,
    ...side
      .slice(1)
      .reverse()
      .map(([r, y]) => [r, -y]),
    side[0],
  ]

  return lathe("carcass", { profile: line.map((p) => p.map((v) => v / 1000)), segs: 128, crease: 35, float: true }).pin([0, 0, 0], {
    by: [0, 0, 0],
    float: true,
  })
}

const lettering = (o, curve) => {
  const spot = (r) => {
    let lo = o.half + 12
    let hi = curve.length

    for (let i = 0; i < 24; i++) curve.at((lo + hi) / 2)[0] > r ? (lo = (lo + hi) / 2) : (hi = (lo + hi) / 2)
    return curve.at(lo)
  }
  const write = (text, deg, share, size) => {
    const [r, y] = spot(o.flange + share * (o.R - o.flange))
    const gap = (size * 0.86 * 180) / Math.PI / r

    return [...text].flatMap((c, i) => {
      if (c === " ") return []
      const a = deg + (i - (text.length - 1) / 2) * gap
      return words("letter", { text: c, size: size / 1000, depth: 0.0018 })
        .mirror()
        .lay("front")
        .center([(r * sind(a)) / 1000, (y + 0.3) / 1000, (r * cosd(a)) / 1000], { spin: a, ...through })
    })
  }
  return [0, 180].flatMap((k) => [write("ORVANE", 90 + k, 0.42, 24), write("TRACKLINE R", k, 0.44, 15), write(o.size, 45 + k, 0.46, 10)]).flat()
}

export default (size) => {
  const o = specOf(size)
  const curve = sidewall(o)
  const surface = surfaceOf(o, curve)

  const rubber = look({ name: "sidewall", color: "#090a0a", rough: 0.6, on: [{ noise: 60, rough: 0.7, mix: 0.4 }] })
  const tread = look({ name: "tread", color: "#0c0c0d", rough: 0.82 })

  return group("tire", [
    carcass(o, curve, surface).look(rubber), solid("tread", { ...treadBlocks(o, surface), crease: 30, ...through }).look(tread),
    group("sidewall lettering", lettering(o, curve), { mat: look({ name: "lettering", color: "#3c3f42", rough: 0.5 }), ...through }),
  ]).measure("radius", o.R / 1000)
}

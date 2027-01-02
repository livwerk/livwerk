import { both, box, cosd, cyl, group, loft, panel, plate, sheet, sind, tube } from "livwerk"
import { spline } from "@livwerk/bodywork/shape/math"
import { Z, steps } from "@livwerk/bodywork/body/skins"
import { honeycomb, slab2 } from "@livwerk/bodywork/body/honeycomb"

export const roofKit = (m, cabin, deck) => {
  const roof = (s, x) => {
    const q = Math.abs(x) < 0.002 ? 0.002 : x
    const ray = (p) => p.raycast({ origin: [q, 3, Z(s)], direction: [0, -1, 0] })
    const h = s < 1.79 ? (ray(cabin) ?? ray(deck)) : (ray(deck) ?? ray(cabin))

    if (!h) throw new Error("roof missed at s=" + s + " x=" + x)
    return h.point[1]
  }
  const wide = spline([[1.14, 0.142], [1.25, 0.164], [1.4, 0.17], [1.6, 0.14], [1.8, 0.093], [2, 0.052], [2.14, 0.032], [2.3, 0.014]])
  const high = spline([[1.14, 0.062], [1.25, 0.066], [1.4, 0.069], [1.6, 0.062], [1.8, 0.047], [2, 0.022], [2.14, 0.006], [2.3, -0.014]])
  const pw = (c) => Math.sign(c) * Math.abs(c) ** 0.72

  const ring = (s, a, inset = 0) => {
    const x = (wide(s) - inset) * pw(sind(a))
    const y = roof(s, x) - 0.004 + (high(s) - inset + 0.004) * pw(cosd(a))

    return [x, y]
  }
  const lean = (s, y, base) => s - 1.15 * (0.066 - (y - base)) * Math.max(0, 1 - (s - 1.185) / 0.3)
  const path = (a, inset, from, to, n) =>
    steps(from, to, n).map((s) => {
      const [x, y] = ring(s, a, inset)
      return [x, y, Z(lean(s, y, roof(s, 0)))]
    })
  const angles = [0, 14, 28, 40, 51, 61, 70, 78, 85, 90]
  const shell = sheet("roof scoop", { lines: angles.map((a) => path(a, 0, 1.185, 1.806, 24)), fit: 0.001, both: true, mat: m.paint, float: true })
  const tailShell = sheet("scoop tail", { lines: angles.map((a) => path(a, 0, 1.812, 2.28, 24)), fit: 0.001, both: true, mat: m.paint, float: true })

  const wallAt = (n, s) => {
    const l = angles.filter((a) => a > 0).map((a) => ring(s, a, 0.0012))
    return plate(n, {
      outline: [
        ...l
          .slice()
          .reverse()
          .map(([x, y]) => [-x, y]),
        ring(s, 0, 0.0012),
        ...l,
        [l.at(-1)[0], l.at(-1)[1] - 0.012],
        [-l.at(-1)[0], l.at(-1)[1] - 0.012],
      ],
      depth: 0.002,
      round: 0,
      mat: m.black,
      float: true,
      through: true,
    }).pin([0, 0, Z(s)], { by: [0, 0, 0], float: true, through: true })
  }
  const inner = sheet("scoop lining", {
    lines: angles.map((a) => path(a, 0.0095, 1.183, 1.31, 8)),
    fit: 0.0008,
    both: true,
    face: "bottom",
    mat: m.gloss,
    float: true,
  })
  const lipLine = [
    ...angles
      .slice()
      .reverse()
      .map((a) => {
        const p = path(a, 0.004, 1.184, 1.2, 1)[0]
        return [-p[0], p[1], p[2]]
      }),
    ...angles.slice(1).map((a) => path(a, 0.004, 1.184, 1.2, 1)[0]),
  ]
  const lip = tube("scoop lip", { path: lipLine, radius: 0.0046, mat: m.gloss, float: true, through: true })
  const bed = panel("scoop floor", {
    base: cabin,
    gap: 0,
    hem: 0,
    round: 0,
    inside: {
      from: "top",
      line: [[-0.13, Z(1.19)], [0.13, Z(1.19)], [0.15, Z(1.42)], [-0.15, Z(1.42)]],
    },
    mat: m.gloss,
    float: true,
  }).shift({ up: 0.0012 })
  const y0 = roof(1.265, 0)
  const net = honeycomb("scoop mesh", {
    outline: steps(-88, 88, 20).map((a) => [(wide(1.265) - 0.01) * pw(sind(a)), (high(1.265) - 0.01) * pw(cosd(a))]),
    mat: m.mesh,
    w: 0.028,
    h: 0.016,
    lean: 0.32,
  }).pin([0, y0, Z(1.265)], { by: [0, 0, 0], float: true, through: true })

  const dark = box("scoop shadow", { size: [0.27, 0.07, 0.02], round: 0 })
    .center([0, y0 + 0.008, Z(1.36)], { float: true, through: true })
    .look(m.deep)
  const crest = spline([[1.6, 0.05], [1.75, 0.057], [1.9, 0.055], [2.05, 0.046], [2.2, 0.033], [2.4, 0.013], [2.5, 0.004], [2.62, -0.004]])
  const top = (s) => roof(s, 0) + crest(s)

  const finOf = (n, a, b, end) => {
    const l = steps(a, b, Math.round((b - a) / 0.036))
    return slab2(
      n,
      [
        ...l.map((s) => [s, top(s)]),
        ...end,
        ...l
          .slice()
          .reverse()
          .filter((_, i) => i % 3 === 0 || i === l.length - 1)
          .map((s) => [s, roof(s, 0) - 0.012]),
      ],
      0,
      0.011,
      { round: 0.0035, mat: m.paint, float: true, through: true },
    )
  }
  const fin = finOf("dorsal fin front", 1.56, 1.806, [])
  const tailFin = finOf("dorsal fin rear", 1.812, 2.5, [[2.54, roof(2.54, 0) - 0.002]])

  return {
    front: group("roof kit", [shell, inner, lip, bed, net, dark, fin, wallAt("scoop bulkhead", 1.803)], { float: true, through: true }),
    tail: [tailShell, tailFin, wallAt("scoop tail bulkhead", 1.815)],
  }
}

export const wingKit = (m, deck) => {
  const prof = []
  const n = 30
  const foil = (t, up) => {
    const c = t * t
    const th = 0.6 * (0.2969 * Math.sqrt(c) - 0.126 * c - 0.3516 * c * c + 0.2843 * c ** 3 - 0.1036 * c ** 4)
    const y = -0.22 * c * (1 - c) + up * th
    const a = -0.17

    return [3.1 + 0.31 * (c * Math.cos(a) + y * Math.sin(a)), 1.166 + 0.31 * (-c * Math.sin(a) + y * Math.cos(a))]
  }

  for (let i = 0; i < n; i++) prof.push(foil(1 - i / n, 1))
  for (let i = 0; i <= n; i++) prof.push(foil(i / n, -1))
  const blade = slab2("wing blade", prof, 0, 1.63, { round: 0, mat: m.carbon, float: true, through: true })
  const gurney = box("gurney flap", { size: [1.62, 0.014, 0.0025], round: 0.0006 })
    .center([0, 1.2265, Z(3.405)], { float: true, through: true })
    .look(m.carbon)
  const end = both((_, k) =>
    slab2(
      "end plate",
      [
        { at: [3.09, 1.095], round: 0.012 }, { at: [3.1, 1.178], round: 0.02 }, { at: [3.145, 1.203], round: 0.015 },
        { at: [3.425, 1.244], round: 0.01 }, { at: [3.442, 1.226], round: 0.008 }, { at: [3.412, 1.13], round: 0.03 },
        { at: [3.35, 1.072], round: 0.04 }, { at: [3.24, 1.028], round: 0.03 }, { at: [3.145, 1.01], round: 0.02 },
      ],
      k * 0.819,
      0.006,
      { mat: m.carbon, float: true, through: true },
    ),
  )
  const bolts = both((_, k) =>
    [[3.2, 1.165], [3.32, 1.186]].map(([s, y]) =>
      cyl("end plate bolt", { radius: 0.0062, height: 0.004, segs: 24, round: 0.0008 })
        .lay(k > 0 ? "left" : "right")
        .center([k * 0.8235, y, Z(s)], { float: true, through: true })
        .look(m.steel),
    ),
  )
  const curve = (pts) => {
    const f = spline(pts.map((p, i) => [i, p]))
    return steps(0, pts.length - 1, 30).map(f)
  }
  const foot = (s) => deck.raycast({ origin: [0.36, 3, Z(s)], direction: [0, -1, 0] }).point[1]
  const neck = both((_, k) => {
    const a = curve([
      [2.612, foot(2.61) + 0.004], [2.65, 0.99], [2.705, 1.072], [2.768, 1.15], [2.85, 1.198], [2.96, 1.213], [3.1, 1.213], [3.215, 1.207],
    ])
    const b = curve([[3.22, 1.196], [3.09, 1.187], [2.965, 1.178], [2.885, 1.15], [2.838, 1.09], [2.803, 1.005], [2.78, foot(2.78) + 0.004]])

    const post = slab2("swan neck", [...a, ...b], k * 0.36, 0.014, { round: 0.003, mat: m.carbon, float: true, through: true })
    const base = [0, 1].map((i) => {
      const s = 2.645 + i * 0.1
      const h = deck.raycast({ origin: [k * 0.36, 3, Z(s)], direction: [0, -1, 0] })

      return both((_, q) => {
        const p = deck.raycast({ origin: [k * 0.36 + q * 0.022, 3, Z(s)], direction: [0, -1, 0] })
        return cyl("mount bolt", { radius: 0.0065, height: 0.006, segs: 6, round: 0.0008 })
          .on(p, { gap: 0.004, float: true, through: true })
          .look(m.steel)
      })
    })
    const shoe = loft("mount foot", {
      sections: [2.6, 2.615, 2.7, 2.785, 2.8].map((s, i) => ({
        at: [k * 0.36, foot(s) + 0.002, Z(s)],
        section: [0.034 * [0.7, 1, 1, 1, 0.7][i], 0.0045],
      })),
      up: [0, 1, 0],
      mat: m.black,
      float: true,
      through: true,
    })
    return [post, base, shoe]
  })
  return group("wing", [blade, gurney, end, bolts, neck], { float: true, through: true })
}

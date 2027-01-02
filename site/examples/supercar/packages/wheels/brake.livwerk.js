import { clamp, cosd, cyl, group, lathe, lerp, look, sind, slab, tube, words } from "livwerk"

export const part = {
  name: "Ceramic brake",
  provide: "vehicle.brake",
  error: 0.1,
  tags: ["wheel", "brake"],
  note: "Axle along up, outer face up, origin at the disc center. The caliper does not turn with the wheel.",
  params: { axle: { value: "front", of: ["front", "rear"] }, accent: { value: "#e9540a", role: "accent", note: "Caliper color" } },
  physics: { density: 2400 },
}

const mm = (v) => v / 1000
const through = { float: true, through: true }

export const sizes = {
  front: { R: 200, r: 128, thick: 36, pistons: [16, 18, 20], pitch: 21, span: 78, bell: 92, back: 43 },
  rear: { R: 195, r: 132, thick: 34, pistons: [19, 21], pitch: 25, span: 60, bell: 94, back: 39 },
}

export default ({ axle, accent }) => {
  const o = sizes[axle]
  const h = o.thick / 2
  const S = o.span / 2
  const wide = h + 36
  const mid = (o.r + o.R) / 2 - 4

  const ceramic = look({
    name: "ceramic",
    color: "#4a4b4d",
    metal: 0.25,
    rough: 0.5,
    on: [{ noise: [0.9, 6], color: "#2f3032", mix: 0.5, turn: 35 }, { noise: [0.8, 5], color: "#74757a", mix: 0.3, turn: 118 }],
  })
  const alloy = look({ name: "brake alloy", color: "#2a2b2e", metal: 1, rough: 0.42 })
  const steel = look({ name: "brake steel", color: "#b9bcc0", metal: 1, rough: 0.28 })
  const paint = look({ name: "caliper", color: accent, metal: 0.1, rough: 0.32, coat: 1, coat_rough: 0.08 })
  const pad = look({ name: "pad", color: "#4a4036", rough: 0.9 })

  const at = (r, y, a) => [mm(r * sind(a)), mm(y), mm(r * cosd(a))]
  const P = (radius, height, round) => ({ radius: mm(radius), height: mm(height), ...(round && { round: mm(round) }) })

  const arc = (r, a0, a1, n) => Array.from({ length: n + 1 }, (_, i) => [mm(r * sind(lerp(a0, a1, i / n))), mm(r * cosd(lerp(a0, a1, i / n)))])
  const dot = (r, a) => Array.from({ length: 8 }, (_, i) => [mm(r * sind(a) + 3.6 * cosd(i * 45)), mm(r * cosd(a) + 3.6 * sind(i * 45))])
  const drilled = Array.from({ length: 12 }, (_, i) =>
    [0, 1, 2, 3, 4].map((k) => dot(o.r + 12 + (k * (o.R - o.r - 24)) / 4, i * 30 + k * 7 + (k % 2 ? 15 : 0))),
  ).flat()
  const level = (name, outline, y0, y1, round, more) =>
    slab(name, { outline, depth: mm(y1 - y0), round: round ? mm(round) : 0, ...more }).pin([0, mm((y0 + y1) / 2), 0], { by: [0, 0, 0], ...through })
  const ring = (name, y0, y1, holes) => level(name, arc(o.R, 0, 356, 89), y0, y1, 0.7, { holes: [arc(o.r, 0, 354, 59).reverse(), ...holes] })
  const disc = group(
    "disc",
    [
      ring("friction ring", h - 12, h, drilled).look(ceramic),
      ring("inner friction ring", -h, 12 - h, []).look(ceramic),
      lathe("vented core", {
        profile: [P(o.r + 4, h - 12), P(o.R - 5, h - 12), P(o.R - 5, 12 - h), P(o.r + 4, 12 - h), P(o.r + 4, h - 12)],
        segs: 64,
      })
        .pin([0, 0, 0], { by: [0, 0, 0], ...through })
        .look(alloy),
      lathe("disc hat", {
        profile: [
          P(36, o.back + 4), P(o.bell - 9, o.back + 4, 3), P(o.bell - 4, o.back, 3), P(o.bell - 2, 4, 3), P(o.r + 9, 3, 1), P(o.r + 9, -3, 1),
          P(o.bell - 8, -3, 3), P(o.bell - 10, o.back - 5, 3), P(36, o.back - 4), P(36, o.back + 4),
        ],
        segs: 72,
      })
        .pin([0, 0, 0], { by: [0, 0, 0], ...through })
        .look(alloy),
      Array.from({ length: 10 }, (_, i) =>
        cyl("bobbin", { radius: mm(6.6), height: mm(4), segs: 12, round: mm(0.6) })
          .center(at(o.r - 8.5, h + 1, i * 36), through)
          .look(steel),
      ),
    ],
    { ...through, spots: { axis: [0, 0, 0] } },
  ).hinge("axis")

  const seats = o.pistons.map((_, i) => (i - (o.pistons.length - 1) / 2) * o.pitch)
  const outline = () => {
    const cap = ((11 / mid) * 180) / Math.PI
    const outer = []
    const inner = []

    for (let i = 0; i <= 48; i++) {
      const a = S * (1 - 2 * (0.5 + 0.5 * cosd((i * 180) / 48)))
      const x = clamp((Math.abs(a) - S + cap) / cap, 0, 1)
      const turn = 11 * (1 - Math.sqrt(1 - x * x))

      const dips = seats.map((q, j) => {
        const w = o.pistons[j] + 9
        const d = (mid * Math.abs(a - q) * Math.PI) / 180
        return d < w ? mid - Math.sqrt(w * w - d * d) : mid + 60
      })
      const ro = o.R + 24 - 6 * (Math.abs(a) / S) ** 5 - turn * 2.1
      const ri = -2.2 * Math.log([mid - 6, ...dips].reduce((s, v) => s + Math.exp(-v / 2.2), 0)) + turn

      outer.push([mm(ro * sind(a)), mm(ro * cosd(a))])
      inner.push([mm(ri * sind(a)), mm(ri * cosd(a))])
    }
    return [...outer, ...inner.reverse()]
  }
  const sector = (r0, r1, a) => [...arc(r1, -a, a, 16), ...arc(r0, -a, a, 16).reverse()]
  const body = [
    level("caliper outer half", outline(), h + 2, wide, 3),
    level("caliper inner half", outline(), -wide, -h - 2, 3),
    ...[1, -1].map((s) =>
      level(
        "caliper bridge",
        sector(o.R + 6, o.R + 19, S * 0.22).map(([x, z]) => {
          const a = s * S * 0.72
          return [x * cosd(a) + z * sind(a), z * cosd(a) - x * sind(a)]
        }),
        -wide + 5,
        wide - 5,
        3,
      ),
    ),
    level("caliper spine", sector(o.R + 7, o.R + 15, S * 0.2), -wide + 5, wide - 5, 3),
    ...seats.map((a, i) =>
      lathe("piston boss", {
        profile: [
          P(0, -7.3), P(o.pistons[i] + 6.4, -7.3), P(o.pistons[i] + 5.6, 3, 2), P(o.pistons[i] + 1.5, 4.5, 1), P(o.pistons[i] + 0.5, 3, 0.8), P(0, 3),
        ],
        segs: 40,
      }).pin(at(mid, wide, a), { by: [0, 0, 0], ...through }),
    ),
  ]
  const script = words("caliper script", { text: "TRACK C", size: mm(11), depth: mm(1.4) })
    .mirror()
    .lay("front")
    .look(look({ name: "caliper white", color: "#f1f1ee", rough: 0.4 }))
    .center(at(o.R + 6, wide + 0.4, 0), through)
  const pads = [1, -1].flatMap((s) => {
    const y = (a, b) => (s > 0 ? [h + a, h + b] : [-h - b, -h - a])
    return [
      level("brake pad", sector(o.r + 3, o.R - 1, S - 9.5), ...y(0.6, 10.6), 1).look(pad),
      level("pad plate", sector(o.r + 1, o.R + 13, S - 8.4), ...y(10.6, 15.6), 0.8).look(alloy),
    ]
  })
  const pipe = tube("bridge pipe", {
    path: [at(o.R + 9, wide - 15, S - 0.5), at(o.R + 12, wide * 0.5, S + 4.8), at(o.R + 12, -wide * 0.5, S + 4.8), at(o.R + 9, -wide + 15, S - 0.5)],
    radius: mm(2.4),
    ...through,
  }).look(steel)
  return group(
    "brake",
    [disc, group("caliper", [group("caliper body", body, { mat: paint, ...through }), script, pads, pipe], through)],
    through,
  )
}

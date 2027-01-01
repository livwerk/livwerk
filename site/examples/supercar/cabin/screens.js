import { cosd, group, sind, solid, words } from "livwerk"

const through = { float: true, through: true }
const canvas = (m, [wide, tall], scale, at) => {
  const layers = new Map()
  const texts = []

  const spot = (x, y, lift = 0) => [(wide / 2 - x) * scale, at[1] + (tall / 2 - y) * scale, at[2] + lift]
  const fill = (color, loop, lift = 1) => {
    if (!layers.has(color)) layers.set(color, { pos: [], tris: [] })
    const { pos, tris } = layers.get(color)
    const base = pos.length
    const area = loop.reduce((s, [x, y], i) => s + x * loop[(i + 1) % loop.length][1] - loop[(i + 1) % loop.length][0] * y, 0)

    pos.push(...loop.map(([x, y]) => spot(x, y, lift * 0.00012)))
    for (let i = 1; i + 1 < loop.length; i++) tris.push(area > 0 ? [base, base + i, base + i + 1] : [base, base + i + 1, base + i])
  }
  const line = (color, points, width = 6, shut = false, lift = 2) => {
    const all = shut ? [...points, points[0]] : points
    for (let i = 1; i < all.length; i++) {
      const [a, b] = [all[i - 1], all[i]]
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1
      const n = [(-(b[1] - a[1]) / l) * width * 0.5, ((b[0] - a[0]) / l) * width * 0.5]
      const e = [((b[0] - a[0]) / l) * width * 0.3, ((b[1] - a[1]) / l) * width * 0.3]

      fill(
        color,
        [
          [a[0] - e[0] + n[0], a[1] - e[1] + n[1]], [b[0] + e[0] + n[0], b[1] + e[1] + n[1]], [b[0] + e[0] - n[0], b[1] + e[1] - n[1]],
          [a[0] - e[0] - n[0], a[1] - e[1] - n[1]],
        ],
        lift,
      )
    }
  }
  const polar = (cx, cy, r, a) => [cx + r * sind(a), cy - r * cosd(a)]
  const arc = (color, cx, cy, r, from, to, width) =>
    line(
      color,
      Array.from({ length: Math.max(3, Math.ceil(Math.abs(to - from) / 9)) + 1 }, (_, i, l) =>
        polar(cx, cy, r, from + ((to - from) * i) / Math.max(3, Math.ceil(Math.abs(to - from) / 9))),
      ),
      width,
    )
  const bar = (color, x, y, w, h, lift) =>
    fill(
      color,
      [[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
      lift,
    )
  const text = (color, x, y, value, size, side = 0) => {
    const t = words("readout", { text: String(value), size: size * scale, depth: 0.0003, mat: color, ...through })
    const w = t.bounds().size[0]

    texts.push(t.center([spot(x, 0)[0] - side * w * 0.5, spot(0, y - size * 0.34)[1], at[2] + 0.0003], through))
  }
  const done = (name) =>
    group(name, [...[...layers].map(([mat, mesh], i) => solid("ink " + (i + 1), { ...mesh, mat, ...through })), ...texts], through)
  return { fill, line, polar, arc, bar, text, done }
}

const tires = (c, m, x, y, k, list) => {
  c.line(
    m.dim,
    [
      [x - 46 * k, y - 150 * k], [x - 20 * k, y - 176 * k], [x + 20 * k, y - 176 * k], [x + 46 * k, y - 150 * k], [x + 56 * k, y + 120 * k],
      [x + 24 * k, y + 148 * k], [x - 24 * k, y + 148 * k], [x - 56 * k, y + 120 * k],
    ],
    4 * k,
    true,
  )
  for (const [sx, sy, heat, load] of list) {
    const px = x + sx * 78 * k
    const py = y + sy * 96 * k

    c.bar(heat > 92 ? m.hot : m.good, px - 15 * k, py - 37 * k, 30 * k, 74 * k)
    c.text(m.white, px + sx * 30 * k, py, heat + "°", 42 * k, sx)
    c.text(m.dim, px + sx * 30 * k, py + 34 * k, load, 26 * k, sx)
  }
}
const heats = [[-1, -1, 86, "1.9"], [1, -1, 88, "1.9"], [-1, 1, 94, "2.0"], [1, 1, 91, "2.0"]]

export const cluster = (m, at) => {
  const c = canvas(m, [1600, 640], 0.25 / 1600, at)
  const [cx, cy, r] = [800, 335, 262]
  const turn = (v) => -125 + v * 25

  c.bar(m.hot, 0, 0, 1600, 8)
  c.arc(m.dim, cx, cy, r + 16, turn(0), turn(9), 5)
  c.arc(m.red, cx, cy, r + 16, turn(9), turn(10), 12)
  c.arc(m.hot, cx, cy, r - 58, turn(0), turn(1.1), 16)
  for (let i = 0; i <= 50; i++)
    c.line(i >= 45 ? m.red : m.white, [c.polar(cx, cy, r, turn(i / 5)), c.polar(cx, cy, r - (i % 5 ? 20 : 40), turn(i / 5))], i % 5 ? 3 : 7)
  for (let v = 0; v <= 10; v++) c.text(v >= 9 ? m.red : m.white, ...c.polar(cx, cy + 15, r - 80, turn(v)), v, 44)
  c.text(m.white, cx, cy + 62, "N", 190)
  c.text(m.white, cx, cy + 168, "0", 92)
  c.text(m.dim, cx, cy + 210, "km/h", 30)
  c.text(m.dim, 250, 72, "TIRES °C", 30)
  tires(c, m, 250, 330, 1.18, heats)
  c.text(m.hot, 1150, 72, "TRACK MODE", 34, 1)
  for (const [i, [name, value, share, color]] of [
    ["LAP", "1:48.62", 0.82, m.hot], ["OIL", "96 °C", 0.6, m.good], ["WATER", "88 °C", 0.52, m.good], ["FUEL", "47 L", 0.64, m.hot],
  ].entries()) {
    const y = 150 + i * 100
    c.text(m.dim, 1150, y, name, 30, 1)
    c.text(m.white, 1540, y, value, 44, -1)
    c.bar(m.frit, 1150, y + 14, 390, 7)
    c.bar(color, 1150, y + 14, 390 * share, 7, 2)
  }
  c.text(m.dim, 1150, 575, "10:24", 40, 1)
  c.text(m.dim, 1540, 575, "22 °C", 40, -1)
  return c.done("cluster display")
}

export const center = (m, at) => {
  const c = canvas(m, [1160, 1532], 0.193 / 1160, at)
  c.text(m.white, 56, 84, "10:24", 56, 1)
  c.text(m.dim, 1104, 84, "22 °C", 42, -1)
  c.bar(m.dim, 0, 118, 1160, 3)
  for (const [i, name] of ["ROAD", "SPORT", "TRACK"].entries()) {
    const on = i === 2
    c.bar(on ? m.hot : m.frit, 56 + i * 359, 160, 330, 96)
    c.text(on ? m.frit : m.white, 221 + i * 359, 226, name, 46)
  }
  tires(c, m, 310, 620, 1.42, heats)
  c.text(m.dim, 850, 370, "WING 12°", 40)
  c.fill(m.dim, [[690, 470], [770, 424], [870, 412], [1010, 430], [900, 446], [780, 462]])
  c.line(
    m.dim,
    [[800, 450], [770, 510]],
    7,
  )
  c.line(
    m.dim,
    [[900, 440], [890, 510]],
    7,
  )
  for (const r of [150, 100, 50]) c.arc(m.dim, 850, 690, r, 0, 360, 4)
  c.line(
    m.dim,
    [[685, 690], [1015, 690]],
    3,
  )
  c.line(
    m.dim,
    [[850, 525], [850, 855]],
    3,
  )
  c.fill(
    m.hot,
    Array.from({ length: 16 }, (_, i) => c.polar(892, 660, 18, i * 22.5)),
    3,
  )
  c.text(m.white, 850, 900, "0.6 G", 40)
  for (const [i, [name, value]] of [["BEST", "1:47.90"], ["LAST", "1:48.62"], ["DOWNFORCE", "+38%"]].entries()) {
    c.text(m.dim, 230 + i * 350, 1030, name, 34)
    c.text(i ? m.white : m.hot, 230 + i * 350, 1104, value, 66)
  }
  c.bar(m.dim, 56, 960, 1048, 3)
  c.bar(m.dim, 56, 1150, 1048, 3)
  c.line(
    m.hot,
    Array.from({ length: 41 }, (_, i) => [56 + i * 26.2, 1250 - 44 * Math.sin(i * 0.46) - 22 * Math.sin(i * 1.1 + 1)]),
    7,
  )
  c.text(m.white, 180, 1470, "21.5", 74)
  c.text(m.white, 980, 1470, "22.0", 74)
  for (const a of [0, 120, 240])
    c.line(
      m.white,
      [[580, 1442], [580 + 46 * sind(a + 30), 1442 - 46 * cosd(a + 30)], [580 + 62 * sind(a - 6), 1442 - 62 * cosd(a - 6)]],
      9,
    )
  return c.done("center display")
}

const signs = {
  lift: [
    [[30, 118], [290, 118]], [[62, 104], [108, 82], [148, 50], [216, 50], [252, 84], [278, 104]], [[90, 62], [90, 14], [72, 34]],
    [[90, 14], [108, 34]],
  ],
  wing: [[[50, 74], [160, 44], [280, 42], [180, 62], [50, 74]], [[110, 66], [92, 126]], [[220, 52], [214, 126]]],
  sound: [
    [[60, 62], [100, 62], [148, 24], [148, 136], [100, 98], [60, 98], [60, 62]], [[178, 52], [192, 80], [178, 108]],
    [[206, 32], [230, 80], [206, 128]],
  ],
  lamp: [
    [[170, 24], [112, 44], [92, 80], [112, 116], [170, 136], [170, 24]],
    ...[40, 67, 94, 121].map((y) => [[196, y], [270, y]]),
  ],
  hazard: [[[160, 18], [262, 132], [58, 132], [160, 18]], [[160, 56], [208, 112], [112, 112], [160, 56]]],
  lock: [[[96, 72], [224, 72], [224, 136], [96, 136], [96, 72]], [[122, 72], [122, 40], [160, 16], [198, 40], [198, 72]], [[160, 96], [160, 114]]],
  phone: [[[38, 30], [54, 30], [60, 50], [50, 58], [72, 80], [80, 70], [99, 76], [99, 94], [84, 98], [48, 74], [32, 40], [38, 30]]],
  louder: [[[30, 50], [46, 50], [66, 32], [66, 96], [46, 78], [30, 78], [30, 50]], [[88, 50], [88, 78]], [[74, 64], [102, 64]]],
  beam: [
    [[66, 36], [40, 46], [34, 64], [40, 82], [66, 92], [66, 36]],
    ...[44, 64, 84].map((y) => [[78, y], [100, y]]),
  ],
  softer: [[[30, 50], [46, 50], [66, 32], [66, 96], [46, 78], [30, 78], [30, 50]], [[76, 64], [102, 64]]],
  mode: [
    [[64, 26], [64, 62]],
    Array.from({ length: 11 }, (_, i) => [64 + 36 * sind(38 + i * 28.4), 64 - 36 * cosd(38 + i * 28.4)]),
  ],
  radio: [[[36, 84], [92, 84], [92, 48], [36, 48], [36, 84]], [[46, 48], [82, 28]], [[66, 60], [82, 60]], [[66, 72], [82, 72]]],
  pit: [[[44, 98], [44, 32], [74, 32], [90, 50], [74, 68], [44, 68]]],
  wipe: [[[28, 88], [46, 66], [64, 60], [82, 66], [100, 88]], [[64, 100], [84, 52]]],
}
export const icon = (m, name, [w, h], at, color = m.white) => {
  const box = signs[name].flat().some(([x]) => x > 128) ? [320, 160] : [128, 128]
  const c = canvas(m, box, Math.min(w / box[0], h / box[1]) * 0.9, at)

  signs[name].forEach((l) => c.line(color, l, box[0] > 200 ? 11 : 9))
  return c.done(name + " sign")
}

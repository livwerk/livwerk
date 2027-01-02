import { add, clay, dice, linear, mix, sender, unit } from "@livwerk/clay"

const { cos, PI, sin } = Math
const send = sender("trim", { thread: { "surf.rough": 0.62, "surf.sheen": [0.12, 0.09, 0.05] } })
const shade = (color, k) => linear(color).map((x) => x * k)

export function tassel({ length = 0.045, width = 0.022, color = "#c0903f", threads = 110, seed = 1 } = {}) {
  const m = clay(), { between, roll } = dice(seed), head = width * 0.3, neck = width * 0.2, top = -head * 0.35, tie = top - head * 1.75
  const ring = (r, y, thick, tone) => m.tube(Array.from({ length: 21 }, (_, i) => [r * cos((i / 20) * 2 * PI), y, r * sin((i / 20) * 2 * PI)]), () => thick, 6, () => shade(color, tone), undefined, true)
  m.tube([[0, 0.002, 0], [0, top - head * 0.3, 0]], () => width * 0.11, 8, () => shade(color, 0.7))
  for (let i = 0; i < 34; i++) {
    const a = (i / 34) * 2 * PI, tone = between(0.75, 1.15)
    m.tube(Array.from({ length: 10 }, (_, k) => { const t = k / 9, r = k === 9 ? neck : head * sin(0.25 + t * 2.3); return [r * cos(a + 0.5 * t), top - head * (1 - cos(0.25 + t * 2.3)) * 0.98, r * sin(a + 0.5 * t)] }), () => head * 0.13, 5, () => shade(color, tone))
  }
  for (let i = 0; i < 4; i++) ring(neck * 1.12, tie - i * width * 0.05, width * 0.032, 0.62)
  for (let i = 0; i < threads; i++) {
    const a = i * 2.39996, out = Math.sqrt((i + 0.5) / threads), far = (width / 2) * out * between(0.86, 1), bow = between(-0.12, 0.12), tone = between(0.62, 1.2) * (0.55 + 0.45 * out), end = -length + (1 - roll() ** 2) * 0.0025
    m.tube(Array.from({ length: 8 }, (_, k) => { const t = k / 7, r = neck * 0.95 * out * (1 - t) + far * t ** 0.62; return [r * cos(a + bow * t * 3), tie + (end - tie) * t, r * sin(a + bow * t * 3)] }), (t) => width * 0.021 * (1 - 0.35 * t), 5, (t) => shade(color, tone * (0.8 + 0.3 * t)))
  }
  return send("tassel", [["threads", m, "thread"]])
}

export function braid(points, { radius = 0.003, colors = ["#c0903f"], strands = 8, pitch = 6, sides = 5 } = {}) {
  const m = clay(), far = [0]
  for (let i = 1; i < points.length; i++) far.push(far[i - 1] + Math.hypot(...add(points[i], points[i - 1], -1)))
  const long = far.at(-1), turn = radius * pitch, steps = Math.ceil((long / turn) * strands * 1.5), way = unit(add(points.at(-1), points[0], -1)), side = unit([way[1] + way[2], -way[0], -way[0]]), up = [way[1] * side[2] - way[2] * side[1], way[2] * side[0] - way[0] * side[2], way[0] * side[1] - way[1] * side[0]]
  const on = (s) => { const next = far.findIndex((x) => x > s), i = next < 0 ? points.length - 2 : Math.max(0, next - 1); return mix(points[i], points[i + 1], (s - far[i]) / (far[i + 1] - far[i])) }
  for (let j = 0; j < strands; j++) {
    const hand = j % 2 ? 1 : -1, from = (j * 2 * PI) / strands, tone = shade(colors[j % colors.length], 1)
    m.tube(Array.from({ length: steps + 1 }, (_, i) => {
      const s = (long * i) / steps, a = from + (hand * 2 * PI * s) / turn, r = radius * (0.66 + 0.15 * hand * sin((strands / 2) * a + (hand * PI) / 2))
      return add(add(on(s), side, r * cos(a)), up, r * sin(a))
    }), () => radius * 0.3, sides, () => tone)
  }
  return send("braid", [["cord", m, "thread"]])
}

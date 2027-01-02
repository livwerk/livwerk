import { add, clay, dice, linear, mix, sender, unit } from "@livwerk/clay"

const { cos, PI, sin } = Math
const send = sender("trim", { thread: { "surf.rough": 0.62, "surf.sheen": [0.12, 0.09, 0.05] } })
const shade = (color, k) => linear(color).map((x) => x * k)

export function tassel({ length = 0.045, width = 0.022, color = "#c0903f", threads = 110, seed = 1, detail = 1 } = {}) {
  const m = clay(), { between, roll } = dice(seed), fine = detail >= 0.7, many = fine ? threads : Math.round(threads * 0.4), fat = fine ? 1 : 1.6, head = width * 0.3, neck = width * 0.2, top = -head * 0.35, tie = top - head * 1.75
  const ring = (r, y, thick, tone, n = fine ? 20 : 10) => m.tube(Array.from({ length: n + 1 }, (_, i) => [r * cos((i / n) * 2 * PI), y, r * sin((i / n) * 2 * PI)]), () => thick, fine ? 6 : 4, () => shade(color, tone), undefined, true)
  m.tube([[0, 0.002, 0], [0, top - head * 0.3, 0]], () => width * 0.11, 8, () => shade(color, 0.7))
  for (let i = 0, n = fine ? 34 : 18; i < n; i++) {
    const a = (i / n) * 2 * PI, tone = between(0.75, 1.15)
    m.tube(Array.from({ length: fine ? 10 : 6 }, (_, k, last = fine ? 9 : 5) => { const t = k / last, r = k === last ? neck : head * sin(0.25 + t * 2.3); return [r * cos(a + 0.5 * t), top - head * (1 - cos(0.25 + t * 2.3)) * 0.98, r * sin(a + 0.5 * t)] }), () => head * 0.13 * (fine ? 1 : 1.8), fine ? 5 : 3, () => shade(color, tone))
  }
  for (let i = 0; i < 4; i++) ring(neck * 1.12, tie - i * width * 0.05, width * 0.032, 0.62)
  for (let i = 0; i < many; i++) {
    const a = i * 2.39996, out = Math.sqrt((i + 0.5) / many), far = (width / 2) * out * between(0.86, 1), bow = between(-0.12, 0.12), tone = between(0.62, 1.2) * (0.55 + 0.45 * out), end = -length + (1 - roll() ** 2) * 0.0025
    m.tube(Array.from({ length: fine ? 8 : 5 }, (_, k, last = fine ? 7 : 4) => { const t = k / last, r = neck * 0.95 * out * (1 - t) + far * t ** 0.62; return [r * cos(a + bow * t * 3), tie + (end - tie) * t, r * sin(a + bow * t * 3)] }), (t) => width * 0.021 * fat * (1 - 0.35 * t), fine ? 5 : 3, (t) => shade(color, tone * (0.8 + 0.3 * t)))
  }
  return send("tassel", [["threads", m, "thread"]])
}

export function braid(points, { radius = 0.003, colors = ["#c0903f"], strands = 8, pitch = 6, detail = 1 } = {}) {
  const m = clay(), far = [0]
  for (let i = 1; i < points.length; i++) far.push(far[i - 1] + Math.hypot(...add(points[i], points[i - 1], -1)))
  const long = far.at(-1), turn = radius * pitch, steps = Math.ceil((long / turn) * strands * (detail >= 0.7 ? 1.5 : 0.75)), sides = detail >= 0.7 ? 5 : 3, way = unit(add(points.at(-1), points[0], -1)), side = unit([way[1] + way[2], -way[0], -way[0]]), up = [way[1] * side[2] - way[2] * side[1], way[2] * side[0] - way[0] * side[2], way[0] * side[1] - way[1] * side[0]]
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

import { solid } from "livwerk"

const put = ({ at, axes = [[1, 0, 0], [0, 1, 0], [0, 0, 1]] }, p) => [0, 1, 2].map((k) => at[k] + axes[0][k] * p[0] + axes[1][k] * p[1] + axes[2][k] * p[2])

const merged = (name, list, { pos, tris }, mat, scale) => {
  const all = { pos: [], tris: [], mat, float: true }
  for (const one of list) {
    const n = all.pos.length, s = scale(one)
    for (const p of pos) all.pos.push(put(one, p.map((x, k) => x * s[k])))
    for (const t of tris) all.tris.push(t.map((i) => i + n))
  }
  return solid(name, all)
}

const BOX = (() => {
  const pos = [], tris = []
  for (let k = 0; k < 3; k++) for (const s of [-0.5, 0.5]) {
    const n = pos.length, [u, v] = [(k + 1) % 3, (k + 2) % 3]
    for (const [a, b] of [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]) { const p = [0, 0, 0]; p[k] = s; p[u] = a; p[v] = b; pos.push(p) }
    tris.push(...(s > 0 ? [[n, n + 1, n + 2], [n, n + 2, n + 3]] : [[n, n + 2, n + 1], [n, n + 3, n + 2]]))
  }
  return { pos, tris }
})()

const BALL = (() => {
  const rows = 6, cols = 10, pos = [[0, -1, 0]], tris = []
  for (let i = 1; i < rows; i++) for (let k = 0; k < cols; k++) { const a = (Math.PI * i) / rows, b = (2 * Math.PI * k) / cols; pos.push([Math.sin(a) * Math.sin(b), -Math.cos(a), Math.sin(a) * Math.cos(b)]) }
  const top = pos.push([0, 1, 0]) - 1, at = (i, k) => 1 + (i - 1) * cols + (k % cols)
  for (let k = 0; k < cols; k++) {
    tris.push([0, at(1, k + 1), at(1, k)], [top, at(rows - 1, k), at(rows - 1, k + 1)])
    for (let i = 1; i < rows - 1; i++) tris.push([at(i, k), at(i, k + 1), at(i + 1, k + 1)], [at(i, k), at(i + 1, k + 1), at(i + 1, k)])
  }
  return { pos, tris }
})()

export const boxes = (name, list, mat) => merged(name, list, BOX, mat, (o) => o.size)
export const beads = (name, list, mat) => merged(name, list, BALL, mat, (o) => [o.radius, o.radius, o.radius])

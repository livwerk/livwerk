import { solid } from "livwerk"

const { sin, cos, abs, floor, hypot, min, max, sqrt, sign, tan, PI } = Math

export const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
export const mul = (a, k) => [a[0] * k, a[1] * k, a[2] * k]
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const unit = (a, or = [0, 1, 0]) => { const l = hypot(...a); return l > 1e-9 ? mul(a, 1 / l) : or }
export const mix = (a, b, t) => add(a, sub(b, a), t)
export const smooth = (a, b, x) => { const t = min(1, max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t) }

export const dice = (seed) => {
  let s = (seed * 2654435761) >>> 0
  return () => {
    s = (s + 0x6d2b79f5) >>> 0
    let t = Math.imul(s ^ (s >>> 15), 1 | s)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const hash = (x, y, z) => {
  let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 2147483629)) | 0
  h = Math.imul(h ^ (h >>> 13), 1274126177)
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296
}
export const noise = (x, y = 0, z = 0) => {
  const i = floor(x), j = floor(y), l = floor(z), [u, v, w] = [x - i, y - j, z - l].map((t) => t * t * (3 - 2 * t))
  const at = (a, b, c) => hash(i + a, j + b, l + c), m = (a, b, t) => a + (b - a) * t
  return m(m(m(at(0, 0, 0), at(1, 0, 0), u), m(at(0, 1, 0), at(1, 1, 0), u), v), m(m(at(0, 0, 1), at(1, 0, 1), u), m(at(0, 1, 1), at(1, 1, 1), u), v), w)
}
export const fbm = (x, y = 0, z = 0, octaves = 4) => {
  let sum = 0, amp = 0.5, all = 0
  for (let k = 0; k < octaves; k++) { sum += amp * noise(x, y, z + k * 17); all += amp; amp *= 0.5; x *= 2.03; y *= 2.03; z *= 2.03 }
  return sum / all
}

export const grid = (nu, nv, fn, { uv = (u, v) => [u, v], color, flip = false } = {}) => {
  const m = { pos: [], uv: [], color: color ? [] : null, tris: [] }
  for (let j = 0; j <= nv; j++) for (let i = 0; i <= nu; i++) {
    const u = i / nu, v = j / nv
    m.pos.push(fn(u, v))
    m.uv.push(uv(u, v))
    if (color) m.color.push(color(u, v))
  }
  for (let j = 0; j < nv; j++) for (let i = 0; i < nu; i++) {
    const a = j * (nu + 1) + i, b = a + 1, c = a + nu + 1, d = c + 1
    m.tris.push(...(flip ? [a, c, b, b, c, d] : [a, b, c, b, d, c]))
  }
  return m
}

export const turned = (line, { segs = 72, arc = 360, from = 0 } = {}) => {
  const run = [0]
  for (let i = 1; i < line.length; i++) run.push(run[i - 1] + hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]))
  const wide = max(...line.map((p) => p[0])), at = (v) => line[Math.round(v * (line.length - 1))]
  return grid(segs, line.length - 1, (u, v) => { const [r, y] = at(v), a = ((from + arc * u) * PI) / 180; return [max(1e-5, r) * sin(a), y, max(1e-5, r) * cos(a)] }, { uv: (u, v) => [(u * wide * arc * PI) / 180, run[Math.round(v * (line.length - 1))]] })
}

export const curve2 = (p, per = 8) => {
  const at = (i) => p[max(0, min(p.length - 1, i))], out = []
  for (let i = 0; i + 1 < p.length; i++) for (let k = 0; k < per; k++) {
    const t = k / per, [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)]
    out.push(b.map((_, j) => 0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t * t * t)))
  }
  return [...out, p[p.length - 1]]
}

export const pose = ({ at = [0, 0, 0], yaw = 0, pitch = 0, roll = 0, scale = 1 } = {}) => {
  const [cy, sy, cp, sp, cr, sr] = [yaw, yaw, pitch, pitch, roll, roll].map((a, i) => (i % 2 ? sin : cos)((a * PI) / 180))
  return ([x, y, z]) => {
    [x, y] = [x * cr - y * sr, x * sr + y * cr];
    [y, z] = [y * cp - z * sp, y * sp + z * cp];
    [x, z] = [x * cy + z * sy, z * cy - x * sy]
    return [at[0] + x * scale, at[1] + y * scale, at[2] + z * scale]
  }
}
export const placed = (m, o) => { const f = typeof o === "function" ? o : pose(o); return { ...m, pos: m.pos.map(f) } }

export const join = (list) => {
  const out = { pos: [], uv: [], color: list.some((m) => m.color) ? [] : null, tris: [] }
  for (const m of list) {
    const base = out.pos.length
    for (let i = 0; i < m.pos.length; i++) { out.pos.push(m.pos[i]); out.uv.push(m.uv[i]); if (out.color) out.color.push(m.color ? m.color[i] : [1, 1, 1]) }
    for (const t of m.tris) out.tris.push(base + t)
  }
  return out
}

export const skin = (name, meshes, mat, crease = 60) => {
  const m = join([].concat(meshes))
  return solid(name, { pos: m.pos, tris: m.tris, uv: m.uv, ...(m.color ? { color: m.color.map((c) => c.map((x) => min(1, max(0, x)))) } : {}) }, { crease, mat })
}

const steps = (h, r, n, seg) => {
  const core = h - r, line = []
  for (let i = 0; i < seg; i++) line.push(-core - r * tan((PI / 4) * (1 - i / seg)))
  for (let i = 0; i <= n; i++) line.push(-core + (2 * core * i) / n)
  for (let i = 1; i <= seg; i++) line.push(core + r * tan((PI / 4) * (i / seg)))
  return line
}
export const softbox = (size, { r = 0.04, seg = 5, cuts = [16, 4, 16], bend = (p) => p } = {}) => {
  const h = size.map((s) => s / 2), lines = h.map((x, k) => steps(x, r, cuts[k], seg)), faces = []
  for (const [k, s] of [[0, 1], [0, -1], [1, 1], [1, -1], [2, 1], [2, -1]]) {
    const a = (k + 1) % 3, b = (k + 2) % 3, A = lines[a], B = lines[b]
    faces.push(grid(A.length - 1, B.length - 1, (u, v) => {
      const q = [0, 0, 0]
      q[k] = s * h[k]
      q[a] = A[Math.round(u * (A.length - 1))]
      q[b] = B[Math.round(v * (B.length - 1))]
      const inner = q.map((x, i) => max(-(h[i] - r), min(h[i] - r, x)))
      return bend(add(inner, unit(sub(q, inner)), r))
    }, { flip: s < 0, uv: (u, v) => [A[Math.round(u * (A.length - 1))] + 0.37 * k, B[Math.round(v * (B.length - 1))] + (s > 0 ? 0 : 0.61)] }))
  }
  return join(faces)
}

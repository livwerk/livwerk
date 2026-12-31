import { atan2d, cosd, sind } from "livwerk"
import { range } from "./geometry.js"

const MM = 0.001

export const oval = (across, deep, level) => {
  const steps = 2000, walked = [0]
  const point = (a) => [across * sind(a), deep * cosd(a)]
  for (let i = 1; i <= steps; i++) {
    const [x, z] = point((180 * i) / steps), [u, v] = point((180 * (i - 1)) / steps)
    walked.push(walked[i - 1] + Math.hypot(x - u, z - v))
  }
  const angle = (s) => {
    const far = Math.abs(s)
    let lo = 0, hi = steps
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1
      if (walked[mid] < far) lo = mid
      else hi = mid
    }
    const t = (far - walked[lo]) / (walked[hi] - walked[lo] || 1)
    return (Math.sign(s) * 180 * (lo + t)) / steps
  }
  const at = (s, y, out) => {
    const a = angle(s), [x, z] = point(a), n = Math.hypot(deep * sind(a), across * cosd(a))
    const nx = (deep * sind(a)) / n, nz = (across * cosd(a)) / n
    return { at: [-(x + nx * out) * MM, y * MM + level, (z + nz * out) * MM], spin: atan2d(-nx, nz) }
  }
  return {
    half: walked[steps],
    at,
    section: (inset = 0) => range(96, (i) => [(across - inset) * MM * cosd(i * 3.75), (deep - inset) * MM * sind(i * 3.75)]),
  }
}

export const flip = (m, place) => ({
  pos: m.pos.map(place ?? (([x, y, z]) => [-x * MM, y * MM, z * MM])),
  tris: m.tris.map(([a, b, c]) => [a, c, b]),
})

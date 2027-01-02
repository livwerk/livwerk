import type { Triple } from '../setting'

export interface Clouds {
  cover: number
  base: number
  height: number
  size: number
  density: number
  fray: number
  veil: number
  seed: number
}

export interface Air {
  kind: 'air'
  sun: { azimuth: number; up: number; power: number; tint: Triple }
  haze: number
  ozone: number
  ground: number
  stars: number
  clouds: Clouds
  fog: { density: number; base: number; height: number; patch: number }
  wind: { from: number; speed: number; gust: number }
}

export const clear: Air = {
  kind: 'air',
  sun: { azimuth: -35, up: 38, power: 5, tint: [1, 1, 1] },
  haze: 1,
  ozone: 1,
  ground: 0.25,
  stars: 0,
  clouds: { cover: 0.38, base: 900, height: 1100, size: 2400, density: 1, fray: 0.35, veil: 0.35, seed: 0 },
  fog: { density: 0, base: 0, height: 12, patch: 0.5 },
  wind: { from: 250, speed: 4, gust: 0.4 },
}

const RAD = Math.PI / 180

export function toward(azimuth: number, up: number): Triple {
  const c = Math.cos(up * RAD)
  return [Math.sin(azimuth * RAD) * c, Math.sin(up * RAD), Math.cos(azimuth * RAD) * c]
}

export const moonlit: Air = {
  ...clear,
  sun: { azimuth: 40, up: 42, power: 0.5, tint: [0.62, 0.76, 1] },
  stars: 1,
  clouds: { ...clear.clouds, cover: 0.06, veil: 0.1 },
}

export function drift(wind: Air['wind']): [number, number] {
  return [-Math.sin(wind.from * RAD) * wind.speed, -Math.cos(wind.from * RAD) * wind.speed]
}

const RAY = [5.802e-3, 13.558e-3, 33.1e-3], OZONE = [0.65e-3, 1.881e-3, 0.085e-3]

export const veiled = ({ cover, density }: Air['clouds']) => {
  const k = Math.min(1, Math.max(0, (cover - 0.55) / 0.4)) * Math.min(1, density)
  return 1 - 0.94 * k * k * (3 - 2 * k)
}

export function sunlight(air: Air): Triple {
  const mu = Math.sin(Math.max(air.sun.up, -4) * RAD), r = 6360.05, far = -r * mu + Math.sqrt(r * r * (mu * mu - 1) + 6460 ** 2)
  const depth = [0, 0, 0]
  let t = 0
  for (let i = 0; i < 48; i++) {
    const next = far * ((i + 1) / 48) ** 2, at = (t + next) / 2, dt = next - t
    const h = Math.max(Math.sqrt(r * r + at * at + 2 * r * mu * at) - 6360, 0)
    for (let k = 0; k < 3; k++) depth[k]! += dt * (RAY[k]! * Math.exp(-h / 8) + 4.44e-3 * air.haze * Math.exp(-h / 1.2) + OZONE[k]! * air.ozone * Math.max(0, 1 - Math.abs(h - 25) / 15))
    t = next
  }
  const dusk = Math.min(1, Math.max(0, (air.sun.up + 1) / 2)) * veiled(air.clouds)
  return depth.map((d, k) => Math.exp(-d) * air.sun.tint[k]! * air.sun.power * dusk) as Triple
}

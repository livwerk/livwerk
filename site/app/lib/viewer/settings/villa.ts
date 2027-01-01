import { clear } from '../live/air/air'
import type { Setting } from '../live/setting'

export const villa: Setting = {
  name: 'villa',
  sky: { ...clear, sun: { azimuth: -30.5, up: 33.4, power: 5.4, tint: [1, 0.98, 0.95] }, clouds: { ...clear.clouds, cover: 0.34 } },
  environment: 1,
  sun: { at: [-10, 14, 21], target: [0, 2, 4], color: 0xffe3ba, power: 4.5, reach: 15, depth: 60, follow: false, levels: 1, bias: 0.008, normalBias: 1.6 },
  fill: { sky: 0xfff5e6, ground: 0xf1cba6, power: 0.25 },
  bounce: { from: [1, 1.3, 4], color: 0xffe9c6, power: 0 },
  lamps: [
    { at: [3.68, 0.96, 6.35], color: 0xff8b39, power: 4, reach: 3.2 },
    { at: [-0.4, 4.18, 3.3], color: 0xffd79f, power: 8, reach: 7 },
  ],
  haze: { color: 0xc6dcf5, density: 0 },
  floor: null,
  occlusion: { radius: 0.62, thickness: 0.42, amount: 0.86 },
  glow: { power: 0.14, radius: 0.35, from: 1.4 },
  turf: null,
  sea: null,
  rooms: { low: [-14, -0.4, -9], high: [15, 7.6, 15] },
  mist: { density: 0.01, reach: 60, power: 1 },
  mirror: { reach: 8, thickness: 0.12, power: 1 },
  optics: { aperture: 0, shutter: 0 },
  tone: 'filmic',
  exposure: 1.04,
  adapt: { low: 0.75, high: 2, key: 0.19 },
  surfaces: { poolWater: { opacity: 0.65, envMapIntensity: 2.5 } },
  views: {
    living: { eye: [-5.45, 1.55, -0.75], look: [0.6, 1.6, 4.3], lens: 19 },
    hearth: { eye: [-0.35, 1.2, 3.45], look: [3.2, 1.05, 6.05], lens: 32 },
    parlour: { eye: [2.9, 1.5, 6.6], look: [-0.9, 0.75, 1.6], lens: 27 },
    table: { eye: [0.75, 0.95, 3.95], look: [-0.2, 0.56, 2.6], lens: 45 },
    terrace: { eye: [-9.6, 1.5, 22.6], look: [2.2, 3, 8], lens: 24 },
  },
  lens: 19,
  camera: { near: 0.065, far: 16000, closest: 0.1, farthest: 75 },
}

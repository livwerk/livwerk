import { atan2d, render } from "livwerk"

const sun = (eye, look, azimuth, up) => ({ left: azimuth - atan2d(eye[0] - look[0], eye[2] - look[2]), up })
const take = (name, { eye, look, sunAt = [-32, 33], ...more }) => () => render("architecture", { name, eye, look, key: sun(eye, look, ...sunAt), size: [2400, 1500], spp: 256, ...more })

export default {
  living: take("living", { eye: [5.45, 1.55, -0.75], look: [-0.6, 1.6, 4.3], lens: 19, exposure: 1.75, glow: 2.4 }),
  hearth: take("hearth", { eye: [0.35, 1.2, 3.45], look: [-3.2, 1.05, 6.05], lens: 32, exposure: 1.35, glow: 1.6 }),
  parlour: take("parlour", { eye: [-2.9, 1.5, 6.6], look: [0.9, 0.75, 1.6], lens: 27, exposure: 1.3, glow: 4 }),
  table: take("table", { eye: [-0.75, 0.95, 3.95], look: [0.2, 0.56, 2.6], lens: 45, f: 4, exposure: 1.5, glow: 1.6 }),
  terrace: take("terrace", { eye: [9.6, 1.5, 22.6], look: [-2.2, 3, 8], lens: 24, sunAt: [-62, 7], light: 0.3, glow: 6, exposure: 1.3, back: "#e8b796" }),
}

import { clay, fbm, linear, mix, noise, params, scale, send, smooth } from "./mesh.js"

export const part = {
  name: "Reef rock",
  provide: "reef.rock",
  note: "A pitted boulder with crusts of algae and sponge. Origin on the ground, a quarter lies below",
  params: params(1.2, "#6f6a5e", { tall: { value: 0.7, min: 0.25, max: 2.2, note: "Height divided by size" }, crust: { value: 0.6, min: 0, max: 1, note: "How much grows on it" }, growth: { value: "#a8577c", role: "crust" } }),
  physics: { density: 2400, friction: 0.9 },
}

const { abs, cos, PI, round, sin, sqrt } = Math

export default ({ size, seed, detail, color, tall, crust, growth }) => {
  const m = clay(), stone = linear(color), pink = linear(growth), ochre = [0.42, 0.27, 0.07], green = [0.11, 0.17, 0.07], R = size / 2, s = seed * 13.7
  m.grid(round(56 * sqrt(detail)), round(104 * sqrt(detail)), (v, u, put) => {
    const e = PI * v, a = 2 * PI * u, d = [sin(e) * cos(a), cos(e), sin(e) * sin(a)], big = fbm(d[0] * 1.3 + s, d[1] * 1.3, d[2] * 1.3, 3), crag = 1 - abs(fbm(d[0] * 2.2, d[1] * 3.4 + s, d[2] * 2.2, 3)) * 2.4, fine = fbm(d[0] * 11, d[1] * 11, d[2] * 11 + s, 2), pit = smooth(0.34, 0.62, noise(d[0] * 5.5 + s, d[1] * 5.5, d[2] * 5.5))
    const k = R * (1 + 0.42 * big + 0.13 * crag + 0.022 * fine - 0.07 * pit), y = d[1] * k * 2 * tall, patch = smooth(0.12, 0.32, fbm(d[0] * 2.6 + 7, d[1] * 2.6 + s, d[2] * 2.6, 2) + 0.5 * crust - 0.22), which = noise(d[0] * 1.9 + s, d[1] * 1.9, d[2] * 1.9 + 4), coat = which > 0.16 ? pink : which > -0.16 ? green : ochre
    put([d[0] * k, y * 0.5 + R * tall * 0.3, d[2] * k], scale(mix(scale(stone, 0.75 + 0.5 * fine + 0.25 * crag), coat, patch * crust), (1 - 0.62 * pit) * (0.72 + 0.28 * smooth(-0.6, 0.5, d[1]))))
  }, true)
  return send("rock", [["rock", m, "matte", { crease: 75 }]])
}

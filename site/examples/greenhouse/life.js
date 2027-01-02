import { animate, ball, cosd, group, limb, look, rand, sind, solid } from "livwerk"

const wing = (name, s, [near, far, back], size) => {
  const line = name === "fore" ? [[0, 0], [0.16, 0.42], [0.55, 0.92], [0.98, 1], [1, 0.72], [0.82, 0.3], [0.42, 0.04]] : [[0, 0], [0.42, 0.02], [0.84, -0.16], [0.86, -0.5], [0.62, -0.86], [0.34, -0.72], [0.1, -0.3]]
  const mid = name === "fore" ? [0.5, 0.42] : [0.46, -0.34], at = ([x, z], lift = 0) => [s * x * size, lift * size, z * size], edge = line.map((p) => p.map((v, k) => mid[k] + (v - mid[k]) * 0.84))
  const fan = (l) => l.slice(1, -1).map((_, i) => (s > 0 ? [0, i + 1, i + 2] : [0, i + 2, i + 1]))
  const skin = (color) => look({ name: "wing " + color, color, rough: 0.7, two_sided: true, soft: 0.5 })
  return [solid(name + " rim", { pos: line.map((p) => at(p)), tris: fan(line), mat: skin(back), float: true }), solid(name + " field", { pos: edge.map((p) => at(p, 0.006)), tris: fan(edge), mat: skin(name === "fore" ? near : far), float: true }), solid(name + " under", { pos: edge.map((p) => at(p, -0.006)), tris: fan(edge).map(([a, b, c]) => [a, c, b]), mat: skin(far), float: true })]
}

const dark = look({ name: "body", color: "#231c18", rough: 0.9 })
export const butterfly = (name, colors, size = 0.05) => {
  const body = limb("body", { path: [[0, 0, -0.5 * size], [0, 0.03 * size, 0], [0, 0, 0.55 * size]], radius: [0.03 * size, 0.07 * size, 0.045 * size], mat: dark }), head = ball("head", { radius: 0.065 * size, mat: dark }).center([0, 0.02 * size, 0.62 * size])
  const feel = [-1, 1].map((s) => limb("feeler", { path: [[s * 0.02 * size, 0.05 * size, 0.64 * size], [s * 0.2 * size, 0.2 * size, 1.05 * size]], radius: 0.008 * size, mat: dark }))
  const sides = [-1, 1].map((s) => group(s > 0 ? "left wing" : "right wing", [...wing("fore", s, colors, size), ...wing("hind", s, colors, size)], { float: true }))
  return { whole: group(name, [body, head, ...feel, ...sides], { float: true }), sides }
}

export const flight = ({ whole, sides }, { home, wide, tall, secs, seed }) => {
  const k = (i) => 1 + Math.floor(3 * rand(seed * 11 + i)), p = (i) => 360 * rand(seed * 7 + i), turn = 360 / secs
  const spot = (t) => [home[0] + wide[0] * (0.7 * sind(turn * t + p(0)) + 0.3 * sind(turn * (k(0) + 1) * t + p(1))), home[1] + tall * (0.6 * sind(turn * k(1) * t + p(2)) + 0.4 * sind(turn * (k(2) + 2) * t + p(3))), home[2] + wide[1] * (0.7 * cosd(turn * t + p(0)) + 0.3 * cosd(turn * (k(3) + 1) * t + p(4)))]
  whole.at(spot(0), { float: true })
  const start = spot(0)
  animate(whole, (t) => { const a = spot(t), b = spot(t + 0.05), [dx, dy, dz] = a.map((v, i) => v - start[i]); return { to: { left: dx, up: dy, front: dz }, spin: Math.atan2(b[0] - a[0], b[2] - a[2]) * 180 / Math.PI } })
  sides.forEach((side, i) => animate(side, (t) => ({ lean: { [i ? "right" : "left"]: -(28 + 52 * sind(360 * Math.round(7 * secs) / secs * t + p(5))) } })))
}

export const resting = ({ whole, sides }, at, spin, secs) => {
  whole.at(at, { spin, float: true })
  sides.forEach((side, i) => animate(side, (t) => ({ lean: { [i ? "right" : "left"]: -(38 + 34 * sind(360 * 2 / secs * t)) } })))
}

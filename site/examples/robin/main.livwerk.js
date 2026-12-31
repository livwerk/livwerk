import { ball, both, cone, limb, look, params, tube, union } from "livwerk"

const { plump, look: turn, breast, back } = params({
  plump: { value: 1, min: 0.8, max: 1.3, note: "How round the body is" },
  look: { value: 18, min: -40, max: 40, unit: "deg", note: "Which way the head looks" },
  breast: { value: "#d4582a", note: "Breast color" },
  back: { value: "#80664c", note: "Feather color" },
})

const feather = look({ color: back, rough: 0.85, on: { noise: [3, 12], color: "#5a4433", mix: 0.45 } })
const dark = look({ color: "#2b241f", rough: 0.45 })

const body = ball("body", { radius: [0.05 * plump, 0.053, 0.064] }).center([0, 0.1, 0])
const head = ball("head", { radius: 0.037 }).center([0, 0.16, 0.026])
const tail = limb("tail", { path: [[0, 0.1, -0.045], [0, 0.088, -0.1], [0, 0.082, -0.15]], radius: [0.026, 0.017, 0.012], flat: 0.35, up: [0, 1, 0] })
const bird = union("robin", body, head, tail, { blend: 0.02, mat: feather })

ball("bib", { radius: [0.036 * plump, 0.047, 0.03] }).look({ color: breast, rough: 0.8 }).center([0, 0.122, 0.0395], { through: true })
ball("belly", { radius: [0.036 * plump, 0.032, 0.042] }).look({ color: "#efe6d6", rough: 0.85 }).center([0, 0.077, 0.0225], { through: true })

const face = head.front.turn({ left: turn })
cone("beak", { radius: 0.0075, height: 0.026 }).look({ color: "#3a3029", rough: 0.4 }).on(face.turn({ down: 4 }), { sink: 0.004 })
both((side) => ball("eye", { radius: 0.0066 }).look({ color: "#0f0d0c", rough: 0.08, coat: 1 })
  .on(face.turn({ [side]: 42, up: 14 }), { sink: 0.0088 }))

both((side) => limb("wing", { path: [[0, 0.122, 0.03], [0, 0.1, -0.02], [0, 0.083, -0.08]], radius: [0.014, 0.027, 0.006], flat: 0.35, up: [1, 0, 0] })
  .look({ color: "#5f4a38", rough: 0.85 }).shift({ [side]: 0.046 * plump }))

const branch = limb("branch", { path: [[-0.17, 0.022, 0.01], [-0.05, 0.016, 0], [0.07, 0.02, 0.004], [0.19, 0.036, -0.01]], radius: [0.013, 0.011, 0.009, 0.005] }).look({ color: "#6d5542", rough: 0.9, on: { noise: [4, 30], bump: 0.8, color: "#4a392c", mix: 0.5 } })
both((side) => tube("leg", { path: [body.bottom.turn({ [side]: 22 }), branch.along(side === "left" ? 0.58 : 0.44)], radius: 0.0024, through: true }).look(dark))

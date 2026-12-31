import { around, ball, box, cosd, cyl, look, params } from "livwerk"

const { fins, height, radius, wave, peaks, timber, light } = params({
  fins: { value: 44, min: 12, max: 72, step: 1, note: "How many fins" },
  height: { value: 0.26, min: 0.14, max: 0.42, unit: "m", note: "Height of the light" },
  radius: { value: 0.1, min: 0.06, max: 0.16, unit: "m", note: "Radius of the ring of fins" },
  wave: { value: 0.5, min: 0, max: 0.8, note: "How deep the wave cuts" },
  peaks: { value: 3, min: 1, max: 8, step: 1, note: "Crests around the ring" },
  timber: { value: "#b8673a", note: "Fin color" },
  light: { value: "#ffcf8c", note: "Light color" },
})

const dark = look({ color: "#24323b", rough: 0.32, coat: 0.3 })
const base = cyl("base", { radius: radius + 0.02, height: 0.016, round: 0.005, mat: dark })
const core = cyl("core", { radius: radius * 0.76, height, round: 0.004 })
  .look({ color: "#fff1dc", rough: 0.6, glow: { color: light, power: 1.4 } })
  .on(base)
const cap = cyl("cap", { radius: radius * 0.84, height: 0.012, round: 0.004, mat: dark }).on(core)
ball("knob", { radius: 0.012 }).look({ color: "#d9a662", metal: 1, rough: 0.25 }).on(cap)

around({ count: fins, radius }, (at, i) => {
  const dip = wave * (0.5 - 0.5 * cosd((360 * peaks * i) / fins))
  box("fin", { size: [0.007, height * (1 - dip), 0.022], round: 0.003 })
    .look({ color: timber, rough: 0.5, each: { color: 0.08 } })
    .on(base, at)
})

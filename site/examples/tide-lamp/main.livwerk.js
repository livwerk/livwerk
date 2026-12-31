import { params } from "livwerk"
import Lamp, { part } from "./lamp.livwerk.js"
import PetalDial from "./petal-dial.livwerk.js"

const { finish, ...size } = params({
  finish: { value: "walnut", of: ["walnut", "porcelain", "dusk"], note: "Which edition" },
  width: part.params.width,
  rise: part.params.rise,
  count: part.params.count,
  tide: part.params.tide,
})

const Porcelain = Lamp.derive({
  timber: "#c79568", lacquer: "#193f46", trim: "#dbaf70", light: "#ffe5b6",
  slots: { dial: PetalDial },
})
const Dusk = Lamp.theme({ wood: "#5a3136", accent: "#3d2036", hardware: "#e0a06a" }).derive({ light: "#ff9a63" })

const editions = { walnut: Lamp, porcelain: Porcelain, dusk: Dusk }
editions[finish](size)

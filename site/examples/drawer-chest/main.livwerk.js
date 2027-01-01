import { box, budget, mm, params } from "livwerk"
import Chest from "./chest.livwerk.js"
import CupPull from "./cup-pull.livwerk.js"
import DropPull from "./drop-pull.livwerk.js"

const { inside, drawers, open } = params({
  inside: { value: 0.42, min: 0.3, max: 0.9, unit: "m", note: "Clear width you need in a drawer" },
  drawers: { value: 3, min: 1, max: 5, step: 1, note: "Drawers in each chest" },
  open: { value: 0.45, min: 0, max: 1, note: "How far one drawer of each chest is open" },
})

budget({ near: 1.6, file: "8MB" })
const Fitted = Chest.derive({ drawers, goals: { drawerWidth: { min: inside } } })
const brass = Fitted()
const painted = Fitted({ timber: "#c29a66", paint: "#56705f", slots: { pull: CupPull } })
const walnut = Fitted({ timber: "#6b442c", slots: { pull: DropPull } })

const step = brass.width + mm(130)
const row = [painted, brass, walnut]
row.forEach((chest, i) => chest.at([(1 - i) * step, 0, 0]))
row.forEach((chest, i) => chest.opened("drawer#" + Math.min(i + 1, drawers), open))

const linen = ["#e7dcc8", "#b9c4bd", "#c98f6b"]
const drawer = brass.inner("drawer#" + Math.min(2, drawers) + ".box")
linen.forEach((color, i) =>
  box("linen", { size: [0.12, mm(26), 0.2], round: mm(9), mat: { color, rough: 0.95, sheen: 0.2 }, key: i + 1 })
    .on(drawer.wall("bottom"), { left: (1 - i) * 0.13, front: 0.02 }))

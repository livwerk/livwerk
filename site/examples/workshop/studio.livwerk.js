import { budget } from "livwerk"
import Clock from "@livwerk/clockwork"
import Cord from "@livwerk/workshop/cord"
import Striker from "@livwerk/workshop/striker"
import { on } from "./main.livwerk.js"

export const clock = Clock({ hour: 10, minute: 9 }).at(on([0, 0, 0]), { by: "origin" })
export const striker = Striker({ time: 2.45 }).at(on([0.2, 0, 0.03]), { by: "origin" })
export const pull = Cord({ from: on([-0.33, 1.05, 0.17]), to: on([-0.33, 0.135, 0.22]) })
budget({ file: "15MB" })

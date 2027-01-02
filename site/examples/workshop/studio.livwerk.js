import { budget } from "livwerk"
import Clock from "@livwerk/clockwork"
import { mat } from "./main.livwerk.js"

export const clock = Clock({ hour: 10, minute: 9 }).on(mat)
budget({ file: "15MB" })

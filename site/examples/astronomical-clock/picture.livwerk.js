import { render } from "livwerk"
import Clock from "@livwerk/clockwork"

const clock = Clock({ hour: 10, minute: 9 })
const common = { spp: 64, key: { left: 50, up: 42 }, back: "#d9d4cb" }
render("studio", { ...common, name: "whole", size: [640, 800], from: { left: -22, up: 8 }, frame: 0.9, lens: 80 })
render("studio", { ...common, name: "train", size: [800, 640], look: clock.inner("idler wheel"), from: { left: -18, up: 6 }, frame: 0.42, lens: 90 })
render("studio", { ...common, name: "sky", size: [640, 480], look: clock.inner("planetarium"), from: { left: -25, up: 16 }, frame: 0.8, lens: 90 })

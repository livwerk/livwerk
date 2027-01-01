import { film, params, shot } from "livwerk"
import Clock, { fit, IDLER, run, unfold } from "@livwerk/clockwork"
import Wheel from "@livwerk/clockwork/wheel"

const { width } = params({ width: { value: 960, min: 320, max: 1920, step: 320, unit: "px" } })
const clock = Clock({ hour: 10, minute: 9, complete: false, unfolded: 0 })
const wheel = Wheel(IDLER).named("idler wheel").connect(clock.inner("idler").socket("wheel"))
fit(clock, wheel, { at: 0.9 })
run(clock, { at: 1.4, secs: 8.6 })
unfold(clock, { at: 3.2 })
film({ size: [width, Math.round((width * 9) / 16)], fps: 24 })
shot(2.8, { look: wheel, from: { left: -34, up: 8 }, frame: 0.3, lens: 70, to: { from: { left: -22, up: 6 }, frame: 0.38 } })
shot(7.2, { look: clock, from: { left: -24, up: 7 }, frame: 0.95, lens: 70, to: { from: { left: 14, up: 10 } } })

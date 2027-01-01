import { film, params, shot } from "livwerk"
import Clock, { fit, IDLER, run, unfold } from "@livwerk/clockwork"
import Wheel from "@livwerk/clockwork/wheel"

const { width } = params({ width: { value: 960, min: 320, max: 1920, step: 320, unit: "px" } })
const clock = Clock({ hour: 10, minute: 9, complete: false, unfolded: 0 })
const wheel = Wheel(IDLER).named("idler wheel").connect(clock.inner("idler").socket("wheel"))
fit(clock, wheel, { at: 0.9 })
run(clock, { at: 1.4, secs: 8.6 })
unfold(clock, { at: 2.6 })
film({ size: [width, Math.round((width * 9) / 16)], fps: 24 })
shot(10, { look: clock, from: { left: -24, up: 7 }, frame: 0.92, lens: 70, to: { from: { left: 14, up: 10 } } })

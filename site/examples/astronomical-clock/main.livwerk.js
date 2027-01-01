import { params } from "livwerk"
import Clock from "@livwerk/clockwork"

const { hour, minute, unfolded, complete } = params({
  hour: { value: 10, min: 0, max: 11, step: 1, note: "Hour" },
  minute: { value: 9, min: 0, max: 59, step: 1, note: "Minute" },
  unfolded: { value: 1, min: 0, max: 1, note: "Unfold the planets" },
  complete: { value: true, note: "Turn off to take out one wheel" },
})
Clock({ hour, minute, unfolded, complete })

import { cyl, group, lathe, mm, wood } from "livwerk"
import Dial from "./dial.livwerk.js"
import { bob, escapeWheel, pallets, pendulum, REST } from "./escapement.js"
import Mainspring from "./mainspring.livwerk.js"
import Planetarium from "./planetarium.livwerk.js"
import { engage } from "./run.js"
import { aim, hand, plinth, skeleton } from "./structure.js"
import { distance, mesh, place } from "./teeth.js"
import Wheel from "./wheel.livwerk.js"

export const part = {
  name: "Astronomical clock",
  provide: "clock.astronomical",
  note: "A skeleton clock: spring, going train, deadbeat escapement, pendulum of 0.6 s per beat and a planetarium",
  params: {
    hour: { value: 10, min: 0, max: 11, step: 1 },
    minute: { value: 9, min: 0, max: 59, step: 1 },
    complete: { value: true, note: "false leaves out the wheel between spring and hands; the clock stands still" },
    unfolded: { value: 1, min: 0, max: 1, note: "Arms of the planetarium" },
    timber: { value: "#5b3623", role: "wood" },
    night: { value: { color: "#0d1c3f", rough: 0.3, metal: 0.25, coat: 0.7, coat_rough: 0.1 }, role: "enamel" },
    brass: { value: { color: "#d8a64c", metal: 1, rough: 0.22 }, role: "wheel" },
    frame: { value: { color: "#c99a4a", metal: 1, rough: 0.42 }, role: "frame", note: "Satin, so that the polished wheels stand out" },
    steel: { value: { color: "#2b4a86", metal: 1, rough: 0.22 }, role: "blued" },
    ruby: { value: { color: "#9c0f2c", rough: 0.08, coat: 1 }, role: "jewel" },
  },
  slots: { idler: { type: "mechanism.wheel", note: "The wheel between spring and hands", match: { teeth: 64, module: 0.0014, bore: 0.006, pin: 0.009 } }, sky: { type: "mechanism.planetarium", note: "Stands on the crown" } },
}

export { engage, fit, run, unfold } from "./run.js"

export const IDLER = { teeth: 64, module: 0.0014, bore: 0.006, pin: 0.009 }
const DRIVE = { module: 0.0014, thick: 0.0035 }, GREAT = { ...DRIVE, teeth: 104 }, CENTER = { ...DRIVE, teeth: 96 }
const SECOND = { teeth: 100, module: 0.00065 }, THIRD = { teeth: 100, module: 0.0006 }, LEAVES = 10
const QUICK = { teeth: 16, module: 0.00075 }, MINUTE = { teeth: 48, module: 0.00075 }, SLOW = { teeth: 16, module: 0.0006 }, HOUR = { teeth: 64, module: 0.0006 }

export default ({ hour, minute, complete, unfolded, timber, night, brass, frame, steel, ruby }, { idler: Idler = Wheel.derive(IDLER), sky: Sky = Planetarium }) => {
  const oak = wood({ color: timber }), length = pendulum(1.2), beat = mm(24)
  const pivot = [0, mm(430)], escape = [0, mm(430) - beat * Math.SQRT2], center = [0, mm(340)]
  const d1 = distance(SECOND, { teeth: LEAVES }), d2 = distance(THIRD, { teeth: LEAVES }), rise = escape[1] - center[1]
  const along = (d1 ** 2 - d2 ** 2 + rise ** 2) / (2 * rise), third = [-Math.sqrt(d1 ** 2 - along ** 2), center[1] + along]
  const toward = { idler: 138, great: 236 }, idler = place(center, distance(CENTER, IDLER), toward.idler), great = place(idler, distance(IDLER, GREAT), toward.great)
  const angle = (a, b) => (Math.atan2(a[0] - b[0], b[1] - a[1]) * 180) / Math.PI
  const phases = { center: 0 }
  phases.idler = mesh(CENTER, IDLER, toward.idler, phases.center)
  phases.great = mesh(IDLER, GREAT, toward.great, phases.idler)
  phases.thirdLeaves = mesh(SECOND, { teeth: LEAVES }, angle(center, third), 0)
  phases.escapeLeaves = mesh(THIRD, { teeth: LEAVES }, angle(third, escape), phases.thirdLeaves)

  const arbor = (name, r, back, front, mat = steel) => cyl(name, { radius: mm(r), height: mm(front - back), round: mm(0.3), mat }).lay("front").center([0, 0, mm((front + back) / 2)])
  const wheel = (name, o, z, finish = brass) => Wheel({ ...o, finish }).named(name).pin([0, 0, mm(z)], { by: [0, 0, 0] })
  const pinion = (module, phase, from, to) => wheel("pinion", { teeth: LEAVES, module, thick: mm(to - from), bore: mm(2), spokes: 0, phase }, (from + to) / 2, steel)
  const turning = (name, [x, y], kids) => group(name, kids, { spots: { axis: kids[0].axis } }).pin([x, y, 0], { by: [0, 0, 0] }).hinge("axis")

  const pins = [0, 120].map((a) => place([0, 0], IDLER.pin, phases.idler + a))
  const springs = turning("great wheel", great, [
    arbor("arbor", 2.4, -38, 9), wheel("wheel", { ...GREAT, bore: mm(5), spokes: 6, phase: phases.great }, 9),
    Mainspring({ brass, steel }).pin([0, 0, mm(13)], { by: "seat" }),
  ])
  const stub = turning("idler", idler, [
    arbor("arbor", 3, -3, 12.5), cyl("flange", { radius: mm(13), height: mm(2.4), round: mm(0.4), mat: brass }).lay("front").center([0, 0, mm(6.05)]),
    ...pins.map(([x, y], i) => cyl("driving pin", { key: i + 1, radius: mm(1.1), height: mm(6), round: mm(0.3), mat: steel }).lay("front").center([x, y, mm(8.4)])),
  ])
  stub.socket("wheel", { holes: [[0, 0], ...pins].map(([x, y]) => [x, y, mm(7.25)]), facing: "front", bore: mm(6), size: [mm(90), mm(94)], note: "64 teeth, module 1.4 mm" })
  const minutes = turning("center", center, [
    arbor("arbor", 2, -38, 31), wheel("wheel", { ...CENTER, bore: mm(4), spokes: 6, phase: phases.center }, 9),
    wheel("second wheel", { ...SECOND, thick: mm(2), bore: mm(4), spokes: 5 }, -10), wheel("cannon pinion", { ...QUICK, thick: mm(3.4), bore: mm(4), spokes: 0 }, 15.5, steel),
    aim(hand("minute hand", mm(57), mm(2.1), steel, "minute", mm(2)), minute * 6, mm(29.4)),
  ])
  const thirds = turning("third arbor", third, [arbor("arbor", 1.2, -36, 3), pinion(SECOND.module, phases.thirdLeaves, -14, -6), wheel("wheel", { ...THIRD, thick: mm(1.8), bore: mm(2.4), spokes: 5, phase: phases.thirdLeaves }, -18)])
  const escaping = turning("escape arbor", escape, [arbor("arbor", 1.1, -36, 3), pinion(THIRD.module, phases.escapeLeaves, -22, -14), aim(escapeWheel({ teeth: 30, radius: beat, thick: mm(1.8), bore: mm(2.2), mat: brass }), REST - 6, mm(-27))])
  const swinging = turning("pendulum", pivot, [arbor("arbor", 1.4, -46, 3), ...pallets({ radius: beat, thick: mm(2.4), steel, ruby }).map((p) => p.shift({ back: mm(27) })), ...bob({ length, radius: mm(30), z: mm(-43), brass, steel })])
  const offset = distance(QUICK, MINUTE), reverse = place(center, offset, 215)
  const works = turning("minute wheel", reverse, [
    arbor("arbor", 1.6, 12, 22), wheel("wheel", { ...MINUTE, thick: mm(1.6), bore: mm(3.2), spokes: 4, phase: mesh(QUICK, MINUTE, 215, 0) }, 15.5),
    wheel("pinion", { ...SLOW, thick: mm(3), bore: mm(3.2), spokes: 0, phase: mesh(QUICK, MINUTE, 215, 0) }, 19.8, steel),
  ])
  const hours = turning("hour hand", center, [
    lathe("pipe", { profile: [[mm(2.2), 0], [mm(3.4), 0], [mm(3.4), mm(8)], [mm(2.2), mm(8)], [mm(2.2), 0]], mat: brass }).lay("front").pin([0, 0, mm(18.6)], { by: "origin" }),
    wheel("wheel", { ...HOUR, thick: mm(1.6), bore: mm(6.8), spokes: 4, phase: mesh(SLOW, HOUR, 35, mesh(QUICK, MINUTE, 215, 0)) }, 19.8),
    aim(hand("hour hand", mm(39), mm(2.8), steel, "hour", mm(3.4)), (hour + minute / 60) * 30, mm(26.4)),
  ])
  minutes.drives(thirds, -SECOND.teeth / LEAVES)
  minutes.drives(works, -QUICK.teeth / MINUTE.teeth)
  thirds.drives(escaping, -THIRD.teeth / LEAVES)
  works.drives(hours, -SLOW.teeth / HOUR.teeth)

  const bones = skeleton({ center, escape, pivot, third, great, idler, reverse, night, brass: frame, polish: brass, steel, ruby })
  const stand = plinth({ oak, brass })
  const sky = Sky({ unfolded, brass, steel, scale: 1.25 }).at([0, mm(470), mm(-16)])
  const filled = complete ? [Idler().named("idler wheel").connect(stub.socket("wheel"))] : []
  const dial = Dial({ brass }).pin([center[0], center[1], mm(21)], { by: [0, 0, 0] })
  const clock = group("clock", [stand, ...bones, springs, stub, ...filled, minutes, thirds, escaping, swinging, works, hours, dial, sky])
  return complete ? engage(clock) : clock
}

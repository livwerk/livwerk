import { cosd, group, sind } from "livwerk"
import { finish } from "./finish.js"
import { buildBody } from "@livwerk/bodywork/body/panels"
import { foot } from "@livwerk/bodywork/body/skins"
import { lamps } from "@livwerk/bodywork/body/headlamps"
import { frits } from "@livwerk/bodywork/body/frits"
import { FRONT, REAR, frontBay, frontLid, lift, rearBay, rearLid, strut } from "@livwerk/bodywork/body/hoods"
import { noseKit } from "./aero/front.js"
import { sideKit } from "./aero/sides.js"
import { roofKit, wingKit } from "./aero/roof.js"
import { tailKit, underKit } from "./aero/rear.js"
import { tub } from "./cabin/tub.js"
import { dash, pedals } from "./cabin/dash.js"
import { steering } from "./cabin/steering.js"
import { belts, seat } from "./cabin/seats.js"
import { doorInner, grip, poseDoor } from "./cabin/doors.js"
import { trims } from "./cabin/trims.js"
import { engine } from "./engine/bay.js"

const through = { float: true, through: true }
const swing = ([s, y], deg) => {
  const z = 1.35 - s - REAR.at[2]
  const h = y - REAR.at[1]

  return [1.35 - (REAR.at[2] + z * cosd(deg) + h * sind(deg)), REAR.at[1] + h * cosd(deg) - z * sind(deg)]
}

export const chassis = ({ paint, accent }) => {
  const m = finish({ paint, accent })
  return { m, body: buildBody(m) }
}

export const aero = ({ m, body }) => {
  const { car, deck, nose } = body.skins
  noseKit(m, nose)
  tailKit(m, deck, car)
  underKit(m, car)
  wingKit(m, deck)
  lamps(m, nose)
}

export const interior = ({ m, body }) => {
  const { cabin, deck } = body.skins
  tub(m, cabin, deck)
  dash(m, cabin)
  steering(m)
  pedals(m)
  trims(m, cabin)
  for (const side of [-1, 1]) {
    seat(m, side)
    belts(m, side)
  }
}

export const doors = ({ m, body }, angle) => {
  const { car, cabin } = body.skins
  const { mirrors } = sideKit(m, car, cabin)
  const card = group("left door card", doorInner(m, cabin).list, through)

  for (const side of [1, -1]) {
    const key = side > 0 ? "L" : "R"
    const [skin, handle, ...panes] = body.doors[key]
    const inner = side > 0 ? card : card.clone("right door card").mirror()

    poseDoor([skin, ...grip(m, side, handle), ...panes, ...mirrors[key], inner], side, angle)
  }
}

export const hoods = ({ m, body }, front, rear) => {
  const { cabin, deck } = body.skins
  const roof = roofKit(m, cabin, deck)
  const glass = frits(m, cabin, deck)

  engine(m, deck)
  rearBay(m, body.skins)
  lift("engine cover", rearLid(m, body, body.skins, roof.tail, glass.rear), REAR, rear)
  strut("gas strut", m, { ...REAR.strut, lid: swing(REAR.strut.lid, rear) })
  frontBay(m, body, body.skins, foot)
  lift("front hood", frontLid(m, body, body.skins), FRONT, front)
}

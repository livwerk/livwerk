import { budget, params } from "livwerk"
import shots from "./shots.livwerk.js"
import wallsOf from "./shell/walls.livwerk.js"
import glazing from "./shell/glazing.livwerk.js"
import stairs, { galleryRail } from "./shell/stairs.livwerk.js"
import { downlights, downstairs, livingCeiling, livingPanelling, topCeiling, upstairs } from "./shell/floors.livwerk.js"
import { frontDoor, innerDoors } from "./shell/doors.livwerk.js"
import exterior from "./shell/exterior.livwerk.js"
import dining from "./dining/index.livwerk.js"
import music, { upperDrapes } from "./music/index.livwerk.js"
import living from "./living/index.livwerk.js"
import pool from "./garden/pool.livwerk.js"
import planting from "./garden/planting.livwerk.js"
import { grass, islands, lawn, ocean } from "./garden/land.livwerk.js"

const P = params({
  shot: { value: "living", of: Object.keys(shots), note: "Camera" },
  seats: { value: 3, min: 2, max: 4, step: 1, note: "Main sofa seats" },
  cushions: { value: "#1f2c3d", note: "Accent cushions" },
  rings: { value: 3, min: 1, max: 3, step: 1, note: "Pendant rings" },
  drapes: { value: 0.62, min: 0.5, max: 5.1, unit: "m", note: "Curtain width" },
  plants: { value: true, note: "Floor plants" },
  windows: { value: true, note: "Glazing" },
  only: { value: "all", of: ["all", "shell", "living", "dining", "music", "garden"], note: "Build section" },
})
budget({ near: 1.6, side: 1024 })
const on = (k) => P.only === "all" || P.only === k

if (on("shell")) {
  wallsOf()
  if (P.windows) glazing()
  downstairs()
  upstairs()
  topCeiling()
  livingCeiling()
  livingPanelling()
  downlights()
  stairs()
  galleryRail()
  frontDoor()
  innerDoors()
  exterior()
}
if (on("living")) living(P)
if (on("dining")) dining()
if (on("music")) {
  music()
  upperDrapes()
}
if (on("garden")) {
  pool()
  lawn()
  grass([-24, 26, 20.5, 26], 9000)
  planting()
  ocean()
  islands()
}
shots[P.shot]()

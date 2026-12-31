import { group, lathe, tube } from "livwerk"

export default (mat) => {
  const wall = lathe("wall", { profile: [
    { radius: 0, height: 0 }, { radius: 0.02, height: 0 }, { radius: 0.031, height: 0.03 }, { radius: 0.034, height: 0.055 },
    { radius: 0.031, height: 0.055 }, { radius: 0.028, height: 0.03 }, { radius: 0.017, height: 0.005 }, { radius: 0, height: 0.005 },
  ], curve: true, mat })
  const ear = tube("ear", { path: [[0.031, 0.045, 0], [0.05, 0.043, 0], [0.047, 0.022, 0], [0.029, 0.02, 0]], radius: 0.0032, mat })
  return group("cup", [wall, ear])
}

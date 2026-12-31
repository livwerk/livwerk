export const storey = 3.6, ceiling = 3.2, attic = 6.8, roof = 7.2, sea = -34

export const rooms = {
  living: { x0: -5, z0: -1, x1: 6, z1: 8, y: 0, top: attic },
  hall: { x0: -5, z0: -8, x1: 6, z1: -1, y: 0, top: ceiling },
  dining: { x0: 6, z0: 1, x1: 13, z1: 8, y: 0, top: ceiling },
  kitchen: { x0: 6, z0: -8, x1: 13, z1: 1, y: 0, top: ceiling },
  music: { x0: -12, z0: 0, x1: -5, z1: 8, y: 0, top: ceiling },
  study: { x0: -12, z0: -8, x1: -5, z1: 0, y: 0, top: ceiling },
  gallery: { x0: -5, z0: -8, x1: 6, z1: -1, y: storey, top: attic },
  bedroom: { x0: -12, z0: -2.2, x1: -5, z1: 8, y: storey, top: attic },
  studio: { x0: 6, z0: -2.2, x1: 13, z1: 8, y: storey, top: attic },
}

export const stair = { x0: 3, x1: 4.4, z0: -1.3, z1: -7.1, steps: 20 }
export const well = { x0: 2.95, x1: 4.45, z0: -7.1, z1: -1 }

const glass = (a, b, y0, y1, pane) => ({ a, b, y0, y1, pane, kind: "glass" })
const open = (a, b, y0, y1) => ({ a, b, y0, y1, kind: "open" })
const door = (a, b, y0, y1) => ({ a, b, y0, y1, kind: "door" })
const E = 0.3, I = 0.18

export const walls = {
  north: { axis: "x", at: -8, a: -12.15, b: 13.15, y0: -0.3, y1: roof, t: E, out: -1, holes: [glass(-10.6, -6.4, 0.95, 2.75, 3), door(-2.7, -0.3, 0, 2.8), glass(7.9, 11.6, 1.12, 2.15, 2), glass(-4.2, 2.2, 4.4, 6.3, 4)] },
  south: { axis: "x", at: 8, a: -12.15, b: 13.15, y0: -0.3, y1: roof, t: E, out: 1, holes: [glass(-11.6, -5.4, 0, 3, 4), glass(-4.6, 5.6, 0, 6.6, 6), glass(6.4, 12.6, 0, 3, 4), glass(-11.6, -5.4, storey, 6.5, 4), glass(6.4, 12.6, storey, 6.5, 4)] },
  west: { axis: "z", at: -12, a: -7.85, b: 7.85, y0: -0.3, y1: roof, t: E, out: -1, holes: [glass(-6.4, -1.8, 0.45, 2.85, 3), glass(1.2, 6.8, 0, 3, 4), glass(-7.2, -3, storey + 0.55, 6.4, 2), glass(1.4, 6.6, storey, 6.5, 3)] },
  east: { axis: "z", at: 13, a: -7.85, b: 7.85, y0: -0.3, y1: roof, t: E, out: 1, holes: [glass(-5.6, 0.6, 0.02, 2.8, 3), door(1.5, 2.5, 0, 2.3), glass(3.8, 7.4, 0, 3, 2), glass(-0.8, 2.6, storey, 6.4, 3), glass(4, 7.4, storey, 6.5, 2)] },
  livingWest: { axis: "z", at: -5, a: -7.85, b: 7.85, y0: 0, y1: attic, t: I, out: 0, holes: [open(-4.6, -3.2, 0, 2.5), open(1.8, 5, 0, 2.8), door(-2.07, -1.1, storey, storey + 2.4)] },
  livingEast: { axis: "z", at: 6, a: -7.85, b: 7.85, y0: 0, y1: attic, t: I, out: 0, holes: [open(-0.9, 7.7, 0, ceiling), open(-3.4, -1.4, 0, 2.7), door(-4.7, -3.7, storey, storey + 2.4), door(-2.06, -1.1, storey, storey + 2.4), glass(0.6, 7, storey + 0.7, 6.2, 4)] },
  musicStudy: { axis: "x", at: 0, a: -11.85, b: -5.09, y0: 0, y1: ceiling, t: I, out: 0, holes: [] },
  bedroomNorth: { axis: "x", at: -2.2, a: -11.85, b: -5.09, y0: storey, y1: attic, t: I, out: 0, holes: [door(-10.7, -9.7, storey, storey + 2.4), open(-7.6, -6.1, storey, storey + 2.6)] },
  studioNorth: { axis: "x", at: -2.2, a: 6.09, b: 12.85, y0: storey, y1: attic, t: I, out: 0, holes: [] },
}

export const slides = [
  { axis: "x", at: 8, a: -1.17, b: 0.53, y: 0 },
  { axis: "x", at: 8, a: -10.05, b: -8.5, y: 0 },
  { axis: "x", at: 8, a: 7.95, b: 9.5, y: 0 },
  { axis: "x", at: 8, a: -8.5, b: -6.95, y: storey },
  { axis: "x", at: 8, a: 9.5, b: 11.05, y: storey },
]

export const pool = { x0: -7, x1: 9, z0: 14, z1: 20.5, depth: 1.45, water: -0.06 }
export const deck = { x0: -13, x1: 14, z0: 8.15, z1: 14, y: -0.03 }
export const shoreAt = (x) => 23.6 + 1.6 * Math.sin(x * 0.11 + 0.6) + 0.9 * Math.sin(x * 0.31) - 0.01 * Math.max(0, Math.abs(x) - 24) ** 1.5

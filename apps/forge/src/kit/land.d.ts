interface LandHold { at: [x: number, z: number]; radius: number; y?: number; blend?: number }
interface LandOptions { size?: number; cells?: number; seed?: number; height?: number; shape?: "hills" | "island" | "valley" | "cliffs"; rough?: number; erode?: number; sea?: number; snow?: number; hold?: LandHold[]; grass?: Hex; rock?: Hex; sand?: Hex; key?: string | number; tags?: string[] }
interface Land extends Piece { level(x: number, z: number): number; slope(x: number, z: number): number }
declare function land(name: string, options?: LandOptions): Land;
declare function waterfall(name: string, options: { from: V3; to: V3; width?: number; spread?: number; seed?: number }): Piece;
declare function sprout<T extends Piece | Piece[] | string>(tree: T, options?: { at?: number; for?: number }): T;

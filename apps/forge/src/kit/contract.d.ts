interface SocketHow { holes?: Where[]; pitch?: number; along?: "left" | "up"; bore?: number; play?: number }
interface SwapOptions { map?: Record<string, string | null> }
interface PartChanges { part: string; params: Record<string, unknown>; changes: ({ path: string } & Record<string, unknown>)[]; opened: Record<string, number> }
interface Piece {
  opened(): Record<string, number>;
  opened(share: number): this;
  opened(joint: string, share: number): this;
  opened(shares: Record<string, number>): this;
  replace(part: PartFactory, options?: SwapOptions & { with?: PartOptions }): this;
  update(params: PartOptions, options?: SwapOptions): this;
  changes(): PartChanges;
}
interface Selection {
  replace(part: PartFactory, options?: SwapOptions & { with?: PartOptions }): this;
  update(params: PartOptions, options?: SwapOptions): this;
}
interface PhysicsSpec { mass?: number; density?: number; friction?: number; bounce?: number }
interface PhysicsNow { mass: number; density: number | null; friction: number; bounce: number; from: "mass" | "density" | "material" | "mixed" }
type GoalWish = number | { min?: number; max?: number };
interface PartDef { physics?: PhysicsSpec; goals?: Record<string, string | string[] | { by: string | string[]; note?: string; unit?: string }> }
interface PartFactory { solve(goals: Record<string, GoalWish>, given?: PartOptions): { params: Record<string, number>; reached: Record<string, { was: number; now: number; by: string[] }> } }
interface PartContract { version: 1; sockets: Record<string, Record<string, unknown>>; joints: Record<string, { kind: "hinge" | "rail"; range: [number, number]; unit: string }>; parts: string[]; partCount?: number; anchors?: string[]; goals?: Record<string, { by: string[]; unit: string; note?: string; value: number }>; physics?: PhysicsSpec }
interface PieceDescription { goals?: Record<string, { by: string[]; unit: string; note?: string }>; contract?: PartContract }
interface Piece { measure(name: string): number; measure(name: string, from: Spot, to: Spot): this; measure(name: string, value: number): this; hinge(side: "axis", degrees?: [number, number], opts?: { value: number }): this; drives(other: Piece, ratio: number): this; button(travel?: number, direction?: "left" | "right" | "up" | "down" | "front" | "back"): this }
interface Piece { physics(spec: PhysicsSpec): this; physics(): PhysicsNow }
interface Selection { physics(spec: PhysicsSpec): this }
declare function upgrade(parts: Many<Piece>, next: PartFactory, options?: SwapOptions & { with?: PartOptions }): { part: string; upgraded: number; changes: number; opened: number };

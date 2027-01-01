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
interface PartDef { physics?: PhysicsSpec }
interface Piece { physics(spec: PhysicsSpec): this; physics(): PhysicsNow }
interface Selection { physics(spec: PhysicsSpec): this }
declare function upgrade(parts: Many<Piece>, next: PartFactory, options?: SwapOptions & { with?: PartOptions }): { part: string; upgraded: number; changes: number; opened: number };

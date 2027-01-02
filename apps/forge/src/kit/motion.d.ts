interface Bone extends Spot { readonly bone: string }
interface Piece {
  bone(name: string, along?: number): Bone;
  lookAt(to: Where | string, how?: When & Kept & { most?: number }): this;
  reach(to: Where | "here", how?: When & Kept & { hand?: Many<string>; pull?: number; pole?: Words }): this;
  grab(what: Piece | Spot, how?: { at?: number; for?: number; hand?: string; back?: number; pull?: number; carry?: boolean }): this;
  release(what: Piece, how?: { at?: number; fall?: boolean; coast?: number; bounce?: number; grip?: number; heavy?: number }): this;
  wave(how?: { at?: number; for?: number; hand?: string; times?: number; wide?: number }): this;
  blink(how?: { at?: number; times?: number; every?: number; until?: number }): this;
  smile(how?: When & { hold?: boolean | number; amount?: number; fade?: number }): this;
  jump(how?: { at?: number; height?: number; to?: Words | Where; spin?: number; squash?: number }): this;
  tilt(how?: { at?: number; for?: number; to?: "left" | "right"; deg?: number; hold?: boolean | number; back?: number }): this;
  shake(how?: { at?: number; for?: number; deg?: number; beat?: number }): this;
  peck(what: Where, how?: { at?: number; times?: number; beat?: number; hand?: string }): this;
  sway(bones: Many<string>, how?: { beat?: number; damp?: number; most?: number; amount?: number }): this;
}
interface Kept { hold?: boolean | number; back?: number }
type Moments<T> = [seconds: number, value: T][];
type Grow = number | V3;
interface When { at?: Begin; for?: number; ease?: Ease }
interface GoHow extends When { to?: Words | Where; hop?: number; hops?: number; spin?: number; lean?: Words; grow?: Grow; roll?: boolean; pop?: boolean; hide?: boolean; path?: Piece | Where[]; face?: boolean; orbit?: number; joint?: number | Record<string, number>; open?: number | Record<string, number>; every?: number; stagger?: number; about?: Where | "center" | "foot" | "top" }
interface GoPhysics { at?: number; fall?: boolean; break?: boolean | number; cloth?: boolean; jelly?: boolean; push?: Words; turn?: Words; spin?: number; bounce?: number; heavy?: number; grip?: number; tough?: number; pin?: unknown; stiff?: number; inner?: Look; seed?: number }
declare function go<T extends Many<Piece> | string>(who: T, how: GoHow | GoPhysics | { swim: Words | Where[]; [what: string]: unknown }): T;
interface Keyed { to?: Moments<Words | Where>; spin?: Moments<number>; lean?: Moments<Words>; grow?: Moments<Grow>; stretch?: Moments<number>; hide?: Moments<boolean | number>; color?: Moments<Hex>; rough?: Moments<number>; metal?: Moments<number>; glow?: Moments<Hex | 0 | { color?: Hex; temperature?: number; power?: number }>; joint?: Moments<number> | Record<string, Moments<number>>; face?: Record<string, Moments<number>> }
interface KeyedLight { power?: Moments<number>; color?: Moments<Hex>; yaw?: Moments<number>; pitch?: Moments<number>; at?: Moments<V3> }
declare function keys<T extends Many<Piece> | string>(who: T, values: Keyed | KeyedLight, how?: { ease?: Ease | "spline"; about?: Where | "center" | "foot" | "top" }): T;
type Moved = { [k in keyof Keyed]?: Keyed[k] extends Moments<infer V> | undefined ? V : never };
declare function animate<T extends Many<Piece>>(who: T, at: (seconds: number, index: number) => Moved & { about?: Where | "center" | "foot" | "top" }): T;
declare function attach<T extends Many<Piece> | Spot>(who: T, to: Piece | Spot | Bone, how?: { at?: number; since?: Begin; until?: Begin; snap?: boolean | number; ease?: Ease }): T;
declare function become<T extends Piece>(from: Piece, into: T, how?: When & { fine?: number }): T;
declare function release<T extends Many<Piece>>(who: T, how?: { at?: Begin; push?: Words; turn?: Words; fall?: boolean; coast?: number; bounce?: number; grip?: number; heavy?: number }): T;
declare function follow<T extends Many<Piece>>(who: T, to: Piece | Spot | Bone | Where[], how?: { at?: number; lag?: number; face?: boolean } | GoHow): T;
type BoneHow = Where | { at: Where; on?: string; to?: Where; hold?: Many<Piece> };
declare function rig<T extends Piece>(who: T, bones: Record<string, BoneHow>, how?: { soft?: number; wear?: Many<Piece> }): T;
interface PlayHow { at?: number; for?: number; hold?: boolean | number; fade?: number; layer?: string; ease?: Ease; weight?: number | Moments<number> }
declare function play<T extends Many<Piece>>(who: T, clip: string | Record<number, string>, how?: PlayHow & { loop?: boolean | number; speed?: number; from?: number; bones?: Many<string>; add?: boolean; by?: number | Moments<number> }): T;
interface BonePose extends Words { spin?: number; shift?: Words; grow?: Grow }
declare function pose<T extends Many<Piece>>(who: T, bones: Record<string, BonePose>, how?: PlayHow): T;
declare function face<T extends Many<Piece>>(who: T, shapes: Record<string, number>, how?: PlayHow): T;

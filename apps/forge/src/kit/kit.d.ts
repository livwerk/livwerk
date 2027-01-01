type V3 = [number, number, number];
type Many<T> = T | T[];
type Side = "left" | "right" | "up" | "down" | "front" | "back" | "ownLeft" | "ownRight";
type Words = { [k in Side]?: number };
type Offs = { [k in Side]?: number | `${number}%` };
type Tuned = { readonly tune: unique symbol };
type Param = number | string | boolean | ({ value: unknown } & ParamMore);
interface ParamMore { role?: string; min?: number; max?: number; step?: number; unit?: string; of?: unknown[]; note?: string }
interface SlotDef { type: string; note?: string; fallback?: string; match?: Record<string, number> }
type PartOptions = Record<string, unknown> & { preset?: string; slots?: Record<string, PartFactory> };
interface PartFactory { (o?: PartOptions): Piece; derive(defaults: PartOptions, target?: { slot: string }): PartFactory; theme(roles: Record<string, Look | Hex>, target?: { slot: string }): PartFactory }
interface PartDef { provide?: string; slots?: Record<string, SlotDef>; name: string; tags?: string[]; note?: string; params: Record<string, Param>; presets?: Record<string, Record<string, unknown>>; error?: number }
type Face = "top" | "bottom" | "left" | "right" | "front" | "back" | "upright";
type Dot = [x: number, y: number] | { at: [x: number, y: number]; round?: number };
type Rim = [radius: number, height: number] | { radius: number; height: number; round?: number };
type Hex = `#${string}` | [r: number, g: number, b: number];
type MM = number | [number, number];
interface Layer { noise?: MM; grid?: MM; drip?: MM; top?: number; foot?: number; hollow?: number; edge?: number; from?: Many<string | Piece>; off?: boolean; color?: Hex | Hex[]; mix?: number; bump?: number; rough?: number; metal?: number; amount?: number; gap?: number; shift?: number; vary?: number; turn?: number; seed?: number }
interface Skin { name?: string; color?: Hex; metal?: number; rough?: number; coat?: number; coat_rough?: number; clear?: number; ior?: number; alpha?: number; sheen?: number | Hex; soft?: number; soft_color?: Hex; glow?: Hex | { color?: Hex; temperature?: number; power?: number }; strand?: boolean; two_sided?: boolean; on?: Layer | Layer[]; tile?: number; seed?: number; size?: number; each?: { color?: number; rough?: number }; game?: Record<string, number | number[]> }
interface Worn { readonly mat: string; with(o: Skin): Worn }
type Look = Skin | { mat: string } | ((o?: object) => { mat: string }) | Stock<any, any> | Hewn;
interface Hit { point: V3; normal: V3; distance: number; piece: string }
type Where = Piece | Spot | V3 | Hit | typeof ground;
interface Noise { amount: number; freq?: number; octaves?: number; seed?: number }
interface Make { mat?: Look; round?: number | false; noise?: number | Noise; segs?: number; crease?: number; grain?: Flank | V3 | "along"; key?: string | number; tags?: Many<string>; float?: boolean; through?: boolean; grow?: unknown; sym?: unknown }
interface Long extends Make { flat?: number; up?: V3; curve?: boolean; sag?: number; over?: Many<Piece>; lift?: number }
interface Ray { origin: V3 | Where; direction: V3; far?: number }
interface Around { height: number | `${number}%`; azimuth?: number; offset?: number; reach?: number; axis?: [x: number, z: number]; space?: "local" | "world"; hit?: "outermost" | "innermost" | "all"; miss?: "null" | "error" }
interface Put { sink?: number | boolean | `${number}%`; gap?: number; lean?: Words; spin?: number; follow?: boolean; float?: boolean; through?: boolean; by?: Grip | Where }
type Grip = "origin" | "center" | "bottom" | "top" | "left" | "right" | "front" | "back" | "tip" | "root" | (string & {});
type At = Put & Offs & { u?: number | `${number}%`; v?: number | `${number}%` };
interface SocketHow { at: Where; facing?: Side | V3; size?: number | [min: number, max: number]; depth?: number; turn?: [min: number, max: number]; gap?: number; by?: string; note?: string }
interface Socket extends Spot { readonly name: string }
interface Spot { slide(o: Offs & { u?: number | `${number}%`; v?: number | `${number}%` }): Spot; turn(o: Words): Spot }
interface Line extends Spot { readonly radius: number }
interface Hole extends Line { readonly depth: number; readonly size: [number, number]; readonly through: boolean; readonly far: Hole }
type Flank = "top" | "bottom" | "left" | "right" | "front" | "back";
type End = Where | Line;
type Bond = { gap?: number; name?: string } & (
  | { mate: [End, End] } | { align: [End, End] } | { coaxial: [End, End]; spin?: number } | { distance: [End, End]; value: number } | { angle: [End, End]; value: number }
  | { tangent: [End, End]; inside?: boolean } | { on: [End, End] } | { pin: [End, End] } | { even: Many<Piece>[]; between: [End, End] } | { fix: Many<Piece>[] }
  | { hinge: [End, End]; range?: [number, number]; value?: number; seat?: [End, End] } | { rail: [End, End]; range?: [number, number]; value?: number } | { gear: [string, string]; ratio: number; base?: number }
  | { stair: [Where, Line]; width?: number; run?: number; steps?: number; side?: "left" | "right" | "front" | "back"; turn?: "none" | "L" | "U"; guard?: "left" | "right" | "both"; mat?: Look | Look[]; make?: (s: { rise: number; run: number; width: number; steps: number; riser: number; tread: number }) => Piece }
  | { roof: Many<Piece>; pitch?: number; eave?: number; verge?: number; thick?: number; shape?: "gable" | "hip" | "flat"; along?: "left" | "front"; wall?: number; gutter?: number; gable?: Look; mat?: Look; make?: (s: { span: number; long: number; pitch: number; eave: number; verge: number; thick: number }) => Piece }
  | { route: [End | string, End | string]; radius?: number; bend?: number; clear?: number; avoid?: Many<Piece>; loose?: boolean; mat?: Look; make?: (s: { points: V3[]; radius: number }) => Piece });
type Snug = { fit: [Piece | ((room: { width: number; height: number; depth: number }) => Piece), Hole]; gap?: number | Partial<Record<Flank, number>>; name?: string; range?: [number, number]; value?: number };
interface Piece {
  readonly name: string;
  readonly mid: V3;
  readonly kids: Piece[];
  readonly top: Spot; readonly bottom: Spot; readonly left: Spot; readonly right: Spot; readonly front: Spot; readonly back: Spot;
  readonly above: Spot; readonly tip: Spot; readonly root: Spot;
  along(t: number): Spot;
  side(o: Words): Spot;
  on(x: Where | ContourTarget, o?: At): this;
  under(x: Where, o?: At): this;
  hang(x: Where, o?: At): this;
  against(x: Where, o?: At): this;
  beside(x: Piece, side: "left" | "right" | "front" | "back", o?: At): this;
  inside(x: Piece, o?: At): this;
  pin(x: Where, o?: At): this;
  at(p: Where, o?: At): this;
  center(p: Where, o?: At): this;
  anchor(name: string, at: Where): this; anchor(name: string): Spot;
  socket(name: string, how: SocketHow): this; socket(name: string): Socket;
  connect(to: Socket | Spot, o?: { by?: string; spin?: number; depth?: number; gap?: number; float?: boolean; through?: boolean }): this;
  shift(o: Words): this;
  lay(to: Exclude<Side, "ownLeft" | "ownRight"> | V3, spin?: number): Piece;
  set(size: Record<string, unknown>): this;
  freeze(): this;
  look(m: Look): this;
  material: Stock<any> | Hewn | Look;
  noise(o: number | Noise): this;
  round(r: number | false, where?: Many<Face>): this;
  hinge(side: "left" | "right" | "top" | "bottom", degrees?: [number, number], opts?: { value: number }): this;
  rail(to: "left" | "right" | "up" | "down" | "front" | "back", metres?: [number, number], opts?: { value: number }): this;
  collide(how?: boolean | "box" | "sphere" | "cylinder" | "hull" | "mesh"): this;
  spot(name: string): Spot;
  grow(k: number | V3): this;
  mirror(): this;
  clone(name?: string, o?: { key?: string | number; tags?: Many<string> }): Piece;
  instance(name?: string, o?: { key?: string | number; tags?: Many<string> }): Piece;
  readonly width: number; readonly height: number; readonly depth: number; readonly key?: string;
  tag(...tags: string[]): this;
  adjust(patch: Skin): this;
  bounds(): { min: V3; max: V3; size: V3; center: V3 };
  raycast<T extends Many<Ray>>(ray: T): T extends Ray[] ? (Hit | null)[] : Hit | null;
  closestPoint<T extends Where | Where[]>(p: T): T extends V3 ? Hit : any;
  normalAt(p: Where): V3;
  contains(p: Where): boolean;
  surface<T extends Many<Around>>(o: T): T extends Around[] ? (Hit | null)[] : Hit | null;
  freeSpace(o?: FreeAsk): Free[];
  sampleSurface(o: { count?: number; spacing?: number; seed?: number }): Hit[];
  volume(): number;
  section(o: { axis?: "x" | "y" | "z"; at?: number | `${number}%` }): { loops: [number, number][][]; area: number; size: [number, number] };
  distanceTo(x: Where): { distance: number; from: V3; to: V3; pieces: string[] };
  overlaps(x: Piece): boolean;
  union(...parts: (Many<Piece | Pair<Piece>> | (Cut & Melt))[]): this;
  subtract(...cutters: (Many<Piece | Pair<Piece>> | Cut)[]): this;
  intersect(...parts: (Many<Piece | Pair<Piece>> | Cut)[]): this;
  tree(): string;
  inner(name: string): Piece;
  select(q: string | Choose): Selection;
  bevel(r: number, where?: Many<Face>): this;
  subdivide(levels?: number, o?: { smooth?: boolean }): this;
  modifier(name: string | number): Modifier;
  modifiers(): { name: string; value: unknown; on: boolean }[];
  lock(...what: ("transform" | "geometry" | "material")[]): this;
  state(name: string, how: Record<string, Pose> | Pose): this;
  toggle(...states: string[]): this;
  onClick(act: () => void): this;
  wear(o?: { amount?: number; color?: Hex; width?: number }): this;
  dust(o?: { amount?: number; color?: Hex; slope?: number }): this;
  fade(o: { direction?: "top" | "bottom"; color: Hex; reach?: number; amount?: number }): this;
  outline(side?: Flank): Contour3;
  readonly axis: Line;
  hole(name?: string): Hole;
  holes(name?: string): Hole[];
  edge(a: Flank, b: Flank): Line;
  edge(at: Flank | Where): Rim3;
  fillet(r: number | number[], at?: V3 | (V3 | Where)[], o?: { crease?: number; skin?: Look }): this;
  readonly seams?: { join: 0 | 1 | 2 | "open"; gap: number; turn: number; bend: number }[]; readonly off?: { most: number; over: number; mean: number; at: V3 };
  bend(to: number | { [k in "left" | "right" | "up" | "down" | "front" | "back"]?: number }, o?: { from?: Flank }): this;
  twist(degrees: number, o?: { from?: Flank }): this;
  taper(to: number | number[], o?: { from?: Flank }): this;
  quads(cell: number): this;
  wrap(on: Piece, o?: { at?: Where; gap?: number; spin?: number }): this;
  corner(a: Flank, b: Flank, c: Flank): Spot;
  pose(values: Record<string, number>): this;
  drag(spot: Spot | Piece, to: Where, o?: { hold?: Many<string> }): { reached: boolean; miss: number; joints: Record<string, number> };
  joints(): Record<string, number>;
  free(): { count: number; loose: number; parts: { part: string; can: string }[] };
  melt(blend: number): this;
  guide(): this;
  named(name: string): this;
  build(): string | string[];
}
type Shape<O> = { (name: string, o: O): Piece; (o: O): Piece; define(defaults: Partial<O>): Defined<O, Piece> };
interface Choose { name?: string; tag?: string; key?: string; material?: string | Look; kind?: string; part?: string; provide?: string; deep?: boolean }
interface Selection extends Omit<Piece[], "shift"> { look(m: Look): this; adjust(patch: Skin): this; grow(k: number): this; shift(o: Words): this; tag(...tags: string[]): this; guide(): this; lock(...what: string[]): this; select(q: string | Choose): Selection; each(fn: (p: Piece, i: number) => void): this; readonly names: string[]; readonly bounds: { min: V3; max: V3; size: V3; center: V3 } | null }
interface Modifier { set(...args: unknown[]): Piece; disable(): Piece; enable(): Piece; remove(): Piece; readonly on: boolean }
interface Pose { left?: number; right?: number; up?: number; down?: number; front?: number; back?: number; spin?: number; lean?: Words; grow?: number; glow?: Hex | boolean; hide?: boolean }
interface FreeAsk { size?: V3; gap?: number; count?: number; on?: Many<Piece | string> }
interface Free { point: V3; normal: V3; size: V3; on: string }
type Pair<T> = { left: T; right: T; each: true };
declare function kit(version: number): void;
declare function params<T extends Record<string, Param>>(defs: T): { [k in keyof T]: any };
declare function tune(name: string, o: { value: number; min: number; max: number; step?: number }): number;
declare function tune(now?: number): Tuned;
declare var ball: Shape<{ radius: number | V3 } & Make>;
declare var box: Shape<{ size: number | V3 } & Make> & CornerBox;
declare var cyl: Shape<{ radius: number; height: number; top?: number } & Make>;
declare var cone: Shape<{ radius: number; height: number; top?: number } & Make>;
declare var rod: Shape<{ radius: number; height: number; top?: number } & Make> & RodSpan;
declare var torus: Shape<{ radius: number; tube: number } & Make>;
declare var lathe: Shape<{ profile: Rim[]; curve?: boolean; smooth?: boolean; wave?: Wave } & Make>;
declare var sphere: typeof ball;
declare var cylinder: typeof cyl;
declare var revolve: typeof lathe;
declare var extrude: typeof plate;
declare var pipe: typeof tube;
declare var mesh: typeof solid;
declare var plate: Shape<{ outline: Dot[]; depth?: number; holes?: Dot[][] } & Make>;
declare var slab: Shape<{ outline: Dot[]; depth?: number; holes?: Dot[][] } & Make>;
declare var limb: Shape<{ path: (V3 | Where)[] | Path; radius?: number | number[] } & Long>;
declare var tube: Shape<{ path: (V3 | Where)[] | Path; radius?: number | number[]; loop?: boolean; section?: Ring; scale?: number | (number | [number, number])[]; twist?: number; to?: Ring } & Long>;
interface Wave { count: number; radius?: number; height?: number; phase?: number; twist?: number }
declare var surface: Shape<{ fn: (u: number, v: number) => V3; u?: number; v?: number; closeU?: boolean; closeV?: boolean; cap?: boolean; thick?: number } & Make>;
type ProfileName = "ogee" | "bead" | "cove" | "chamfer" | "bullnose" | "ovolo" | "astragal" | "step" | "fillet" | "scotia";
declare function profile(name: ProfileName, size?: number | [width: number, height: number]): Dot[];
declare var sweep: Shape<{ path: (V3 | Where)[] | Path | Contour3 | Rim3 | (() => Contour3); profile?: Dot[] | ProfileName; size?: number | [number, number]; loop?: boolean; up?: V3 } & Make>;
type Ring = Dot[] | number | [number, number];
interface Rim3 { readonly points: V3[]; readonly mid: V3; offset(distance: number, lift?: number): Contour3 }
interface Contour3 {
  readonly length: number;
  sample(o: { start?: number } & ({ count: number; spacing?: never } | { spacing: number; count?: never })): V3[];
  round(radius: number, o?: { segs?: number }): Contour3;
  segment(from: number, to: number): V3[];
  readonly points: V3[]; readonly normal: V3; readonly rim: V3[]; offset(distance: number, lift?: number): Contour3 }
type Slice = { at: V3 | Where; section?: Ring; turn?: number; scale?: number | [number, number]; facing?: V3; point?: boolean };
declare var loft: Shape<{ sections: Slice[]; curve?: boolean; loop?: boolean; caps?: boolean; up?: V3 } & Make>;
type Strand = (V3 | Where)[] | { path: (V3 | Where)[]; fit?: number; fold?: true | { from?: number; to?: number; round?: number | number[] } };
declare var sheet: Shape<{ lines: Strand[]; thick?: number; weights?: number[][]; through?: boolean; loop?: boolean | [boolean, boolean]; fit?: number; guides?: Strand[]; both?: boolean; face?: Flank | V3 } & Make>;
interface Trace { from: Flank; line: ([number, number] | { at: [number, number]; round?: number })[] | number | [number, number]; at?: [number, number]; curve?: boolean; both?: boolean; through?: boolean; gap?: number; hem?: number; round?: number; lip?: number; duct?: { to: V3 | V3[]; scale?: number } }
declare var panel: Shape<{ base: Piece; inside?: Trace | Trace[]; outside?: Trace | Trace[]; gap?: number; hem?: number; round?: number; lip?: number; thick?: number; skin?: Look; rim?: true | { hem?: number; round?: number } } & Make>;
declare var dent: Shape<{ base: Piece; from: Flank; edges: { line: [number, number][]; join?: 0 | 1 | 2 | "open" }[]; depth?: number | [number, number, number][]; both?: boolean } & Make>;
declare var fill: Shape<{ edges: (Rim3 | Contour3 | Line | (V3 | Where)[])[]; smooth?: 0 | 1 | 2; thick?: number; face?: Flank | V3 } & Make>;
declare var ribbon: Shape<{ path: (V3 | Where)[] | Path; width?: number | number[]; thick?: number; side?: V3 } & Long>;
interface Raw { pos: V3[]; tris: V3[] | number[]; uv?: [number, number][]; color?: (Hex | V3)[]; nrm?: V3[] }
declare var solid: Shape<Raw & Make>;
declare var words: Shape<{ text: string; size?: number; depth?: number; font?: string } & Make>;
declare var cloth: Shape<{ size: number | [number, number]; cell?: number } & Make>;
declare function group(name: string, list: Many<Piece | Pair<Piece>>[], o?: Make & { spots?: Record<string, Where>; slots?: Record<string, Piece> }): Piece;
interface Cut { round?: number; chamfer?: number; skin?: Look; keep?: boolean; spots?: Record<string, Where> }
interface Melt { blend?: number; cell?: number; relax?: number; crease?: number }
type Join<O> = { (name: string, ...parts: (Many<Piece | Pair<Piece>> | (O & { mat?: Look; float?: boolean; through?: boolean }))[]): Piece; (...parts: (Many<Piece | Pair<Piece>> | (O & { mat?: Look; float?: boolean; through?: boolean }))[]): Piece };
declare var union: Join<Cut & Melt>;
declare var subtract: Join<Cut>;
declare var intersect: Join<Cut>;
declare function assemble(name: string, parts: Many<Piece | Pair<Piece>>[], rules: Many<Bond | Snug>[], o?: Make): Piece;
declare function both<T>(fn: (side: "left" | "right", s: 1 | -1) => T): Pair<T>;
declare function corners<T>(inset: number | string | [number | string, number | string], fn: (at: At, i: number) => T): T[];
declare function around<T>(o: { count: number; radius?: number | string; from?: number; span?: number }, fn: (at: At, i: number, deg: number) => T): T[];
interface Likes { plant?: Piece | string; width?: number; height?: number; sun?: [number, number]; wet?: [number, number]; back?: [number, number]; salt?: number; slope?: number; herd?: number; share?: number; apart?: number }
declare function garden(name: string, plants: Record<string, Likes>, o: { area?: [number, number][] | [number, number][][]; on?: Many<Piece | string>; front?: [number, number][] | [number, number][][]; water?: unknown; sea?: unknown; avoid?: unknown; clear?: number; seed?: number; full?: number; north?: [number, number]; lat?: number; moist?: number; spray?: number; y?: number; cell?: number; path?: string }): { kind: string; at: V3; spin: number; scale: number }[];
type RowPath = [Where, Where] | Piece;
interface ContourTarget { slide(o: Offs): ContourTarget }
declare function row<T>(o: { along: Contour3; face?: "tangent" | "out" | "in"; start?: number } & ({ count: number; spacing?: never } | { spacing: number; count?: never }), fn: (at: ContourTarget, i: number) => T): T[];
declare function row<T>(o: { count: number; between: [Contour3, Contour3]; start?: number; ends?: false }, fn: (from: V3, i: number, to: V3) => T): T[];
declare function row<T>(o: { count: number; between: [RowPath, RowPath]; ends?: boolean; start?: never }, fn: (from: Where, i: number, to: Where) => T): T[];
declare function row<T>(o: { count: number; gap: number; along?: Side }, fn: (at: At, i: number) => T): T[];
declare function scatter<T>(o: { count: number; seed?: number; radius?: number | string; apart?: number; square?: boolean }, fn: (at: At, i: number) => T): T[];
interface Swept { ok: boolean; steps: number; most: number; who?: string; range?: [number, number]; stops?: number; joints?: Record<string, number>; part?: string; hits?: string; deep?: number; at?: V3; before?: [string, string, number][]; unchecked?: string[]; rough?: true; stuck?: string }
type RoomGap = number | Partial<Record<Flank, number>>;
interface RoomSize { width: number; height: number; depth: number }
type RoomTrack = number | `${number}%` | `${number}fr` | "auto";
interface Room {
  face(side: Flank, thickness: number): Room;
  inset(gap: RoomGap): Room;
  avoid(o: { along: Side; obstacles: Many<Piece>; gap?: number }): Room[];
  readonly width: number; readonly height: number; readonly depth: number;
  readonly size: V3; readonly center: V3;
  split(o: { along: Side; names?: readonly string[]; gap?: number | "auto"; divider?: PanelInput; count?: number | "auto"; item?: number; tracks?: readonly RoomTrack[] }): Cells;
  fit<P extends Piece>(target: P | ((size: RoomSize) => P), o?: { gap?: RoomGap }): P;
}
type DescribeScalar = string | number | boolean | null;
type DescribeValue = DescribeScalar | DescribeScalar[];
interface DescribeParam {
  locked?: boolean;
  type: "enum" | "int" | "number" | "bool" | "color" | "text" | "look" | "any";
  value: DescribeValue; default: DescribeValue;
  min?: number; max?: number; step?: number; unit?: string; note?: string; role?: string;
  of?: DescribeScalar[]; ofCount?: number;
}
interface PieceSource { site?: string; path?: string; owner?: { part: string; path?: string; origin?: { package: string; file: string } }; slot?: { part: string; name: string; path?: string } }
type PieceJoint = { path: string | null; range: [number, number]; space: "local" } & (
  | { kind: "hinge"; side: "left" | "right" | "top" | "bottom"; unit: "deg"; value?: number }
  | { kind: "rail"; side: "left" | "right" | "up" | "down" | "front" | "back"; unit: "m"; value?: number }
);
interface BoundSlotDescription {
  part: string; derived: boolean; paramCount: number;
  params: Record<string, DescribeParam & { locked?: true }>;
}
interface PieceDescription {
  joints?: PieceJoint[]; jointCount?: number; jointsDeferred?: boolean;
  slotCount?: number; provide?: string; slots?: Record<string, SlotDef & { inheritedFrom?: string; replacement?: string; derived?: boolean; bound?: BoundSlotDescription }>;
  name: string; kind: string; part?: string; title?: string; note?: string;
  preset?: string; presets?: string[]; presetCount?: number;
  paramCount?: number; params?: Record<string, DescribeParam>;
  spots?: string[]; spotCount?: number; childCount?: number;
  children?: { name: string; kind: string; part?: string; provide?: string }[]; deferred?: true;
  source?: PieceSource;
}
type Who = Many<Piece | string>;
interface Near { who: string; gap: number; side: Side }
interface SurfacePath { path?: "spiral" | "ring" | "edge" | V3[]; turns?: number; from?: number; to?: number; start?: number; wave?: number; waves?: number; count?: number; spacing?: number; offset?: number; avoid?: Who; clear?: number; dense?: number; edge?: Flank }
interface OnSurface { point: V3; normal: V3; tangent: V3; azimuth: number; t: number; index: number; piece: string }
declare function along<T>(target: Piece, o: SurfacePath, fn: (at: OnSurface, i: number) => T): T[];
type Motif = Dot[] | "star" | "dot" | "diamond" | "heart" | "leaf" | "cross" | "snow" | Piece | ((i: number) => Piece);
declare function pattern(target: Spot | Piece, o: { motif?: Motif; size?: number; mode?: "print" | "emboss" | "engrave" | "inlay" | "cutout" | "decal" | "stitch"; layout?: "grid" | "diamond" | "brick" | "row" | "ring" | "scatter"; spacing?: number | [number, number]; margin?: number; depth?: number; avoid?: Many<Piece>; area?: [width: number, height: number]; turn?: number; seed?: number; mat?: Look; name?: string }): Piece;
declare function variation(o: { seed?: number; scale?: number; rotation?: number; position?: number; color?: number; roughness?: number }): <T extends Many<Piece>>(list: T) => T;
declare function wear<T extends Many<Piece>>(on: T, o?: { amount?: number; color?: Hex; width?: number }): T;
declare function dust<T extends Many<Piece>>(on: T, o?: { amount?: number; color?: Hex; slope?: number }): T;
declare function fade<T extends Many<Piece>>(on: T, o?: { direction?: "top" | "bottom"; color?: Hex; reach?: number; amount?: number }): T;
declare function theme<T extends Record<string, unknown>>(themes: Record<string, T>, pick?: string): T & { name: string };
declare function proportional(base: number, ratio: number, o?: { min?: number; max?: number; step?: number }): number;
declare function fitInside<P extends Piece>(object: P, container: Piece | Room, o?: { padding?: number; preserveRatio?: boolean; align?: Offs }): P;
declare function distribute<T extends Piece>(objects: T[], o: { between: [Spot | V3, Spot | V3]; mode?: "equalGap" | "equalCenter" | "ends"; margin?: number }): T[];
declare var gem: Shape<{ radius: number; cut?: "brilliant" | "emerald" | "princess" | "rose"; color?: Hex } & Make>;
declare var mat: { [k in "gold" | "silver" | "brass" | "copper" | "steel" | "chrome" | "satin" | "silk" | "velvet" | "glass" | "frostedGlass" | "ceramic" | "pearl" | "gem" | "emissive" | "plastic" | "rubber"]: (o?: MatHow) => Look };
interface MatHow { color?: Hex; finish?: "polished" | "satin" | "brushed" | "aged"; glaze?: number; rough?: number; temperature?: number; power?: number; alpha?: number; weave?: number }
interface LocalEdit { path: string; kind?: string; part?: string; set?: Record<string, unknown>; color?: Hex; look?: Skin; shift?: Words; spin?: number; scale?: number }
declare var scene: {
  design(who?: Who): { parts: DesignPart[] };
  dependents(who: Who, options?: { deep?: boolean }): string[];
  checkDesign(who?: Who, options?: { tolerance?: number; contact?: boolean; limit?: number }): DesignCheck;
  revise(edits: Many<DesignEdit | TargetEdit>): Revised;
  require<T extends Many<Piece> | string>(who: T, what: Requirement): T;
  graph(options?: { only?: Many<DesignNode["kind"]> }): DesignGraph;
  snapshot(): DesignData;
  restore(data: DesignData | object): { roots: Piece[]; parts: Record<string, Piece>; notes: { part: string; reason: string }[] };
  sync(data: DesignData | object): { updated: string[]; missing: string[] };
  edit(edits: LocalEdit[] | DesignEdit[]): void;
  select(q: string | Choose): Selection;
  nearest(who: Who | V3, o?: { n?: number; within?: number }): Near[];
  above(who: Who, o?: { within?: number }): Near[]; below(who: Who, o?: { within?: number }): Near[];
  inside(who: Who): string[]; touching(who: Who, o?: { gap?: number }): Near[];
  facing(to: View | Who | V3, o?: { of?: Who; within?: number }): { who: string; off: number }[];
  freeSpace(on: Who, o?: FreeAsk): Free[]; emptySpace(on: Who, o?: FreeAsk): Free[];
  report(): any;
  describe(factory: PartFactory, filter?: { param?: string; slot?: string }): PieceDescription & { kind: "factory"; derived: boolean };
  describe(piece: Piece, filter?: { param?: string; slot?: string; source?: boolean; joints?: boolean }): PieceDescription;
  contour(points: V3[]): Contour3;
  between(a: Spot, b: Spot, o?: { gap?: RoomGap }): Room; between(a: Piece | string, b: Piece | string): string[];
  manual(): void;
  add<T extends Many<Piece | Pair<Piece> | Crowd | string>>(x: T, ...more: Many<Piece | Pair<Piece> | Crowd | string>[]): T;
  get(name: string): Piece;
  bounds: Piece["bounds"]; raycast: Piece["raycast"]; closestPoint: Piece["closestPoint"]; normalAt: Piece["normalAt"]; contains: Piece["contains"]; sampleSurface: Piece["sampleSurface"];
  list(who?: Piece | string): { parts: string[]; size: V3 };
  inspect(who: Many<Piece | string>): any;
  neighbors(who: Many<Piece | string>, o?: { within?: number; n?: number }): { who: string; gap: number; side: Side }[];
  seam(a: Rim3, b: Rim3): Record<"gap" | "turn" | "bend", { most: number; mean: number; at: V3 }>;
  issues(who?: Many<Piece | string>, o?: { n?: number }): any[];
  intersections(who?: Many<Piece | string>, o?: { n?: number; all?: boolean }): { bad: any[]; seated: any };
  floating(who?: Many<Piece | string>, o?: { n?: number }): any[];
  section(o?: { of?: Many<Piece | string>; axis?: "x" | "y" | "z"; at?: number | `${number}%`; full?: boolean }): any;
  visible(cam: View | string, who?: Many<Piece | string>, o?: { aspect?: number; n?: number; deep?: number }): any;
  sweep(who?: Many<Piece | string>): Swept[];
  sweep(who: Many<Piece | string> | undefined, plan: Record<string, [from: number, to: number] | [from: number, to: number, start: number, end: number]>): Swept;
  picture(path: string, o?: { of?: Many<Piece | string>; show?: string[]; from?: View["from"] | [number, number]; axis?: "x" | "y" | "z"; at?: number | string; n?: number }): any;
};
type Span = number | [number, number];
interface Crowd { readonly name: string; readonly count: number; toString(): string }
type Placed = V3 | { at: V3; spin?: number; scale?: number | V3; lean?: Words; kind?: number } | { point: V3; normal?: V3; spin?: number; scale?: number | V3 };
interface CrowdRule { count?: number; on?: Many<Where | string>; area?: [number, number] | [number, number][]; at?: V3; along?: Piece | (Where | [number, number])[] | [number, number][][]; side?: Span; grid?: { on?: Many<Where>; cols?: number; rows?: number; stagger?: number; margin?: Span; size?: [number, number] }; gap?: Span; scale?: Span; turn?: "any" | number | [number, number] | false; lean?: number; sink?: number; follow?: number; slope?: [number, number]; height?: [number, number]; avoid?: Many<Piece | Crowd | string | V3 | { path: Piece | [number, number][]; width?: number }>; clear?: number; map?: string | ((x: number, z: number) => number); clump?: number; loose?: number; skip?: number; eye?: Where; vary?: number; seed?: number }
declare function crowd(name: string, kinds: Piece | string | (Piece | string | [Piece | string, number])[] | ((k: number) => Piece), rule: CrowdRule | Placed[]): Crowd;
type Size = number | `${number}${"KB" | "MB" | "GB"}`;
declare function budget(want: "mobile-web" | "web" | "pc" | { target?: "mobile-web" | "web" | "pc"; tris?: number; draws?: number; tex?: Size; file?: Size; side?: number; near?: number }): void;
declare function detail(how: "fine" | "normal" | "low" | "poly" | number): void;
declare function look(skin: Skin): Worn;
interface WoodSpec { ring?: number; contrast?: number; color?: Hex; wave?: number; pore?: number; seed?: number; log?: number; vary?: number; streak?: number; red?: number }
interface VeinSpec { vein?: number; gap?: number; color?: Hex; dye?: Hex; contrast?: number; flow?: number; seed?: number; thread?: number; strands?: number; twigs?: number; hairs?: number; fan?: number; rust?: Hex; dark?: Hex; pale?: Hex; grit?: number; block?: V3; net?: number; shard?: number; fill?: number }
interface PoreSpec { band?: number; contrast?: number; color?: Hex; pore?: number; holes?: number; flow?: number; seed?: number; wave?: number; dark?: Hex; pale?: Hex; grit?: number; block?: V3 }
interface CutSpec { w?: number; h?: number; d?: number; grain?: "w" | "h" | "d" | "around"; turn?: number; depth?: number; leaf?: number; match?: "mix" | "slip" | "book"; off?: [number, number]; log?: number; fold?: boolean; tile?: [number, number]; mm?: number; tie?: [number, number]; many?: [number, number]; from?: number; wrap?: boolean }
interface SlabCutSpec extends CutSpec { fullBack?: boolean }
interface LaySpec { to?: Flank | V3; turn?: number; flip?: boolean; vee?: boolean }
interface Stock<S, C = CutSpec> { with(o: S): Stock<S, C>; cut(o?: C): Hewn }
interface Hewn { readonly mat: string; polish(k?: number): Hewn; coat(k?: number): Hewn; fill(k?: number): Hewn; rain(k?: number): Hewn; sheen(k?: number): Hewn; split(mm?: number): Hewn; wear(k?: number): Hewn; turned(k?: number): Hewn; brush(k?: number): Hewn; tarnish(k?: number): Hewn; ripe(k?: number): Hewn; bloom(k?: number): Hewn; bake(k?: number): Hewn }
declare function wood(o?: WoodSpec): Stock<WoodSpec>;
declare function stone(o?: VeinSpec): Stock<VeinSpec, SlabCutSpec>;
interface RockSpec { grain?: number; color?: Hex; dark?: Hex; pale?: Hex; black?: number; white?: number; spot?: number; spots?: number; flow?: number; band?: number; layer?: number; cloud?: number; rust?: Hex; stain?: number; seed?: number; block?: V3 }
declare function rock(o?: RockSpec): Stock<RockSpec, SlabCutSpec>;
declare function faces(list: Hewn[], o?: { width?: number; mm?: number; tiled?: boolean }): { mat: string; size: [number, number]; at: [number, number, number, number][] };
interface BarkSpec { color?: Hex; dark?: Hex; ridge?: number; length?: number; depth?: number; gap?: number; flake?: number; grey?: number; green?: number; moss?: Hex; seed?: number }
declare function bark(o?: BarkSpec): Stock<BarkSpec>;
interface PlasterSpec { color?: Hex; blade?: number; arc?: number; depth?: number; wave?: number; drag?: number; cloud?: number; seed?: number }
declare function plaster(o?: PlasterSpec): Stock<PlasterSpec>;
interface CastSpec { color?: Hex; cloud?: number; pock?: number; pit?: number; pits?: number; leak?: number; grit?: number; cone?: number; seed?: number }
declare function cast(o?: CastSpec): Stock<CastSpec>;
declare function porous(o?: PoreSpec): Stock<PoreSpec, SlabCutSpec>;
interface MetalSpec { color?: Hex; patina?: Hex; feed?: number; line?: number; seed?: number }
declare function metal(o?: MetalSpec): Stock<MetalSpec>;
interface FabricSpec { name?: string; color?: Hex; thread?: number; weft?: Hex; twill?: number; gap?: number; slub?: number; bump?: number; metal?: number; game?: Record<string, number | number[]> }
declare function fabric(o?: FabricSpec): Stock<FabricSpec, LaySpec>;
interface HideSpec { name?: string; color?: Hex; grain?: number; bump?: number; vary?: number; game?: Record<string, number | number[]> }
declare function hide(o?: HideSpec): Stock<HideSpec, {}>;
interface RindSpec { color?: Hex; green?: Hex; flesh?: Hex; depth?: number; pore?: number; pores?: number; pit?: number; tone?: number; streak?: number; scar?: number }
declare function rind(o?: RindSpec): Stock<RindSpec>;
type Rise = number | ((x: number, z: number, rim: number) => number);
declare var press: Shape<{ outline: [number, number][]; thick?: Rise; lift?: Rise; rim?: number; cell?: number; step?: number; curve?: boolean } & Make>;
declare var fruit: Shape<{ outline: [number, number][]; lobes?: number; uneven?: number; segs?: number; seed?: number; sun?: number; crease?: number; many?: { at?: V3; up?: V3; size?: number; sun?: number }[] } & Make>;
interface CrumbSpec { color?: Hex; crust?: Hex; hole?: number; holes?: number; fine?: number; flour?: number; vein?: Hex; veins?: number; depth?: number; seed?: number }
declare function crumb(o?: CrumbSpec): Stock<CrumbSpec>;
declare var loaf: Shape<{ width?: number; height?: number; length?: number; from?: number; to?: number; slashes?: { path: [number, number][]; depth?: number; width?: number }[]; uneven?: number; seed?: number; full?: number; segs?: number; foot?: number } & Make>;
declare var book: Shape<{ width?: number; height?: number; sheets?: number; paper?: number; board?: number; round?: number; square?: number; bands?: number; lift?: number; ribbon?: Look; seed?: number; print?: (u: number, v: number, spine: [number, number]) => [number, number]; cover?: Look; pages?: Look; band?: Look } & Make>;
declare var ground: { toString(): string };
declare var f: Omit<typeof import("livwerk"), "f">;
interface View { look?: Many<Piece | string> | Spot | V3; from?: "front" | "left" | "right" | "back" | "top" | Words; eye?: V3; frame?: "wide" | "full" | "medium" | "close" | "detail" | number; lens?: number; side?: "left" | "right" | "up" | "down" | Words; roll?: number; focus?: Piece | Spot | V3; f?: number }
type Ease = "linear" | "in" | "out" | "inout" | "back" | "step";
declare function render(look: "studio" | "snownight" | "miniature" | "clay" | "isometric" | "cinematic" | "architecture" | "toon" | "blueprint", o?: View & { name?: string; size?: [number, number]; spp?: number; key?: Words; light?: number; glow?: number; fog?: number; snow?: number; back?: Hex; exposure?: number; sky?: () => void }): void;
declare function moss(on: Many<Piece | Crowd>, o?: { depth?: number; cover?: number; patch?: number; steep?: number; seed?: number; mat?: Look; name?: string }): Piece;
declare function snow(on: Many<Piece | Crowd>, o?: Snow): Piece;
type Snow = { depth?: number; cover?: number; patch?: number; melt?: number; press?: Many<Piece>; against?: Many<Piece>; bank?: number; lip?: number; lumps?: number; steep?: number; least?: number; cell?: number; seed?: number; mat?: Look; name?: string };
declare function film(o: { size?: [number, number]; fps?: number; spp?: number; shutter?: number; sound?: string | { path: string; from?: number; gain?: number }; hdr?: boolean }): void;
declare function shot(secs: number, o?: View & { to?: Many<View>; follow?: boolean; ease?: Ease; shake?: boolean | number; fade?: number; sky?: object | (() => void) }): { secs: number; start: number; end: number; at(k: number): number };
declare function go<T extends Many<Piece> | string>(who: T, o: { at?: number; for?: number; ease?: Ease; [what: string]: unknown }): T;
declare function settle(secs?: number): { calm: boolean };
declare function wind(o: Words, gust?: number): void;
declare function fire(where: Where, o?: { size?: number; at?: number; for?: number; smoke?: number; heat?: number; glow?: number; color?: string; seed?: number }): void;
declare function smoke(where: Where, o?: { size?: number; at?: number; for?: number; thick?: number; color?: string; seed?: number }): void;
type Loose = Many<Piece | string> | { of: Many<Piece | string>; at?: Where; name?: string };
declare function lowpoly(what: Many<Piece> | string, o?: { name?: string; tris?: number; size?: number; bake?: boolean; tol?: number; fill?: number; parts?: Record<string, number | { tris?: number; gain?: number; keep?: boolean }>; apart?: Loose | Loose[]; eye?: V3 | Where[]; mid?: number; far?: number; textures?: "bc7" | "ktx2" | "png"; format?: "fmesh" | "glb" }): void;

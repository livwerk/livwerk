type PairSize = [number, number];
interface LengthConvert { (n: number): number; (v: PairSize): PairSize; (v: V3): V3; (v: number[]): number[] }
declare var mm: LengthConvert;
declare var cm: LengthConvert;
type Concept = "piece" | "region" | "face" | "anchor" | "path" | "pattern" | "port" | "recipe";
declare function kindOf(x: unknown): Concept | undefined;
interface DesignRule { kind: string; sources: string[]; [key: string]: unknown }
interface DesignPart { path: string; parent?: string; kind: string; size?: V3; key?: string; revision: number; editable: Record<string, Record<string, unknown>>; relations: DesignRule[] }
interface PieceDescription { relations?: DesignRule[] }
interface DesignEdit { path: string; relation?: string; change: Record<string, unknown>; revision?: number }
interface TargetEdit { target: Piece | Room | Path | Pattern<any> | Spot; relation?: string; change: Record<string, unknown>; revision?: number }
interface Revised { updated: string[]; revision: number }
interface DesignIssue { path: string; relation: string; kind: string; status: "violated" | "unresolved"; what?: string; expected?: number; actual?: number; error?: number; tolerance?: number; unit?: string; reason?: string; message?: string; sources: string[]; editable?: Record<string, Record<string, unknown>> }
interface DesignCheck { ok: boolean; checked: number; satisfied: number; violated: number; unchecked: number; unresolved: number; issues: DesignIssue[]; pending: { path: string; relation: string; reason: string; sources: string[] }[] }
interface DesignData { format: "livwerk.design"; version: number; roots: number[]; parts: object[]; cells: object[]; notes: { part: string; reason: string }[] }
interface DesignNode { id: string; kind: "piece" | "region" | "pattern" | "path" | "position" | "relation" | "joint" | "port"; type?: string; of?: string; data?: Record<string, unknown>; editable?: Record<string, unknown>; [key: string]: unknown }
interface DesignGraph { version: number; nodes: DesignNode[]; edges: { from: string; to: string; kind: string; [key: string]: unknown }[] }
type Within = number | [min: number | null, max: number | null];
interface Requirement { name?: string; tolerance?: number; clearance?: { to: Many<Piece>; min?: number; max?: number }; contact?: Many<Piece>; size?: { width?: Within; height?: Within; depth?: Within }; level?: true | number; flush?: [Spot, Spot]; inside?: Piece | Room; test?: (part: Piece) => boolean | { expected?: number; actual?: number; error?: number; what?: string } }
interface Pattern<T> extends Array<T> {
  readonly kind: string; readonly closed: boolean; readonly first: T; readonly last: T;
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Pattern<R>;
  filter(fn: (value: T, index: number, array: T[]) => unknown, self?: unknown): Pattern<T>;
  slice(start?: number, end?: number): Pattern<T>;
  reverse(): Pattern<T>;
  rotate(steps?: number): Pattern<T>;
  alternate(every: number): Pattern<T>[];
  alternate<R>(...turns: ((value: T, index: number, array: T[]) => R)[]): Pattern<R>;
  edges<R>(fn: (a: T, b: T, i: number, side?: Flank) => R): Pattern<R>;
  edges<R>(options: { except: Many<Flank | number> }, fn: (a: T, b: T, i: number, side?: Flank) => R): Pattern<R>;
  pairs<R>(fn: (a: T, b: T, i: number) => R): Pattern<R>;
  loop<R>(fn: (a: T, b: T, i: number) => R): Pattern<R>;
  loop<R>(options: { along: number }, fn: (a: Spot, b: Spot, i: number) => R): Pattern<R>;
  neighbors(index: number): T[];
  opposite(index: number): T;
  cross<U>(other: U[]): Pattern<T>;
  cross<U, R>(other: U[], fn: (a: T, b: U, row: number, column: number) => R): Pattern<R>;
  mirror(across?: Flank): Pattern<T>;
  transform(options: { shift?: Words; spin?: number; scale?: number }): Pattern<T>;
  project(target: Piece | Spot, along?: Side | V3): Pattern<Spot>;
  set(change: Record<string, unknown>): this;
  readonly rows: Pattern<T>[]; readonly columns: Pattern<T>[]; readonly boundary: Pattern<T>; readonly twins: [T, T][];
}
interface Corners<T> extends Pattern<T> {
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Corners<R>;
  readonly front: [T, T]; readonly back: [T, T]; readonly left: [T, T]; readonly right: [T, T];
}
interface Cells extends Pattern<Room> { readonly gaps: Room[]; readonly dividers: Pattern<Piece>; get(name: string): Room }
interface GridOptions { rows: number; columns: number; gap?: number }
interface RoomGrid { cells: Pattern<Room>; boundary: Pattern<Room>; horizontal: Pattern<Room>; vertical: Pattern<Room>; rows: Pattern<Room>[]; columns: Pattern<Room>[] }
interface Room {
  readonly border: Path; readonly mouth: Spot;
  readonly top: Spot; readonly bottom: Spot; readonly left: Spot; readonly right: Spot; readonly front: Spot; readonly back: Spot;
  readonly name?: string;
  named(name: string): Room;
  at(side: Flank | "center", offsets?: Offs): Spot;
  grid(options: GridOptions): RoomGrid;
  fit(target: BoardRecipe | BoardType | SpaceRecipe, options?: { gap?: RoomGap }): Piece;
  fill(target: Piece | BoardRecipe | BoardType | SpaceRecipe | ((size: RoomSize) => Piece), options?: { gap?: RoomGap }): Piece;
  slice(along: Side, at: number, thick: number): Room;
  rib(name: string, options: Make & { along?: Side; at?: number; thick: number }): Piece;
  rim(name: string, options: Make & ({ section: PairSize; radius?: never } | { radius: number; section?: never })): Piece;
  set(change: Record<string, unknown>): this;
}
interface RegionOptions { size: V3; center?: V3; up?: V3; front?: V3 }
declare function region(piece: Piece): Room;
declare function region(name: string, options: RegionOptions): Room;
declare function region(options: RegionOptions): Room;
interface Recipe<O, T> { (options?: Partial<O>): T; derive(options: Partial<O>): Recipe<O, T> }
type SpaceRecipe = Recipe<any, Piece> | Defined<any, Piece>;
declare function recipe<O, T>(make: (options: O) => T, defaults?: Partial<O>): Recipe<O, T>;
interface NamedFactory<O, T> { (name: string, options: O): T; (options: O): T }
interface Defined<O, T> extends NamedFactory<Partial<O>, T> { (name?: string): T; derive(options: Partial<O>): Defined<O, T> }
interface Definable<O, T> extends NamedFactory<O, T> { define(options: Partial<O>): Defined<O, T> }
type CornerBox = NamedFactory<Make & { from: V3; to: V3; size?: never }, Piece>;
interface SpanOptions { trim?: number | PairSize; front?: V3; spin?: number; below?: Piece; align?: Flank; offset?: Offs; gap?: number }
interface SupportOptions { to?: typeof ground | Spot | Piece | number; splay?: number; outward?: V3; sink?: number; along?: Side | "normal" | V3 }
interface SpanRecipe {
  between(a: Where, b: Where, options?: SpanOptions): Piece;
  support(anchor: Where, options?: SupportOptions): Piece;
  along(path: PathInput, options?: { loop?: boolean }): Piece;
  from(a: Where): { to(b: Where, options?: SpanOptions | SupportOptions): Piece };
  derive(options: Record<string, unknown>): SpanRecipe;
}
type RodSpan = Definable<Make & { radius: number; top?: number; height?: never }, SpanRecipe>;
declare var beam: Definable<Make & { section: PairSize }, SpanRecipe>;
declare var post: typeof beam;
interface BoardOptions extends Make { thick: number; up?: number; overhang?: number }
interface BoardRecipe {
  readonly thick: number;
  fit(room: Room, options?: { gap?: RoomGap }): Piece;
  cover(face: Spot, options?: { gap?: number; overhang?: number }): Piece;
  between(a: Spot, b: Spot, options?: { align?: Flank; gap?: RoomGap }): Piece;
  derive(options: Partial<BoardOptions>): BoardRecipe;
}
interface BoardType {
  (name: string, options: Partial<BoardOptions> & { size: PairSize }): Piece;
  (options: Partial<BoardOptions> & { size: PairSize }): Piece;
  (name?: string, options?: Partial<BoardOptions>): BoardRecipe;
  (options: Partial<BoardOptions>): BoardRecipe;
  derive(options: Partial<BoardOptions>): BoardType;
}
interface BoardFactory {
  (name: string, options: BoardOptions & { size: PairSize }): Piece;
  (options: BoardOptions & { size: PairSize }): Piece;
  (name: string, thick: number | BoardOptions, options?: Partial<BoardOptions>): BoardRecipe;
  (thick: number | BoardOptions, options?: Partial<BoardOptions>): BoardRecipe;
  define(options: BoardOptions): BoardType;
}
declare var board: BoardFactory;
type PanelInput = BoardType | BoardRecipe | BoardOptions | number | (() => BoardRecipe);
interface Spaced { readonly inside: Room; region(name: string): Room }
interface Hosted extends Piece { readonly inside: Room & ((x: never) => never); region(name: string): Room }
interface Framed extends Hosted { wall(side: Flank): Piece; readonly walls: Readonly<Partial<Record<Flank, Piece>>> }
type CaseOptions = Pick<Make, "mat" | "key" | "tags" | "float" | "through">;
type FrameOptions = CaseOptions & Partial<Record<Flank, PanelInput | false>> & ({ size: V3 } | { between: Piece[]; below: Piece; height: number; depth: number; gap?: number });
declare var frame: Definable<FrameOptions, Framed>;
declare var shell: Definable<CaseOptions & { size: V3; wall: PanelInput; open?: Many<Flank> }, Framed>;
interface TrayOptions extends CaseOptions { wall: PanelInput; bottom?: PanelInput; front?: PanelInput }
interface TrayFactory extends Definable<TrayOptions, (size: RoomSize) => Framed> {
  (name: string, options: TrayOptions & { size: V3 }): Framed;
  (options: TrayOptions & { size: V3 }): Framed;
}
declare var tray: TrayFactory;
interface RingOptions { count: number; radius?: number | string; span?: number; from?: number }
declare function ring(face: Spot, options: RingOptions): Pattern<Spot>;
declare function around<T>(face: Spot, options: RingOptions, fn: (at: Spot, index: number) => T): Pattern<T>;
declare function corners(face: Spot, options?: { inset?: number | PairSize }): Corners<Spot>;
declare function gridOn(face: Spot, options: GridOptions & { depth?: number }): RoomGrid & { anchors: Pattern<Spot> };
type LineOptions = { ends?: boolean } & ({ count: number; spacing?: never } | { spacing: number; count?: never });
declare function line(face: Spot, options: LineOptions & { along?: Side; inset?: number }): Pattern<Spot>;
declare function line(a: Where, b: Where, options: LineOptions): Pattern<Spot>;
declare function pairs<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
declare function cycle<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
declare function loop<R>(list: Piece[], options: { along: number }, fn: (a: Spot, b: Spot, index: number) => R): Pattern<R>;
declare function loop<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
type PortType = "hinge" | "slide" | "plug" | "fixed";
interface PivotPort { readonly name?: string; readonly type?: PortType; readonly axis: Line; readonly seat?: Spot; readonly size?: number; readonly play?: number; readonly range?: PairSize }
interface Piece { port(name: string, port: PivotPort): this; port(name: string): PivotPort; within(x: Piece, o?: At): this }
type Pivot = Piece | Line | PivotPort;
declare function hinge(name: string, still: Pivot, moving: Pivot, options?: { range?: PairSize; value?: number; gap?: number; seat?: [End, End] }): Bond;
declare function slide(name: string, still: Pivot, moving: Pivot, options?: { range?: PairSize; value?: number }): Bond;
declare function join(name: string, still: PivotPort, moving: PivotPort, options?: { range?: PairSize; value?: number; gap?: number; spin?: number }): Many<Bond>;
interface SectionSpec { readonly sectionPlan: unique symbol }
type SectionItem = PanelInput | SectionSpec | SpaceRecipe | ((size: RoomSize) => Piece);
declare function across(...sections: SectionItem[]): SectionSpec;
declare function down(...sections: SectionItem[]): SectionSpec;
declare function stack(...sections: SectionItem[]): SectionSpec;
declare function layers(...sections: SectionItem[]): SectionSpec;
declare function space(name: string, track?: RoomTrack, content?: SectionItem): SectionSpec;
declare function repeat(name: string, options: { along: Side; count: number; between?: PanelInput; content?: SectionItem }): SectionSpec;
declare function layout(name: string, options: CaseOptions & { size: V3 }, tree: SectionSpec): Hosted;
type FeatureShape = { at?: PairSize | Spot; free?: boolean } & ({ size: PairSize; round?: number } | { radius: number } | { slot: PairSize } | { outline: Dot[] });
type CutoutOptions = FeatureShape & CaseOptions & { depth?: number };
type BossOptions = FeatureShape & CaseOptions & { height: number; sink?: number };
interface BarOptions extends CaseOptions { along?: Side; width: number; length?: number; inset?: number; at?: number }
declare var strip: Definable<Make & { section: PairSize }, { along(path: PathInput | V3[], options?: { loop?: boolean }): Piece }>;
interface Spot {
  readonly border: Path; readonly normal: V3; readonly position: V3; readonly size: [number, number];
  region(depth: number, options?: { inset?: number }): Room;
  cutout(name: string, options: CutoutOptions): Room;
  recess(name: string, options: CutoutOptions & { depth: number }): Room;
  boss(name: string, options: BossOptions): Room;
  rib(name: string, options: BarOptions & { height: number }): Room;
  groove(name: string, options: BarOptions & { depth: number }): Room;
  groove(name: string, options: { along: Path | Contour3; width: number; depth: number }): Piece;
  drill(at: Many<Spot> | PairSize | PairSize[], options: { name?: string; radius: number; depth?: number; counterbore?: { radius: number; depth: number }; countersink?: number }): Pattern<Room>;
  vents(options: { name?: string; count: number; size: PairSize; gap: number; round?: number; depth?: number }): Pattern<Room>;
  feet(options: Make & { name?: string; inset: number | PairSize; radius: number; height: number }): Pattern<Piece>;
  lip(options: CaseOptions & { name?: string; thick: number; height: number; inset?: number }): Piece;
}
interface Line { chamfer(width: number): Piece; round(radius: number): Piece }
interface Rim3 { chamfer(width: number): Piece; round(radius: number): Piece }
interface Piece { opening(name: string): Room; shell(options: { wall: number; open?: Many<Flank> | false }): this & Spaced }
declare function gusset(name: string, a: Spot, b: Spot, options: Make & { size: number | PairSize; thick: number; at?: number; hollow?: number }): Piece;
declare function gusset(a: Spot, b: Spot, options: Make & { size: number | PairSize; thick: number; at?: number; hollow?: number }): Piece;
type Play = number | "press" | "snug" | "sliding" | "loose";
declare function mortise(end: Spot, into: Spot, options: { name?: string; depth: number; size?: PairSize; radius?: number; round?: number; at?: PairSize; play?: Play; room?: number }): { tenon: Room; mortise: Room };
interface Path {
  readonly closed: boolean; readonly length: number; readonly span: number; readonly points: V3[]; readonly normal: V3; readonly rim: V3[];
  at(t: number): V3;
  tangent(t: number): V3;
  sample(options?: { count?: number; spacing?: number; start?: number }): V3[];
  anchors(options: { start?: number; ends?: boolean; normal?: "up" | "out" | "in" } & ({ count: number; spacing?: never } | { spacing: number; count?: never })): Pattern<Spot>;
  offset(distance: number, lift?: number): Path;
  round(radius: number, options?: { segs?: number }): Path;
  segment(from: number, to: number): Path;
  reverse(): Path;
  set(change: Record<string, unknown>): this;
}
type PathInput = Path | Contour3 | Rim3;
declare function path(from: Piece | Spot | Room | Path | Contour3 | Rim3 | Line | Where[], options?: { closed?: boolean; smooth?: boolean }): Path;
declare function parabola(a: Where, b: Where, options?: { sag?: number; rise?: number }): Path;
declare function arc(a: Where, b: Where, options: { rise: number }): Path;
declare function planks(path: Path, options: Make & { name?: string; count: number; width: number; thick?: number; gap?: string | number; follow?: "tangent" | "level" }): Pattern<Piece>;
declare function row<T>(options: { between: [Path | Piece | [Where, Where], Path | Piece | [Where, Where]]; ends?: boolean; match: "vertical" | "across" | "fraction" | "nearest" } & ({ count: number; spacing?: never } | { count?: never; spacing: number }), fn: (a: Spot, i: number, b: Spot) => T): Pattern<T>;
type Handle = "knob" | "pull" | false | (() => Piece);
interface PullOptions { length?: number; section?: PairSize; reach?: number; mat?: Look }
interface CabinetOptions { size: V3; panel?: number | BoardOptions; back?: number; plinth?: number; overhang?: number; columns?: number | RoomTrack[]; rows?: number | RoomTrack[] | ((column: number) => number | RoomTrack[] | undefined); mat?: Look; fill?: (cell: Room, column: number, row: number) => SpaceRecipe | Piece | null | undefined | void }
interface TableOptions { size: V3; thick?: number; leg?: number | PairSize; inset?: number; splay?: number; apron?: PairSize | false; round?: number; mat?: Look }
declare var furniture: {
  cabinet(name: string, options: CabinetOptions): Piece; cabinet(options: CabinetOptions): Piece;
  table(name: string, options: TableOptions): Piece; table(options: TableOptions): Piece;
  stool(name: string, options?: { height?: number; radius?: number; thick?: number; legs?: number; splay?: number; rung?: number | false; mat?: Look }): Piece; stool(options?: { height?: number; radius?: number; thick?: number; legs?: number; splay?: number; rung?: number | false; mat?: Look }): Piece;
  drawer(options?: { wall?: number; bottom?: number; front?: number; mat?: Look; metal?: Look; handle?: Handle; travel?: number; open?: number; play?: number }): SpaceRecipe;
  door(options?: { thick?: number; side?: "left" | "right"; mat?: Look; metal?: Look; panel?: boolean | { rail?: number; inset?: number; glass?: Look }; handle?: Handle; open?: number; limit?: number; play?: number }): SpaceRecipe;
  panelled(name: string, options: { size: V3; rail?: number; inset?: number; mat?: Look; glass?: Look }): Piece;
  shelves(room: Room, options?: { count?: number; thick?: number; mat?: Look }): Cells;
  pull(options?: PullOptions): Piece; pull(name: string, options?: PullOptions): Piece;
  knob(options?: { radius?: number; height?: number; mat?: Look }): Piece; knob(name: string, options?: { radius?: number; height?: number; mat?: Look }): Piece;
};
interface WallOpening { size: PairSize; sill?: number; at?: number }
interface RailingOptions { height?: number; spacing?: number; post?: number; rail?: number; lines?: number; mat?: Look }
interface TrussOptions { bays?: number; chord?: number; web?: number; mat?: Look }
declare var building: {
  wall(name: string, options: { length: number; height?: number; thick?: number; mat?: Look; openings?: Record<string, WallOpening> }): Piece;
  window(options?: { frame?: number; depth?: number; rows?: number; columns?: number; bar?: number; glass?: number; sill?: number; mat?: Look; pane?: Look }): SpaceRecipe;
  door(options?: { frame?: number; depth?: number; thick?: number; side?: "left" | "right"; open?: number; limit?: number; play?: number; mat?: Look; leaf?: Look; metal?: Look; handle?: false | (() => Piece) }): SpaceRecipe;
  room(name: string, options: { size: V3; thick?: number; floor?: number; mat?: Look; floorMat?: Look; openings?: Partial<Record<"front" | "back" | "left" | "right", Record<string, WallOpening>>> }): Piece;
  fill(wall: Piece, recipes: Record<string, SpaceRecipe>): Piece[];
  railing(name: string, along: PathInput | Where[], options?: RailingOptions): Piece; railing(along: PathInput | Where[], options?: RailingOptions): Piece;
  truss(name: string, lower: PathInput | Where[], upper: PathInput | Where[], options?: TrussOptions): Piece; truss(lower: PathInput | Where[], upper: PathInput | Where[], options?: TrussOptions): Piece;
};
type Thread = "M2" | "M2.5" | "M3" | "M4" | "M5" | "M6" | "M8" | "M10" | "M12" | "M16" | "M20";
declare var machine: {
  metric(size: Thread): { radius: number; clearance: number; tapped: number; flats: number; head: number; nut: number; cap: number; capHeight: number };
  bolt(size: Thread, options?: { length?: number; head?: "hex" | "socket"; mat?: Look }): Piece;
  nut(size: Thread, options?: { mat?: Look }): Piece;
  washer(size: Thread, options?: { mat?: Look }): Piece;
  fasten(face: Spot, at: Many<Spot> | PairSize | PairSize[], size: Thread, options?: { length?: number; head?: "hex" | "socket"; washer?: boolean; depth?: number; hole?: string; mat?: Look }): Pattern<Piece>;
  standoff(size: Thread, options?: { height?: number; radius?: number; mat?: Look }): Piece;
  bearing(options?: { bore?: number; outer?: number; width?: number; balls?: number; mat?: Look }): Piece;
  shaft(options: { radius: number; length: number; chamfer?: number; mat?: Look }): Piece;
  flange(options: { radius: number; thick?: number; bore?: number; bolts?: number; size?: Thread; hub?: { radius: number; height: number }; mat?: Look }): Piece;
  bracket(options: { size: V3; thick?: number; holes?: number; thread?: Thread; gusset?: boolean; mat?: Look }): Piece;
};
interface EnclosureOptions { size: V3; wall?: number; lid?: number; lip?: number; round?: number; play?: number; mat?: Look; lidMat?: Look; screws?: { thread?: Thread; inset?: number }; vents?: { side?: Flank; count?: number; size?: PairSize; gap?: number }; feet?: true | { inset?: number; radius?: number; height?: number; mat?: Look }; board?: { size: PairSize; rise?: number; thick?: number; mat?: Look } }
declare var casing: {
  enclosure(name: string, options: EnclosureOptions): Piece & { readonly space: Room }; enclosure(options: EnclosureOptions): Piece & { readonly space: Room };
  standoffs(floor: Spot, at: (Spot | PairSize)[], options?: { name?: string; height?: number; radius?: number; thread?: Thread }): Room[];
};

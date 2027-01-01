type PairSize = [number, number];
interface LengthConvert { (n: number): number; (v: PairSize): PairSize; (v: V3): V3; (v: number[]): number[] }
declare var mm: LengthConvert;
declare var cm: LengthConvert;
interface DesignRule { kind: string; sources: string[]; [key: string]: unknown }
interface DesignPart { path: string; parent?: string; kind: string; size?: V3; relations: DesignRule[] }
interface PieceDescription { relations?: DesignRule[] }
interface Cells extends Array<Room> { readonly gaps: Room[]; readonly dividers: Piece[]; get(name: string): Room }
interface GridOptions { rows: number; columns: number; gap?: number }
interface RoomGrid { cells: Room[]; boundary: Room[]; horizontal: Room[]; vertical: Room[]; rows: Room[][]; columns: Room[][] }
interface Room {
  readonly border: Contour3;
  readonly name?: string;
  named(name: string): Room;
  at(side: Flank | "center", offsets?: Offs): Spot;
  grid(options: GridOptions): RoomGrid;
  split(options: { along: Side; names?: readonly string[]; divider: PanelInput; gap?: never } & ({ count: number; item?: number; tracks?: never } | { count: "auto"; item: number; tracks?: never } | { tracks: readonly RoomTrack[]; count?: never; item?: never })): Cells;
  fit(target: BoardRecipe | BoardType, options?: { gap?: RoomGap }): Piece;
  fill(target: Piece | BoardRecipe | BoardType | ((size: RoomSize) => Piece), options?: { gap?: RoomGap }): Piece;
}
interface RegionOptions { size: V3; center?: V3; up?: V3; front?: V3 }
declare function region(name: string, options: RegionOptions): Room;
declare function region(options: RegionOptions): Room;
interface Recipe<O, T> { (options?: Partial<O>): T; derive(options: Partial<O>): Recipe<O, T> }
declare function recipe<O, T>(make: (options: O) => T, defaults?: Partial<O>): Recipe<O, T>;
interface NamedFactory<O, T> { (name: string, options: O): T; (options: O): T }
interface Defined<O, T> extends NamedFactory<Partial<O>, T> { (name?: string): T; derive(options: Partial<O>): Defined<O, T> }
interface Definable<O, T> extends NamedFactory<O, T> { define(options: Partial<O>): Defined<O, T> }
type CornerBox = NamedFactory<Make & { from: V3; to: V3; size?: never }, Piece>;
interface SpanOptions { trim?: number | PairSize; front?: V3; spin?: number; below?: Piece; align?: Flank; offset?: Offs; gap?: number }
interface SupportOptions { to?: typeof ground | Spot | number; splay?: number; outward?: V3; sink?: number }
interface SpanRecipe {
  between(a: Where, b: Where, options?: SpanOptions): Piece;
  support(anchor: Where, options?: SupportOptions): Piece;
  from(a: Where): { to(b: Where, options?: SpanOptions | SupportOptions): Piece };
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
interface Framed extends Piece { wall(side: Flank): Piece; readonly inside: Room & ((x: Piece, o?: At) => this); readonly walls: Readonly<Partial<Record<Flank, Piece>>>; region(name: string): Room }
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
interface Arrangement<T> extends Array<T> {
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Arrangement<R>;
  edges<R>(fn: (a: T, b: T, i: number, side?: Flank) => R): R[];
  edges<R>(options: { except: Many<Flank | number> }, fn: (a: T, b: T, i: number, side?: Flank) => R): R[];
  pairs<R>(fn: (a: T, b: T, i: number) => R): R[];
  loop<R>(fn: (a: T, b: T, i: number) => R): R[];
  loop<R>(options: { along: number }, fn: (a: Spot, b: Spot, i: number) => R): R[];
}
interface Corners<T> extends Arrangement<T> {
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Corners<R>;
  readonly front: [T, T]; readonly back: [T, T]; readonly left: [T, T]; readonly right: [T, T];
}
interface RingOptions { count: number; radius?: number | string; span?: number; from?: number }
declare function ring(face: Spot, options: RingOptions): Arrangement<Spot>;
declare function around<T>(face: Spot, options: RingOptions, fn: (at: Spot, index: number) => T): Arrangement<T>;
declare function corners(face: Spot, options?: { inset?: number | PairSize }): Corners<Spot>;
declare function gridOn(face: Spot, options: GridOptions & { depth?: number }): RoomGrid & { anchors: Arrangement<Spot> };
declare function pairs<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): R[];
declare function cycle<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): R[];
declare function loop<R>(list: Piece[], options: { along: number }, fn: (a: Spot, b: Spot, index: number) => R): R[];
declare function loop<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): R[];
interface PivotPort { readonly axis: Line; readonly seat: Spot }
interface Piece { port(name: string, port: PivotPort): this; port(name: string): PivotPort }
type Pivot = Piece | Line | PivotPort;
declare function hinge(name: string, still: Pivot, moving: Pivot, options?: { range?: PairSize; value?: number; gap?: number; seat?: [End, End] }): Bond;
interface SectionSpec { readonly sectionPlan: unique symbol }
type SectionItem = PanelInput | SectionSpec;
declare function across(...sections: SectionItem[]): SectionSpec;
declare function down(...sections: SectionItem[]): SectionSpec;
declare function stack(...sections: SectionItem[]): SectionSpec;
declare function layers(...sections: SectionItem[]): SectionSpec;
declare function space(name: string, track?: RoomTrack, content?: SectionItem): SectionSpec;
declare function repeat(name: string, options: { along: Side; count: number; between?: PanelInput; content?: SectionItem }): SectionSpec;
declare function layout(name: string, options: CaseOptions & { size: V3 }, tree: SectionSpec): Piece & { region(name: string): Room; readonly inside: Room & Piece["inside"] };
interface OpeningOptions { size: PairSize; at?: PairSize; depth?: number; round?: number }
declare var strip: NamedFactory<Make & { section: PairSize }, { along(path: Contour3 | V3[]): Piece }>;
interface Spot {
  readonly border: Contour3;
  cutout(name: string, options: OpeningOptions): Room;
  vents(options: Omit<OpeningOptions, "at"> & { name?: string; count: number; gap: number }): Room[];
  feet(options: Make & { name?: string; inset: number | PairSize; radius: number; height: number }): Piece[];
  lip(options: CaseOptions & { name?: string; thick: number; height: number }): Framed;
}
interface Piece { opening(name: string): Room }
interface ElevationPath { readonly span: number; at(t: number): V3; tangent(t: number): V3; sample(options?: { count?: number }): V3[] }
declare function parabola(a: Where, b: Where, options?: { sag?: number; rise?: number }): ElevationPath;
declare function arc(a: Where, b: Where, options: { rise: number }): ElevationPath;
declare function planks(path: ElevationPath, options: Make & { name?: string; count: number; width: number; thick?: number; gap?: string | number; follow?: "tangent" | "level" }): Piece[];
declare function row<T>(options: { between: [ElevationPath | [Where, Where], ElevationPath | [Where, Where]]; ends?: boolean; match: "vertical" } & ({ count: number; spacing?: never } | { count?: never; spacing: number }), fn: (a: V3, i: number, b: V3) => T): T[];

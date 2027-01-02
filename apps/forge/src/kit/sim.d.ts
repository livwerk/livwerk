type Time = number;
interface Impact { time: Time; a: string; b: string; at: V3; normal: V3; velocity: V3; speed: number; impulse: number }
interface Moment { center: V3; low: V3; high: V3; velocity: V3 }
interface Simulated {
  calm: boolean; cached: boolean; ms: number; fault: string | null; breaks: [string, Time][];
  hits(a?: Many<Piece> | string, b?: Many<Piece> | string): Impact[];
  landed(who: Many<Piece> | string): Time | null;
  at(who: Many<Piece> | string, time: Time): Moment; at(who: Many<Piece> | string, times: Time[]): Moment[];
  inside(liquid: Liquid, who: Many<Piece>, time?: Time): number;
  of(who: Piece | Liquid | string): { kind: "cloth" | "jelly" | "rope" | "liquid"; liters?: number; landed?: Time | null; still?: Time | null; stretch?: number; deep?: number; crossings?: number; volume?: [low: number, high: number]; pull?: number; pieces?: number } | null;
}
declare function simulate(secs?: number): Simulated;
type Cut = { at: Time; where?: number };
interface Cord { from: Where; to?: Where; length?: number; slack?: number; stiff?: number; damp?: number; grip?: number; mat?: Look; cut?: Cut | Cut[]; tags?: string | string[]; key?: string | number }
declare function rope(name: string, o: Cord & { radius?: number; twist?: boolean | number }): Piece;
declare function chain(name: string, o: Cord & { link?: number; wire?: number }): Piece;
interface Liquid { readonly name: string; toString(): string }
type Brew = "water" | "tea" | "wine" | "juice" | "milk" | "oil" | "honey" | "chocolate" | "paint";
type LiquidSpec = Brew | { kind?: Brew; color?: Hex; clarity?: number; viscosity?: number; tension?: number; density?: number; cling?: number; mat?: Look };
declare function pour(from: Where, o?: { of?: Of; liters?: number; at?: Begin; for?: Time; rate?: number; radius?: number; speed?: number; dir?: Words; rough?: number; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
declare function fluid(container: Many<Piece> | string, o?: { of?: Of; fill?: number; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
declare function splash(at: Where, o?: { of?: Of; liters?: number; at?: Begin; volume?: number; speed?: number; spread?: number; dir?: Words; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
declare function wet<T extends Many<Piece> | string>(who: T, o?: { at?: Time; until?: Time; amount?: number; dry?: Time; soak?: Time }): T;
declare function water(name: string, size: number | [number, number], o?: { depth?: number; flow?: Words; rough?: number; foam?: number; spray?: number; color?: Hex; clear?: number; seed?: number; [more: string]: unknown }): Piece;

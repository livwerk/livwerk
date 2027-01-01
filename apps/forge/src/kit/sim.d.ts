type Time = number;
interface Impact { time: Time; a: string; b: string; at: V3; normal: V3; velocity: V3; speed: number; impulse: number }
interface Moment { center: V3; low: V3; high: V3; velocity: V3 }
interface Simulated {
  calm: boolean; cached: boolean; ms: number; fault: string | null; breaks: [string, Time][];
  hits(a?: Many<Piece> | string, b?: Many<Piece> | string): Impact[];
  landed(who: Many<Piece> | string): Time | null;
  at(who: Many<Piece> | string, time: Time): Moment; at(who: Many<Piece> | string, times: Time[]): Moment[];
  of(who: Piece | string): { kind: "cloth" | "jelly" | "rope"; landed?: Time | null; still?: Time | null; stretch?: number; deep?: number; crossings?: number; volume?: [low: number, high: number]; pull?: number; pieces?: number } | null;
}
declare function simulate(secs?: number): Simulated;
type Cut = { at: Time; where?: number };
interface Cord { from: Where; to?: Where; length?: number; slack?: number; stiff?: number; damp?: number; grip?: number; mat?: Look; cut?: Cut | Cut[]; tags?: string | string[]; key?: string | number }
declare function rope(name: string, o: Cord & { radius?: number; twist?: boolean | number }): Piece;
declare function chain(name: string, o: Cord & { link?: number; wire?: number }): Piece;

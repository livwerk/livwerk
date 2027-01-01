declare function simulate(secs?: number): { calm: boolean; cached: boolean; ms: number };
type Cut = { at: number; where?: number };
interface RopeSpec { from: Where; to?: Where; length?: number; slack?: number; stiff?: number; damp?: number; grip?: number; mat?: Look; cut?: Cut | Cut[]; tags?: string | string[]; key?: string | number }
declare function rope(name: string, o: RopeSpec & { radius?: number; twist?: boolean | number }): Piece;
declare function chain(name: string, o: RopeSpec & { link?: number; wire?: number }): Piece;

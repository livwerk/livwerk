interface FurPoint { at: V3; to: V3 }
interface FurOptions {
  length?: number; width?: number; thick?: number; density?: number; vary?: number;
  fluff?: number; frizz?: number; curl?: number; clump?: number; wisps?: number; ruffle?: number; lean?: number; comb?: string | V3 | Offs; droop?: number; taper?: number;
  color?: string; tip?: string; shade?: number; rough?: number; soft?: number; gloss?: number;
  clear?: Many<Piece>; gap?: number; mask?: (p: FurPoint) => number; long?: (p: FurPoint) => number; paint?: (p: FurPoint) => string | [string, string] | undefined;
  wet?: number | [number, number][]; sway?: boolean; stiff?: number; drag?: number;
  seed?: number; name?: string; key?: string | number; tags?: string[];
}
declare function fur(on: Many<Piece>, options?: FurOptions): Piece;

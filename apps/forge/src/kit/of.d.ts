interface Stuff { like: string; density?: number; soft?: number; grip?: number; bounce?: number; breaks?: number; soak?: number; thin?: number; viscosity?: number; tension?: number; color?: Hex; clarity?: number; [look: string]: unknown }
type Of = string | Stuff;
type Begin = Time | { hit: [Piece | string, Piece | string]; from?: number; nth?: number };
interface Make { of?: Of; wet?: number }
interface Cord { of?: Of }
interface Spot { along(share: number): Spot }

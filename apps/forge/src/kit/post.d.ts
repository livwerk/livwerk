type Instrument = "bell" | "pluck" | "mallet" | "pad" | "bass" | "pipe";
type Effect = "tick" | "clunk" | "clink" | "splash" | "drip" | "whoosh" | "rustle" | "flap" | "boing" | "thud" | "chirp" | "ring" | "lamp" | "hum";
declare function sound(kind: Effect, how?: { at?: number; for?: number; gain?: number; pan?: number; pitch?: number; times?: number; every?: number }): void;
declare function melody(instrument: Instrument, notes: string, how?: { at?: number; beat?: number; gain?: number; pan?: number; hold?: number; shift?: number }): number;
interface Title { at?: number; for?: number; size?: number; place?: "center" | "left" | "right" | "top" | "bottom" | [across: number, down: number]; align?: "left" | "center" | "right"; color?: string; fade?: number; bold?: number; spacing?: number; leading?: number; shadow?: number; font?: string }
declare function title(text: string, how?: Title): void;
declare function caption(text: string, how?: Title): void;
type Tone = number | [red: number, green: number, blue: number];
declare function grade(look: { exposure?: number; contrast?: number; saturation?: number; warmth?: number; tint?: number; shadows?: Tone; highlights?: Tone; lift?: Tone; gamma?: Tone; gain?: Tone; vignette?: number; grain?: number }): void;
declare function clip(path: string, how?: { from?: number; to?: number; for?: number; fade?: number }): { secs: number; start: number; end: number; at(k: number): number };

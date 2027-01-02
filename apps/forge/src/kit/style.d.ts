interface WoodLook { color?: Hex; ring?: number; contrast?: number; finish?: "raw" | "satin" | "oiled" | "lacquered"; seed?: number; grain?: "w" | "h" | "d" }
type MatOf<O> = (o?: O) => Look;
interface MatSet extends Record<"gold" | "silver" | "brass" | "copper" | "steel" | "chrome" | "satin" | "silk" | "velvet" | "glass" | "frostedGlass" | "ceramic" | "pearl" | "gem" | "emissive" | "plastic" | "rubber", MatOf<MatHow>>, Record<"oak" | "walnut" | "maple" | "pine" | "cherry" | "mahogany" | "teak" | "ash" | "birch" | "ebony", MatOf<WoodLook>> {
  leather: MatOf<{ color?: Hex; grain?: number; polish?: number; age?: number }>;
  suede: MatOf<{ color?: Hex }>;
  concrete: MatOf<{ color?: Hex; finish?: "smooth" | "polished" | "formed"; pores?: number; seed?: number }>;
  terrazzo: MatOf<{ color?: Hex; chips?: Hex[]; size?: number; seed?: number }>;
  marble: MatOf<{ color?: Hex; vein?: Hex; contrast?: number; polish?: number; seed?: number }>;
  granite: MatOf<{ color?: Hex; grain?: number; polish?: number; seed?: number }>;
  stone: MatOf<{ color?: Hex; seed?: number }>;
  terracotta: MatOf<{ color?: Hex; seed?: number }>;
  linen: MatOf<{ color?: Hex; thread?: number }>;
  denim: MatOf<{ color?: Hex; thread?: number }>;
  wool: MatOf<{ color?: Hex; thread?: number }>;
  paper: MatOf<{ color?: Hex }>;
  carPaint: MatOf<{ color?: Hex; flake?: number }>;
  water: MatOf<{ tint?: Hex; clarity?: number; ripple?: number; size?: number; seed?: number }>;
  jelly: MatOf<{ color?: Hex; clarity?: number; rough?: number }>;
  ice: MatOf<{ tint?: Hex; frost?: number; cracks?: number; seed?: number }>;
}
declare var mat: Readonly<MatSet>;
type Tint = Hex | [number, number, number];
type StyleName = "realistic" | "anime" | "illustration";
interface StyleKnob { value?: number | Tint; min?: number; max?: number; note?: string; to: Many<string> }
interface StyleLight {
  lamps?: { from: Words; color?: Tint; power?: number; size?: number; focus?: number; aspect?: number }[];
  sky?: { top?: Tint; horizon?: Tint; ground?: Tint; strength?: number }; floor?: { color?: Tint; rough?: number; shine?: number }; back?: { top?: Tint; horizon?: Tint };
  lens?: number; blur?: number; glow?: number; fog?: number;
  display?: { exposure?: number; contrast?: number; white?: number; saturation?: number; bloom?: number; vignette?: number; grain?: number; temp?: number; lift?: number };
}
interface StyleShade { model?: "trace" | "cel" | "paint"; tones?: number; simplify?: number; chroma?: number; light?: number; gloss?: number; metal?: number; rim?: number; rim_width?: number; rim_color?: Tint; edge_warmth?: number; aa?: number; warm?: Tint; steps?: number; unify?: number; brush?: number; detail?: number; glass?: number; jitter?: number; hold?: number }
interface StyleShadow { color?: Tint; tint?: number; dark?: number; deep?: number; edge?: number; soft?: number; contact?: number; reach?: number; rays?: number; spread?: number; strength?: number }
interface StyleLine { width?: number; color?: Tint; inner?: number; crease?: number; wobble?: number; light?: number; trace?: number; strength?: number; loose?: number }
interface StyleBack { top?: Tint; horizon?: Tint; floor?: Tint; clouds?: number; cloud?: Tint; cloud_shade?: Tint; pool?: number; pool_shade?: number; pool_turn?: number; paper?: Tint; wash?: Tint; wash2?: Tint; room?: number; strength?: number; grain?: number; tooth?: number }
type StylePass = { id?: string } & ({ pass: "grade"; contrast?: number; saturation?: number; lift?: number; temp?: number; gamma?: number; shadows?: Tint; highlights?: Tint; split?: number } | { pass: "bloom"; amount?: number; at?: number; radius?: number } | { pass: "vignette"; amount?: number; color?: Tint } | { pass: "grain"; amount?: number } | { pass: "paper"; amount?: number; size?: number } | { pass: "halftone"; size?: number; amount?: number; turn?: number; color?: Tint });
interface StyleShader { stage: "surface" | "post" | "compute"; code: string; fallback: "skip" | StylePass; inputs?: string[]; params?: Record<string, { value: number | Tint; min?: number; max?: number; note?: string }>; size?: [number, number]; steps?: number; note?: string }
interface StyleSpec {
  api: 1; title?: string; note?: string; base?: StyleName | string;
  light?: StyleLight; shade?: StyleShade; shadow?: StyleShadow; line?: StyleLine; back?: StyleBack;
  post?: (StylePass | ({ shader: string; id?: string } & Record<string, unknown>))[]; shaders?: Record<string, StyleShader>;
  params?: Record<string, StyleKnob>; presets?: Record<string, Record<string, unknown>>;
}
interface StylePack { readonly kind: "livwerk.style"; readonly name: string; readonly pack: Readonly<StyleSpec> }
declare function style(name: string, pack: StyleSpec): StylePack;
type Fate = "full" | "baked" | "still" | "close" | "none";
interface MaterialSupport { material: string; pieces: number; on: string[]; cpu: Fate; gpu: Fate; web: Fate; glb: Fate; changes: { what: string; why: string; cpu?: Fate; gpu?: Fate; web?: Fate; glb?: Fate }[] }
interface StyleScene {
  style(which?: StyleName | StylePack | null, options?: { preset?: string; [param: string]: unknown }): object | null;
  styles(): { name: string; title?: string; note?: string; model: string; params: Record<string, StyleKnob>; presets: string[]; shaders: { name: string; stage: string; fallback: unknown }[] }[];
  materials(who?: Many<Piece | string>): MaterialSupport[];
}

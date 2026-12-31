declare module "part:*" {
  import type { PartDef, PartFactory } from "livwerk";
  export const part: PartDef;
  const make: PartFactory;
  export default make;
}
declare module "asset:*" {
  import type { Hex, Layer } from "livwerk";
  const use: ((o?: { tile?: number; color?: Hex; bump?: number; rough?: number; on?: Layer | Layer[]; name?: string; [more: string]: unknown }) => any) & { readonly mat?: never };
  export default use;
}

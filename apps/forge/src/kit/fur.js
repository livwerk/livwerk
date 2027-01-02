"use strict";
(() => {
  const { V, Fr, X, Y, Z, Piece } = K;
  const NUM = ["length", "width", "density", "thick", "vary", "fluff", "frizz", "curl", "clump", "wisps", "ruffle", "lean", "droop", "taper", "shade", "rough", "soft", "gloss", "gap", "seed", "stiff", "drag"];
  const FREE = ["color", "tip", "comb", "clear", "mask", "long", "paint", "wet", "sway", "name", "key", "tags"];
  const coats = [];
  const list = (x, who) => K.flat(x).map((p) => {
    if (!(p instanceof Piece)) throw new Error(who + " expects a part or a list of parts");
    return p;
  });
  const leaves = (l) => [...new Set(l.flatMap(K.leavesOf))].filter((p) => !p.hidden && !p.fur);
  const box = (l) => {
    const all = l.map((p) => K.guessed(() => K.box(p)));
    const lo = all.map((b) => b.lo).reduce((a, b) => a.map((x, i) => Math.min(x, b[i]))), hi = all.map((b) => b.hi).reduce((a, b) => a.map((x, i) => Math.max(x, b[i])));
    return [lo, hi];
  };
  API.fur = (on, o = {}) => {
    const hosts = list(on, "fur"), who = "fur", odd = Object.keys(o).find((k) => !NUM.includes(k) && !FREE.includes(k));
    if (!hosts.length) throw new Error("fur expects a part first: fur(body, { length: 0.012, color: \"#e8a153\", tip: \"#fff0bd\" })");
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + [...NUM, ...FREE].join(", "));
    for (const k of NUM) if (o[k] !== undefined && !(Number.isFinite(o[k]) && o[k] >= 0)) throw new Error(who + " " + k + " must be a number of at least 0, got " + K.lit(o[k]));
    for (const k of ["mask", "long", "paint"]) if (o[k] !== undefined && typeof o[k] !== "function") throw new Error(who + " " + k + " expects a function of a point on the surface: " + k + ": ({ at, to }) => " + { mask: "at[1] > 0 ? 1 : 0", long: "1 + at[1]", paint: "at[1] > 0.02 ? \"#f08a3c\" : undefined" }[k]);
    const wet = o.wet === undefined || Number.isFinite(o.wet) ? o.wet : o.wet.map?.((k) => [].concat(k).map(Number));
    if (o.wet !== undefined && (wet === undefined || Array.isArray(wet) && !wet.every((k) => k.length === 2 && k.every(Number.isFinite)))) throw new Error(who + " wet expects an amount from 0 to 1, or keys [[seconds, amount], …]");
    const id = K.fresh("_fur"), mat = K.unique("fur"), quiet = K.quiet;
    K.quiet = true;
    API.forge.call("mat.set", { name: mat, color: "#ffffff", kind: "hair", two_sided: true });
    K.quiet = quiet;
    const p = new Piece(o.name ?? "fur", "mesh", { id, get box() { return box(hosts); } }, { mat: { mat }, float: true, through: true, key: o.key, tags: o.tags });
    Object.assign(p, { own: true, redo: ["mesh.plane", { w: 1e-4, d: 1e-4, cuts: [1, 1] }], scan: true, asis: true, fur: { hosts, clear: o.clear === undefined ? [] : list(o.clear, "fur clear"), o: { ...o, wet }, mat } });
    coats.push(p);
    return p;
  };
  const way = (p, c) => (c === undefined ? undefined : K.isPlain(c) ? V.norm(K.offset(c, () => 0, "fur comb")) : typeof c === "string" ? V.norm(Fr.dir(p.world(), K.WORDS[c])) : V.norm(c));
  const marks = (fur, ids) => {
    const { mask, long, paint } = fur.o;
    if (!mask && !long && !paint) return undefined;
    const { at, to } = engine.call("fur.probe", { on: ids, count: 6000 }), f = Fr.inv(fur.hosts[0].world()), l = [];
    for (let i = 0; i < at.length; i += 3) {
      const q = { at: Fr.point(f, at.slice(i, i + 3)), to: V.norm(Fr.dir(f, to.slice(i, i + 3))) };
      const thick = mask ? Number(mask(q)) : 1, far = long ? Number(long(q)) : 1, c = paint?.(q), [color, tip] = Array.isArray(c) && typeof c[0] !== "number" ? c : [c, undefined];
      if (!Number.isFinite(thick) || !Number.isFinite(far)) throw new Error("fur " + (Number.isFinite(thick) ? "long" : "mask") + " must return a number, 0 to 1 for mask and a length factor for long");
      l.push({ thick, long: far, color: color ?? undefined, tip: tip ?? undefined });
    }
    return { at, list: l };
  };
  K.comb = () => {
    if (K.testing || K.feeling) return;
    for (const p of coats) {
      const { fur } = p, root = K.roots().some((r) => r === p || K.leavesOf(r).includes(p));
      if (!p.ids || !root) continue;
      const ids = [...new Set(leaves(fur.hosts).flatMap((q) => q.ids ?? []))], clear = [...new Set(leaves(fur.clear).flatMap((q) => q.ids ?? []))].filter((id) => !ids.includes(id));
      if (!ids.length) throw new Error(K.say(p) + " grows on a part that is not in the model. Keep " + fur.hosts.map(K.say).join(", "));
      const { mask, long, paint, comb, clear: _, name, key, tags, sway, stiff, drag, ...rest } = fur.o, was = K.quiet;
      K.quiet = true;
      try {
        const args = JSON.parse(JSON.stringify({ id: p.ids[0], on: ids, clear, mat: fur.mat, comb: way(fur.hosts[0], comb), marks: marks(fur, ids), ...rest })), told = K.short(JSON.stringify([args, engine.call("__marks", ids)]));
        if (fur.told === told) continue;
        fur.told = told;
        fur.grown = API.forge.call("fur.grow", args);
      } finally {
        K.quiet = was;
      }
    }
  };
  K.groom = (secs) => {
    K.comb();
    const due = coats.filter(({ fur: f }) => f.grown && f.o.sway !== false && f.swayed !== f.told + secs);
    if (!due.length) return;
    const was = K.quiet;
    K.quiet = true;
    try {
      API.forge.call("fur.sway", JSON.parse(JSON.stringify({ list: due.map((p) => ({ id: p.ids[0], stiff: p.fur.o.stiff, drag: p.fur.o.drag })), secs, wind: K.air?.wind, gust: K.air?.gust, ...(secs > 0 ? K.sampled(0, secs, 30, true) : {}) })));
    } finally {
      K.quiet = was;
    }
    due.forEach((p) => { p.fur.swayed = p.fur.told + secs; });
  };
  K.furMark = () => coats.map((p) => p.fur.swayed ?? p.fur.told ?? "").join("");
  const season = K.season;
  K.season = () => {
    season();
    K.comb();
  };
  void [X, Y, Z];
})();

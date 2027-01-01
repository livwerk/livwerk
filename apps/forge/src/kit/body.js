"use strict";
(() => {
  const { Piece } = K;
  const FIELDS = ["mass", "density", "friction", "bounce"], USUAL = { friction: 0.6, bounce: 0 };
  const STOCK = { wood: 650, bark: 400, stone: 2600, rock: 2600, porous: 2300, cast: 2400, plaster: 1800, metal: 7850, fabric: 300, hide: 900, rind: 950, crumb: 250 };
  const num = (x) => typeof x === "number" && Number.isFinite(x);
  const checked = K.physicsSpec = (o, who) => {
    if (!o || !K.record(o)) throw new Error(who + " expects { density: 650, friction: 0.5, bounce: 0.1 } or { mass: 2.4 }");
    const odd = Object.keys(o).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: mass (kg), density (kg/m³), friction (0 ice … 1 rubber), bounce (0 … 1)");
    for (const k of ["mass", "density"]) if (o[k] !== undefined && !(num(o[k]) && o[k] > 0)) throw new Error(who + " " + k + " must be a positive number of " + (k === "mass" ? "kilograms" : "kilograms per cubic meter") + ", got " + o[k]);
    if (o.mass !== undefined && o.density !== undefined) throw new Error(who + " takes mass or density, not both. Density follows the size of the part, mass is the weight at its natural size");
    if (o.friction !== undefined && !(num(o.friction) && o.friction >= 0 && o.friction <= 4)) throw new Error(who + " friction must be 0 … 4, got " + o.friction);
    if (o.bounce !== undefined && !(num(o.bounce) && o.bounce >= 0 && o.bounce <= 1)) throw new Error(who + " bounce must be 0 … 1, got " + o.bounce);
    return Object.freeze({ ...o });
  };
  const near = (p, k) => { for (let q = p; q; q = q.parent) if (q.phys?.[k] !== undefined) return q; };
  const grown = (p) => K.glance(() => p.world().s);
  const guess = (p) => {
    const worn = K.wornBy(p), cut = K.stockOf(worn) ?? K.stockOf(p.stock), kind = cut?.stock?.kind, spec = worn ? K.specOf(worn.mat) : null;
    for (let q = p; q; q = q.parent) if (q.stock) return STOCK[(q.stock.stock ?? q.stock).kind] ?? 900;
    if (kind) return STOCK[kind] ?? 900;
    return spec?.metal > 0.6 ? 7850 : spec?.clear > 0.5 ? 2500 : 900;
  };
  const volume = (p) => {
    try { return Math.max(0, p.volume()); } catch {
      const { size } = p.bounds();
      return size[0] * size[1] * size[2] * 0.5;
    }
  };
  const leaves = (p) => (p.hidden ? [] : p.kind === "group" ? p.kids.flatMap(leaves) : [p]);
  const weigh = (p) => {
    if (p.phys?.mass !== undefined) return { mass: p.phys.mass * grown(p) ** 3, from: "mass" };
    if (p.kind === "group") {
      const all = p.kids.filter((k) => !k.hidden).map(weigh);
      return { mass: all.reduce((s, x) => s + x.mass, 0), from: all.every((x) => x.from === "material") ? "material" : all.some((x) => x.from === "material") ? "mixed" : all[0]?.from ?? "material" };
    }
    const own = near(p, "density"), host = near(p, "mass");
    if (host && !(own && K.within(own, host))) {
      const all = leaves(host), whole = all.reduce((s, q) => s + volume(q), 0);
      return { mass: whole ? weigh(host).mass * volume(p) / whole : 0, from: "mass" };
    }
    return { mass: (own ? own.phys.density : guess(p)) * volume(p), from: own ? "density" : "material" };
  };
  K.within = (p, top) => { for (let q = p; q; q = q.parent) if (q === top) return true; return false; };
  K.physicsOf = (p) => {
    const { mass, from } = weigh(p), size = leaves(p).reduce((s, q) => s + volume(q), 0);
    return { mass: +mass.toPrecision(6), density: size > 0 ? +(mass / size).toPrecision(6) : null, friction: near(p, "friction")?.phys.friction ?? USUAL.friction, bounce: near(p, "bounce")?.phys.bounce ?? USUAL.bounce, from };
  };
  K.physicsSet = (p) => {
    const out = {};
    for (const k of ["friction", "bounce"]) { const q = near(p, k); if (q) out[k] = q.phys[k]; }
    return Object.keys(out).length ? { ...USUAL, ...out } : undefined;
  };
  K.weightOf = (p) => {
    const rides = (q) => { for (let b = q.base; b; b = b.parent) if (b === p || rides(b)) return true; return false; };
    return +[p, ...(p.parent?.kids ?? []).filter((q) => q !== p && !q.hidden && rides(q))].reduce((s, q) => s + weigh(q).mass, 0).toPrecision(6);
  };
  K.weighed = (p) => !!(near(p, "mass") ?? near(p, "density")) || p.kind === "group" && !K.sealed(p) && p.kids.some(K.weighed);
  Piece.prototype.physics = function (o) {
    if (o === undefined) return K.physicsOf(this);
    this.phys = Object.freeze({ ...(o.mass !== undefined || o.density !== undefined ? { ...this.phys, mass: undefined, density: undefined } : this.phys), ...checked(o, K.say(this) + " physics") });
    return this;
  };
})();

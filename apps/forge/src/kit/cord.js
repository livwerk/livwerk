"use strict";
(() => {
  const { V } = K;
  const cords = K.cords = [];
  const round = (v) => v.map((x) => Math.round(x * 1e6) / 1e6);
  const BOTH = ["from", "to", "length", "slack", "stiff", "damp", "grip", "of", "mat", "cut", "tags", "key"];
  const ROPE = [...BOTH, "radius", "twist"], CHAIN = [...BOTH, "link", "wire"];
  const end = (x, who) => {
    if (x === undefined) return undefined;
    const s = K.spot(x, "mid0"), at = s.find(null).p;
    if (!at.every(Number.isFinite)) throw new Error(who + " could not find its end");
    return { at, piece: s.piece };
  };
  const snips = (cut, who) => [].concat(cut ?? []).map((c) => {
    const odd = Object.keys(c).find((k) => !["at", "where"].includes(k));
    if (odd || !(c.at >= 0) || c.where !== undefined && !(c.where > 0 && c.where < 1)) throw new Error(who + " cut must be { at: seconds, where: 0.5 } with where between 0 (from) and 1 (to)");
    return { at: c.at, where: c.where ?? 0.5 };
  });
  const make = (kind, known) => (name, o = {}) => {
    if (typeof name !== "string") return make(kind, known)(kind, name);
    const who = kind + " “" + name + "”", odd = Object.keys(o).find((k) => !known.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + known.join(", "));
    if (o.from === undefined) throw new Error(who + " needs from: a part location or a point, and to unless the other end hangs free: " + kind + "(\"" + name + "\", { from: branch.bottom, to: seat.left, length: 0.8 })");
    const from = end(o.from, who), to = end(o.to, who), gap = to ? V.len(V.sub(to.at, from.at)) : undefined;
    if (o.length !== undefined && o.slack !== undefined) throw new Error(who + " takes length in meters or slack as a factor of the distance, not both");
    const length = o.length ?? (to ? gap * (o.slack ?? 1) : undefined);
    if (!(length > 0)) throw new Error(who + " needs a length in meters when the end hangs free");
    if (to && length < gap * 0.999) throw new Error(who + " is " + length + " m long but its ends are " + gap.toFixed(3) + " m apart. Use length: " + (Math.ceil(gap * 1000) / 1000) + " or more");
    const link = kind === "chain" ? o.link ?? 0.03 : undefined, wire = kind === "chain" ? o.wire ?? link * 0.14 : undefined;
    if (link && !(wire > 0 && wire < link * 0.3)) throw new Error(who + " wire is the thickness radius of a link and must stay below " + (link * 0.3).toFixed(4));
    const m = o.of === undefined ? undefined : K.stuff(o.of, who);
    const spec = {
      from: { at: round(from.at) }, to: to && { at: round(to.at) }, length: to ? Math.max(length, gap) : length, radius: o.radius ?? 0.005, twist: o.twist === true ? 0.45 : o.twist || undefined,
      link, wire, stiff: o.stiff ?? (m && 1 - m.soft), damp: o.damp, grip: o.grip ?? m?.grip, cuts: snips(o.cut, who),
    };
    const { mat, tags, key } = o, p = K.make(name, "mesh", { id: K.fresh("_" + name) }, { mat: mat ?? m?.look() ?? (kind === "chain" ? API.mat.steel() : { color: "#b79a6b", rough: 0.9 }), ...(tags === undefined ? {} : { tags }), ...(key === undefined ? {} : { key }) });
    Object.assign(p, { own: true, redo: ["sim.rope", spec], asis: true, afloat: true, through: true });
    const sag = to ? Math.sqrt(Math.max(0, 3 * gap * (length - gap) / 8)) : 0;
    p.along = (t) => Object.assign(new K.Point(to ? V.add(V.add(V.mul(from.at, 1 - t), V.mul(to.at, t)), [0, -4 * sag * t * (1 - t), 0]) : V.add(from.at, [0, -length * t, 0])), { piece: p });
    cords.push({ p, spec, from, to });
    return p;
  };
  API.rope = make("rope", ROPE);
  API.chain = make("chain", CHAIN);
  const holder = (e) => (e.piece ? K.leavesOf(e.piece)[0]?.ids?.[0] : undefined);
  K.lines = () => cords.filter((c) => c.p.ids?.length).map(({ p, spec, from, to }) => ({ id: p.ids[0], ...spec, from: { ...spec.from, by: holder(from) }, to: to && { ...spec.to, by: holder(to) } }));
})();

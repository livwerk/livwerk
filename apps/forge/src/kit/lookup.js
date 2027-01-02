"use strict";
(() => {
  const { Piece } = K;
  const about = (who) => {
    let p;
    try {
      p = API.scene.get(who);
    } catch {
      return {};
    }
    const info = API.scene.describe(p, { source: true }), out = { site: K.siteOf(p), part: p.unit?.id, tags: p.tagged, key: p.key };
    if (info.relations) out.relations = info.relations;
    const reference = (_, x) => {
      if (x instanceof Piece) return K.label(x) ?? x.name;
      if (x instanceof K.Spot) return { part: x.piece && (K.label(x.piece) ?? x.piece.name), along: x.end, direction: x.d };
      return x;
    };
    if (p.kind !== "group") {
      const s = K.wornBy(p) == null ? null : K.specOf(K.wornBy(p).mat);
      out.mat = s ? s.name ?? s.color ?? "material" : K.matOf(p);
      const b = K.core(p).born;
      if (b) out.made = JSON.parse(JSON.stringify({ [b.title]: Object.fromEntries(Object.entries({ ...(K.first[b.title] ? { [K.first[b.title]]: b.args[0], ...b.args[1] } : b.args[0]) }).filter(([k, v]) => !["mat", "key", "tags"].includes(k) && typeof v !== "function").map(([k, v]) => [k, Array.isArray(v) && v.length > 6 ? v.length + " points" : v])) }, reference));
    }
    const owner = info.source?.owner?.path && API.scene.describe(API.scene.get(info.source.owner.path));
    if (owner?.params) out.editable = Object.fromEntries(Object.entries(owner.params).map(([k, { value, min, max }]) => [k, { value, min, max }]));
    return out;
  };
  K.lookUp = (rays, many) => {
    const hits = K.trial(() => K.tellOff("__space", { op: "cast", rays }));
    if (!many) return hits[0] && { ...hits[0], ...about(hits[0].who) };
    const by = new Map();
    for (const h of hits) if (h) by.set(h.who, (by.get(h.who) ?? 0) + 1);
    return [...by].sort((a, b) => b[1] - a[1]).slice(0, 40).map(([who, n]) => ({ who, share: +(n / rays.length).toFixed(3), site: about(who).site }));
  };
  K.framesOf = () => {
    const out = {};
    for (const p of K.all) if (p.ids?.length === 1 && !p.shared && p.kind !== "group" && K.label(p)) {
      const f = p.world();
      out[p.ids[0]] = { m: f.m, t: f.t, s: 1, flip: false };
    }
    return out;
  };
  Piece.prototype.frame = function ({ at = [0, 0, 0], up = [0, 1, 0], front = [0, 0, 1] } = {}) {
    const m = K.Fr.basis(K.vec(up, "frame up"), K.vec(front, "frame front")), t = K.vec(at, "frame at", "three numbers [x, y, z]");
    return this.place((me) => ({ m, t, s: me.size, flip: me.flip }), "reposition");
  };
})();

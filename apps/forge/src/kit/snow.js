"use strict";
(() => {
  const { Piece } = K;
  const OWN = ["depth", "cover", "patch", "melt", "press", "against", "bank", "lip", "lumps", "steep", "least", "cell", "seed", "mat", "name"];
  const WHITE = { name: "雪", color: "#eef4fb", rough: 0.8, sheen: 0.2, on: [{ noise: 46, bump: 2.2, mix: 0 }, { noise: 9, bump: 0.7, mix: 0 }] };
  const each = (x) => [].concat(x).flatMap((q) => (q && !(q instanceof Piece) && Array.isArray(q.ids) ? K.landed(q).map((id) => Object.assign(K.make(id, "mesh", { id }, {}), { hidden: true })) : K.flat(q)));
  const lot = (x, who) => each(x).map((p) => {
    if (!(p instanceof Piece)) throw new Error(who + " expects a part, multiple parts or a crowd");
    const { key, frame } = K.bodyOf(p);
    return { key, frame };
  });
  const GREEN = { name: "苔", color: "#4a5722", rough: 0.97, sheen: 0.12, on: [{ noise: 45, color: "#66602a", mix: 0.55 }, { noise: 5, bump: 2.6, mix: 0.45, color: "#262d10" }, { noise: 1.4, bump: 0.5, mix: 0 }] };
  const lay = (title, called, look, base, OWN) => (on, o = {}) => {
    const l = each(on), odd = Object.keys(o).find((k) => !OWN.includes(k));
    if (!l.length || l.some((p) => !(p instanceof Piece))) throw new Error(title + " expects " + title + "(part, { depth: " + (typeof base === "function" ? 0.01 : base) + " }) to cover exposed upward-facing surfaces");
    if (odd) throw new Error(title + " does not recognize " + odd + ". Options: " + OWN.join(", "));
    const { mat, name = called, press = [], against = [], ...want } = { depth: typeof base === "function" ? base(l) : base, ...o };
    const got = K.tellOff("__feel", { op: title, on: lot(l, title), press: lot(press, title + " press"), against: lot(against, title + " against"), ...want });
    if (!got) throw new Error(title + " cannot settle on " + l.map((p) => K.say(p)).join(", ") + ": no upward-facing surface is wide enough");
    const id = K.fresh("_snow"), how = { key: got.key };
    return Object.assign(new Piece(name, "mesh", { id, box: got.box }, { mat: mat ?? look, float: true, through: true }), { own: true, redo: ["mesh.kept", how], asis: true });
  };
  API.snow = lay("snow", "积雪", WHITE, 0.12, OWN);
  API.moss = lay("moss", "苔", GREEN, (l) => API.clamp(Math.max(...l.flatMap((p) => K.guessed(() => p.extent).map((x) => x * p.world().s))) * 0.06, 0.0015, 0.015), ["depth", "cover", "patch", "steep", "cell", "seed", "mat", "name"]);
})();

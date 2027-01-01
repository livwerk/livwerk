"use strict";
(() => {
  const { Piece } = K;
  const asked = [], KEYS = ["name", "tris", "size", "bake", "tol", "fill", "parts", "apart", "eye", "mid", "far", "textures", "format"];
  const made = (p) => (p.kind === "group" ? p.kids.flatMap(made) : [p]);
  const idsOf = (x) => [...new Set(K.flat([x]).flatMap((p) => {
    if (!(p instanceof Piece)) return [String(p)];
    if (p.ids) return p.ids;
    const chain = [];
    let q = p;
    for (; q && !q.ids; q = q.parent) chain.unshift(q.name);
    const all = q ? made(q) : [], mine = new Set(made(p)), path = "." + chain.join(".") + ".";
    const l = all.length === q?.ids.length ? q.ids.filter((_, i) => mine.has(all[i])) : (q?.ids ?? []).filter((id) => ("." + id + ".").includes(path));
    if (!l.length) throw new Error("lowpoly apart: " + K.say(p) + " is not in the low-poly selection. Add it to the first argument");
    return l;
  }))];
  API.lowpoly = (what, o = {}) => {
    const list = K.flat(typeof what === "string" ? API.solid(what) : what), odd = Object.keys(o).find((k) => !KEYS.includes(k));
    if (odd) throw new Error("Unknown lowpoly option " + odd + ". Options: " + KEYS.join(", "));
    if (!list.length) throw new Error("lowpoly expects a part or part name first");
    if (o.bake === false) K.live = true;
    else K.fine = 0.0005;
    asked.push([list, o]);
  };
  const film = K.film;
  K.film = () => {
    const todo = engine.call("__bare", null) ? [] : asked.splice(0).sort((a, b) => (a[1].bake === false ? 0 : 1) - (b[1].bake === false ? 0 : 1));
    for (const [list, o] of todo) {
      if (o.bake !== false && K.live) K.live = false, K.season();
      const ids = [...new Set(K.flat(list.map((p) => p.build())))];
      K.saw();
      const mm = (v) => (v === undefined ? undefined : v / 1000), name = o.name ?? list[0].name;
      const loose = (x) => !(x instanceof Piece) && typeof x === "object" && !Array.isArray(x) && x.of !== undefined;
      const apart = o.apart === undefined ? undefined : [].concat(o.apart).map((x) => (loose(x) ? { of: idsOf(x.of), name: x.name ?? K.flat([x.of])[0]?.name, at: x.at === undefined ? undefined : K.spot(x.at, "mid0").find(null).p } : { of: idsOf(x), name: K.flat([x])[0]?.name }));
      const eye = o.eye === undefined ? undefined : (typeof o.eye[0] === "number" ? [o.eye] : [].concat(o.eye)).map((e) => K.spot(e, "mid0").find(null).p);
      const parts = o.parts && Object.fromEntries(Object.entries(o.parts));
      const dir = (engine.call("__out", null) ?? ".").replace(/\\/g, "/") + "/low";
      const r = engine.call("clean.low", JSON.parse(JSON.stringify({ ids, name, tris: o.tris, size: o.bake === false ? 0 : o.size, tol: mm(o.tol), fill: mm(o.fill), parts, apart, eye, mid: o.mid, far: o.far, textures: o.textures, format: o.format, dir: engine.call("__draft", null) ? undefined : dir })));
      const countText = (n) => (n >= 1e4 ? +(n / 1e3).toFixed(1) + "K" : String(n)), l = r.levels;
      const say = [name + " low-poly: " + countText(r.was) + " → " + l.map((x) => ({ near: "near ", mid: "medium ", far: "far " })[x.level] + countText(x.tris) + " (silhouette deviation " + +x.outline_mm[1].toFixed(1) + " mm)").join(", ")];
      for (const p of r.parts) say.push("  " + p.name.split(".").pop() + ": " + p.how + ", " + countText(p.was) + " → " + countText(p.tris) + (p.note ? " (" + p.note + ")" : ""));
      if (r.gone.length) say.push("  removed (hidden from outside): " + r.gone.join(", "));
      engine.call("__echo", say.join("\n"));
      for (const id of [...r.mid, ...r.far]) engine.call("mesh.delete", { ids: id });
      (K.lows ??= []).push(r);
    }
    if (todo.length) K.live = false;
    film();
  };
})();

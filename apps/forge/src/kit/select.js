"use strict";
(() => {
  const { V, Piece } = K;
  const word = (x, who) => {
    if (typeof x !== "string" && typeof x !== "number" || !String(x).trim()) throw new Error(who + " requires a short word, got " + JSON.stringify(x));
    return String(x).trim().replace(/[.#|\s]+/g, "-");
  };
  K.identify = (p, { key, tags, ...rest }, back) => {
    if (key !== undefined) p.key = word(key, K.say(p) + " key");
    if (tags !== undefined) p.tagged = [...new Set([].concat(tags).map((t) => word(t, K.say(p) + " tags")))];
    return back ? p : rest;
  };
  const sizes = (i) => ({ configurable: true, get() { return K.glance(() => this.extent[i]) * this.size; } });
  Object.defineProperties(Piece.prototype, { width: sizes(0), height: sizes(1), depth: sizes(2) });
  Object.assign(Piece.prototype, {
    tag(...l) {
      K.touch(this.parent);
      this.tagged = [...new Set([...(this.tagged ?? []), ...l.flat().map((t) => word(t, K.say(this) + " tag"))])];
      return this;
    },
    instance(name, o) {
      this.twin ??= this;
      return Object.assign(this.clone(name, o), { twin: this.twin });
    },
    adjust(patch) {
      if (!K.isPlain(patch)) throw new Error(K.say(this) + " adjust expects only the fields to change: .adjust({ rough: 0.6 }). Use .look for full replacement");
      const leaves = this.kind === "group" ? K.leavesOf(this).filter((p) => !p.hidden) : [this];
      for (const p of leaves) {
        const worn = K.wornBy(p), spec = worn == null ? {} : K.specOf(worn.mat);
        if (!spec) throw new Error(K.say(p) + " uses stock or photographic material. Instead of partial edits use .material = stock.with({ … }).cut() or replace it with .look");
        const { name, ...rest } = spec;
        p.look({ ...rest, ...patch });
      }
      return this;
    },
  });

  const every = (list, path, out, deep = true) => {
    for (const [p, n] of K.named(list)) {
      const at = [...path, n];
      out.push([p, at]);
      if (deep && (p.kind === "group" || p.kind === "csg")) every(p.kids, at, out);
    }
    return out;
  };
  const glob = (w) => new RegExp("^" + w.split("*").map((x) => x.replace(/[$()+.?[\\\]^{|}]/g, "\\$&")).join(".*") + "$");
  const seg = (w) => {
    const [name, id] = w.split("#"), re = glob(name), mark = id === undefined ? null : glob(id);
    return (n) => { const [a, b = ""] = n.split("#"); return re.test(a) && (!mark || mark.test(b)); };
  };
  const byPath = (text) => {
    const l = text.split(",").map((t) => t.trim()).filter(Boolean);
    if (!l.length) throw new Error("Specify a name: select(\"Tree.Bauble\"), select(\"Gift.*\") or select({ tag: \"light\" })");
    const rules = l.map((t) => t.split(".").map((w) => (w === "**" ? null : seg(w))));
    const fits = (rule, path) => {
      if (!rule.length) return !path.length;
      const last = rule.at(-1);
      if (last === null) return path.some((_, i) => i > 0 && ends(rule.slice(0, -1), path.slice(0, i)));
      return path.length > 0 && last(path.at(-1)) && (rule.length === 1 || fits(rule.slice(0, -1), path.slice(0, -1)));
    };
    const ends = (rule, path) => (rule.length ? fits(rule, path) : true);
    return (_, path) => rules.some((r) => ends(r, path));
  };
  const FIELDS = ["name", "kind", "part", "provide", "tag", "key", "material", "deep"];
  const worn = (p, m) => {
    if (p.kind === "group") return false;
    const own = K.wornBy(p);
    if (own == null) return false;
    if (typeof m !== "string") return K.paint(m) === K.paint(own);
    const spec = K.specOf(own.mat);
    return own.mat === m || spec?.name === m || typeof spec?.color === "string" && spec.color.toLowerCase() === m.toLowerCase();
  };
  const byField = (q) => {
    const odd = Object.keys(q).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error("Unknown select option " + odd + ". Options: " + FIELDS.join(", "));
    if (q.deep !== undefined && typeof q.deep !== "boolean") throw new Error("select deep must be true or false");
    for (const k of ["name", "kind", "part", "provide", "tag", "key"]) if (q[k] !== undefined && typeof q[k] !== "string") throw new Error("select " + k + " requires a word");
    const name = q.name === undefined ? null : glob(q.name), key = q.key === undefined ? null : glob(q.key);
    return (p) => (!name || name.test(p.name)) && (q.kind === undefined || p.kind === q.kind) && (q.part === undefined || p.unit?.id === q.part) && (q.provide === undefined || K.modelOf(p.unit)?.provide === q.provide) &&
      (q.tag === undefined || !!p.tagged?.includes(q.tag)) && (!key || p.key !== undefined && key.test(p.key)) && (q.material === undefined || worn(p, q.material));
  };

  class Selection extends Array {
    static get [Symbol.species]() {
      return Array;
    }
    each(fn) {
      this.forEach(fn);
      return this;
    }
    select(q) {
      return pack(this.flatMap((p) => [...K.selectIn(p, q)]));
    }
    get names() {
      return this.map((p) => p.name);
    }
    get bounds() {
      const l = this.map((p) => p.bounds());
      if (!l.length) return null;
      const min = [0, 1, 2].map((i) => Math.min(...l.map((b) => b.min[i]))), max = [0, 1, 2].map((i) => Math.max(...l.map((b) => b.max[i])));
      return { min, max, size: V.sub(max, min), center: V.mul(V.add(min, max), 0.5) };
    }
  }
  const pack = (l) => {
    const out = new Selection();
    for (const p of new Set(l)) out.push(p);
    return out;
  };
  for (const k of ["look", "adjust", "grow", "shift", "noise", "round", "set", "guide", "tag", "bend", "twist", "taper", "collide", "lock", "wear", "dust", "fade"]) {
    Selection.prototype[k] = function (...a) {
      if (!this.length) throw new Error("No matches for select. ." + k + " has nothing to modify: select sees only parts already created before it");
      this.forEach((p) => p[k](...a));
      return this;
    };
  }
  const pickFrom = (list, q, deep) => {
    if (typeof q === "string") {
      const test = byPath(q);
      return pack(every(list, [], []).filter(([p, at]) => test(p, at)).map(([p]) => p));
    }
    if (!K.isPlain(q)) throw new Error("Use select with \"Tree.Bauble\" or { tag: \"light\" }");
    const test = byField(q), all = q.deep ?? (deep || ["tag", "key", "material"].some((k) => q[k] !== undefined));
    return pack(every(list, [], [], all).filter(([p]) => test(p)).map(([p]) => p));
  };
  K.selectIn = (p, q) => (p.kind === "group" || p.kind === "csg" ? K.glance(() => pickFrom(p.kids, q, false)) : pack([]));
  K.select = (q) => K.glance(() => pickFrom(K.roots(), q, true));
  K.Selection = Selection;
  K.pack = pack;
  K.everyPiece = (list) => every(list, [], []);
})();

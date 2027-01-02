"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS } = K;
  const neg = (v) => V.mul(v, -1);
  const initialValue = (p) => p.game?.hinge?.value ?? p.game?.rail?.value;
  const all = [];
  const links = [];
  let used = new Map();
  const say = (p) => "“" + p.name + "”";
  K.sited = (e, { site }) => (e.sited ? e : Object.assign(e, { sited: true, stack: e + site.stack.slice(site.stack.indexOf("\n")) }));

  class Piece {
    constructor(name, kind, spec, opts = {}) {
      this.name = String(name);
      this.kind = kind;
      this.spec = spec;
      if (opts.key !== undefined || opts.tags !== undefined) opts = K.identify(this, opts);
      if (opts.of !== undefined) opts = K.madeOf(this, opts);
      this.opts = opts.mat != null ? { ...opts, mat: K.worned(this, opts.mat) } : opts;
      this.stretch = [1, 1, 1];
      this.size = 1;
      this.flip = false;
      this.parent = null;
      this.kids = [];
      this.how = null;
      this.nudges = [];
      this.fixed = null;
      this.ids = null;
      this.hidden = false;
      this.meant(opts);
      this.site = new Error();
      all.push(this);
    }
    open(what) {
      if (this.ids) throw new Error(say(this) + " is already built; cannot " + what + ". Move this step before build() or rendering");
      if (this.fixed) throw new Error(say(this) + " already anchors another part; cannot " + what + ". Position it before attaching other parts");
    }
    meant(o) {
      if (o.float) this.afloat = true;
      if (o.through) this.through = true;
    }
    place(how, what) {
      this.open(what);
      if (this.held) throw new Error(say(this) + " was positioned by " + say(this.held) + " via assemble. Change the assembly rules or use .pose or .drag instead of placing it separately");
      K.touch(this.parent);
      this.site = new Error();
      this.how = how;
      return this;
    }
    local() {
      if (this.due) K.settle(this);
      if (this.fixed) return this.fixed;
      if (this.busy) throw new Error(say(this) + " has a circular placement dependency");
      this.busy = true;
      const host = this.guest && this.parent, was = host && host.fixed;
      try {
        const rough = { ...Fr.ID, s: this.size, flip: this.flip };
        if (host) [host.fixed, this.parent] = [this.guest.local(), host.parent];
        let f = this.how ? this.how(this, rough) : K.origin.rest(this, rough);
        for (const n of this.nudges) f = n(f);
        const value = initialValue(this);
        if (value !== undefined) f = K.jointFrame(this, f, value);
        this.fixed = f = host ? Fr.then(Fr.inv(host.fixed), f) : f;
        K.fixing?.push(this);
        if (!K.sealed(this) && this.opts.over) K.drape(this, f);
        return f;
      } catch (e) {
        throw K.sited(e, this);
      } finally {
        this.busy = false;
        if (host) [host.fixed, this.parent] = [was, host];
      }
    }
    world() {
      const f = this.local();
      return this.parent ? Fr.then(this.parent.world(), f) : f;
    }
    seen(space = null) {
      const over = new Set();
      for (let q = space; q; q = q.parent) over.add(q);
      const up = (q, stop) => {
        let f = Fr.ID;
        for (; q && !stop(q); q = q.parent) f = Fr.then(q.local(), f);
        return [f, q];
      };
      const [f, top] = up(this, (q) => over.has(q));
      if (top === space) return f;
      return Fr.then(Fr.inv(up(space, (q) => q === top)[0]), f);
    }
    sup(d) {
      if (this.due) K.settle(this);
      return K.tab(this, K.guess ? "g" : "s", d, (p) => p.wide(d));
    }
    wide(d) {
      if (this.kids.length) {
        const now = K.now(this);
        if (now !== this) return now.wide(d);
        if (K.warped(this) && !K.guess) return K.boxed(this, d);
        let best = -Infinity;
        for (const k of K.grown(this)) {
          const f = k.local();
          best = Math.max(best, V.dot(f.t, d) + f.s * k.sup(Fr.dirBack(f, d)));
        }
        return K.guess || !K.crisp(this) ? best : Math.min(best, K.boxed(this, d));
      }
      return K.reach(this, V.had(d, this.stretch));
    }
    get mid() {
      return [X, Y, Z].map((d) => (this.sup(d) - this.sup(neg(d))) / 2);
    }
    get extent() {
      return [X, Y, Z].map((d) => this.sup(d) + this.sup(neg(d)));
    }
    foot(d) {
      return K.origin.foot(this, d);
    }
    adopt(list, who) {
      for (const k of K.flat(list)) {
        if (!(k instanceof Piece)) throw new Error(who + " accepts only parts" + (K.recipeOf(k) ? ", but this is a " + K.recipeOf(k).title + " recipe. Place it first: recipe.between(a, b), recipe.support(at), or region.fit(recipe)" : ""));
        if (k.parent) throw new Error(say(k) + " already belongs to " + say(k.parent) + ". A part can belong to only one group");
        if (k.fixed && !k.parent) k.fixed = null;
        k.parent = this;
        this.kids.push(k);
      }
      return this;
    }
    named(name) {
      K.touch(this.parent);
      this.name = String(name);
      return this;
    }
    guide() {
      K.touch(this.parent);
      this.hidden = true;
      return this;
    }
    look(mat) {
      if (this.ids) throw new Error(say(this) + " is already built. Set the material before building");
      K.touch(this);
      K.wear(this, mat);
      if (this.husk || this.spec.chain) this.kids[0].look(K.stockOf(mat) ? this.opts.mat : mat);
      return this;
    }
    noise(o) {
      K.touch(this);
      this.opts.noise = typeof o === "number" ? { amount: o } : o;
      return this;
    }
    round(r, where) {
      K.touch(this);
      if (this.kind === "csg") return K.rimmed(this, r, where);
      if (where === undefined) {
        this.opts.round = r;
        return this;
      }
      const core = this.husk ? this.kids[0] : this, back = (d) => (this.husk ? Fr.dirBack(core.local(), d) : d);
      if (!["box", "extrude", "cylinder"].includes(core.kind)) throw new Error(say(this) + " cannot select edges: only box, cyl, cone, plate and slab accept a second round argument");
      const all = [].concat(where), odd = all.find((w) => w !== "upright" && !WORDS[w]);
      if (odd) throw new Error(say(this) + " round does not recognize " + odd + ". Use \"top\", \"bottom\", \"front\", \"back\", \"left\" or \"right\" for edges around a face, \"upright\" for vertical edges, or a list like [\"top\", \"upright\"]");
      core.opts.round = r;
      core.opts.edge = { face: all.filter((w) => w !== "upright").map((w) => back(WORDS[w])), along: all.includes("upright") ? [back(Y)] : [] };
      return this;
    }
    swing(what, side, range, sides, how, opts) {
      if (!sides.includes(side) || !Array.isArray(range) || range.length !== 2 || !range.every(Number.isFinite)) throw new Error(say(this) + " " + what + " expects " + how);
      const joint = { side, range };
      if (opts !== undefined || initialValue(this) !== undefined) {
        this.open("change the initial joint position");
        if (this.game?.[what === "rail" ? "hinge" : "rail"]) throw new Error(say(this) + " cannot combine hinge and rail when setting an initial position");
        if (opts !== undefined) {
          const value = opts?.value, unit = what === "rail" ? " m" : " degrees";
          if (!opts || typeof opts !== "object" || Array.isArray(opts) || !Number.isFinite(value) || !(range[0] <= value && value <= range[1])) throw new Error(say(this) + " " + what + " expects {value: initialValue} as the third argument, in the range " + range.join(" … ") + unit);
          if (this.held || this.mated || this.guest) throw new Error(say(this) + " " + what + ": initial position requires a part outside assemble");
          joint.value = value;
          if (value !== API.clamp(0, ...range)) this.afloat = true;
          joint.range = [range[0], range[1]];
        }
      }
      K.touch(this);
      this.game = { ...this.game, [what]: joint };
      return this;
    }
    hinge(side, range = [0, 90], opts) {
      return this.swing("hinge", side, range, ["left", "right", "top", "bottom"], ".hinge(\"left\", [0, 95]): axis side and rotation range in degrees (positive opens forward)", opts);
    }
    rail(side, range = [0, 0.3], opts) {
      return this.swing("rail", side, range, ["left", "right", "up", "down", "front", "back"], ".rail(\"front\", [0, 0.35]): slide direction and range in meters", opts);
    }
    spot(name) {
      const s = this.spots?.[name];
      if (s) s.tag ??= name;
      if (!s) throw new Error(say(this) + " has no anchor named " + name + (this.spots ? ". Available: " + Object.keys(this.spots).join(", ") : ". Define it with group(name, […], { spots: { " + name + ": hook.bottom } })"));
      return s;
    }
    collide(what = true) {
      if (![true, false, "box", "sphere", "cylinder", "hull", "mesh"].includes(what)) throw new Error(say(this) + " collide accepts false (disabled), true (original shape), \"box\", \"sphere\", \"cylinder\", \"hull\" or \"mesh\"");
      K.touch(this);
      this.game = { ...this.game, collide: what };
      return this;
    }
    grow(k) {
      this.open("scale");
      K.touch(typeof k === "number" ? this.parent : this);
      const v = typeof k === "number" ? [k, k, k] : k;
      if (typeof k === "number") this.size *= k;
      else if (this.kids.length) throw new Error(say(this) + " is a group. Use one number for uniform scaling");
      else this.stretch = V.had(this.stretch, v);
      return this;
    }
    mirror() {
      this.open("mirror left to right");
      K.touch(this.parent);
      this.flip = !this.flip;
      return this;
    }
    copy() {
      throw new Error("copy was renamed. Use .clone(" + (arguments[0] ? JSON.stringify(arguments[0]) : "") + ")");
    }
    clone(name, o) {
      if (o) return K.identify(this.clone(name), o, true);
      if (K.sealed(this)) return Object.assign(K.again(this), { name: name ?? this.name, key: undefined, frozen: this.frozen, tagged: this.tagged, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], afloat: this.afloat, through: this.through });
      const c = new Piece(name ?? this.name, this.kind, this.spec, { ...this.opts });
      Object.assign(c, { frozen: this.frozen, stretch: this.stretch, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], path: this.path, soft: this.soft, game: this.game, unit: this.unit, own: this.own, redo: this.redo, asis: this.asis, scan: this.scan, taken: this.taken, stood: this.stood, raw: this.raw, born: this.born, afloat: this.afloat, through: this.through, crew: this.crew, zones: this.zones, laid: this.laid, tagged: this.tagged, wiring: this.wiring, born: this.born, ...(this.of && { of: this.of, phys: this.phys, woven: this.woven }) });
      if (this.kids.length) {
        const map = new Map();
        for (const k of this.kids) {
          const placed = k.local(), value = initialValue(k);
          const f = value ? K.jointFrame(k, placed, -value) : placed;
          const d = k.clone();
          d.key = k.key;
          d.how = () => f;
          d.nudges = [];
          d.size = 1;
          d.rest = f.s;
          d.flip = false;
          map.set(k, d);
          d.parent = c;
          c.kids.push(d);
        }
      }
      if (c.kind === "mesh" && !c.own) K.seize(c, true);
      return c;
    }
    toString() {
      return this.name;
    }
    toJSON() {
      return this.name;
    }
  }

  class Spot {
    constructor(piece, d, o = {}) {
      Object.assign(this, { piece, d, off: {}, turns: [], ...o });
    }
    slide(o) {
      return new Spot(this.piece, this.d, { ...this, off: { ...this.off, ...o } });
    }
    turn(o) {
      return new Spot(this.piece, this.d, { ...this, turns: [...this.turns, ...K.wordsOf(o, say(this.piece) + " turn").map(([, d, v]) => [d, Number(v)])] });
    }
    find(space) {
      const p = this.piece;
      if (this.end !== undefined) return this.onPath(space);
      if (!this.sky && !this.turns.length && !Object.keys(this.off).length && K.featured(p)) return K.onPlane(this, space);
      const f = p.seen(space);
      let d = this.sky ? Fr.dirBack(f, Y) : this.d;
      for (const [a, deg] of this.turns) {
        const side = V.flat(a, d);
        if (V.len(side) < 1e-6) throw new Error(say(p) + " cannot turn: direction is parallel to the ray");
        d = V.norm(V.add(V.mul(d, API.cosd(deg)), V.mul(V.norm(side), API.sind(deg))));
      }
      const plain = !Object.keys(this.off).length;
      const off = plain && !this.turns.length && (p.kind === "group" || p.kids.length && !K.crisp(p)) ? V.flat(V.sub(p.foot(neg(d)), p.mid), d) : V.flat(K.offset(this.off, (a) => p.sup(a), say(p), d), d);
      const hit = K.probe(p, d, off, !plain);
      return { p: Fr.point(f, hit.p), n: V.norm(Fr.dir(f, hit.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], t: K.tangent(hit.n).map((x) => V.norm(Fr.dir(f, x))), who: p, d: Fr.dir(f, d) };
    }
    onPath(space) {
      let p = this.piece;
      while (p.husk) p = p.kids[0];
      p = K.core(p);
      if (K.bent(this.piece)) throw new Error(say(this.piece) + ": tip, root and along are unreliable after bending or wrapping. Use surface or closestPoint");
      const f = p.seen(space), { at, along, r } = K.walk(p, this.end);
      const dir = V.norm(Fr.dir(f, along));
      return { p: Fr.point(f, at), n: this.end >= 1 ? dir : this.end <= 0 ? neg(dir) : Y, m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: p, r: r * f.s, line: true };
    }
  }

  class Point {
    constructor(p, n = Y) {
      Object.assign(this, { p, n });
    }
    slide(o) {
      return new Point(V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      const f = space ? Fr.inv(space.world()) : Fr.ID;
      return { p: Fr.point(f, this.p), n: V.norm(Fr.dir(f, this.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }

  class Local extends Point {
    slide(o) {
      return new Local(V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      return space ? { p: this.p, n: this.n, m: [X, Y, Z], who: null } : super.find(space);
    }
  }

  class Stuck extends Point {
    constructor(piece, p, n) {
      super(p, n);
      this.piece = piece;
    }
    slide(o) {
      return new Stuck(this.piece, V.add(this.p, K.offset(o, () => 0, "this point", this.n)), this.n);
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, this.p), n: V.norm(Fr.dir(f, this.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }

  for (const k of ["top", "bottom", "left", "right", "front", "back"]) {
    Object.defineProperty(Piece.prototype, k, { get() { return new Spot(this, WORDS[k]); } });
  }
  Object.defineProperty(Piece.prototype, "above", { get() { return new Spot(this, Y, { sky: true }); } });
  Object.defineProperty(Piece.prototype, "tip", { get() { return new Spot(this, Y, { end: 1 }); } });
  Object.defineProperty(Piece.prototype, "root", { get() { return new Spot(this, Y, { end: 0 }); } });
  Piece.prototype.along = function (t) {
    return new Spot(this, Y, { end: API.clamp(t, 0, 1) });
  };
  Piece.prototype.side = function (o) {
    return new Spot(this, Z).turn(o);
  };

  K.flat = (l) => (l?.none ? lost(l.none) : Array.isArray(l) ? l.flatMap(K.flat) : l && l.each && l.left ? [l.left, l.right].flatMap(K.flat) : l ? [l] : []);
  const lost = (who) => {
    throw new Error(who + " function did not return a part. With braces use an explicit return: (c) => { …; return leg }");
  };
  K.made = (who, l) => {
    const all = Array.isArray(l) ? l : [l.left, l.right];
    if (all.length && all.every((x) => x === undefined)) Object.defineProperty(l, "none", { value: who });
    return l;
  };
  K.spot = (x, dflt) => {
    if (x instanceof Spot || x instanceof Point) return x;
    if (x instanceof Piece) return x[dflt];
    if (Array.isArray(x) && x.length === 3 && x.every((v) => typeof v === "number")) return new Local(x);
    if (Array.isArray(x?.point)) return x.of ? new Stuck(x.of.piece, x.of.p, x.of.n) : new Point(x.point, x.normal);
    if (x === null) throw new Error("Expected a position, got null: " + (K.missed?.() ?? "surface and raycast return null on a miss. Check before use"));
    if (x === API.ground || x === undefined) return new Point([0, 0, 0]);
    if (x && x.left instanceof Piece) throw new Error("This is a mirrored pair. Specify .left or .right");
    throw new Error("Expected a part (body), a location (body.top or head.front.turn({left: 20})) or a point [x, y, z], got " + String(x));
  };
  K.unique = (name) => {
    const n = used.get(name) ?? 0;
    used.set(name, n + 1);
    return n ? K.unique(name + (n + 1)) : name;
  };
  let turn = 0;
  const spare = new Set();
  const there = (l) => engine.call("__marks", l);
  K.fresh = (name) => name + "~" + ++turn;
  K.source = (p) => {
    const { id } = p.spec;
    if (p.own && p.redo && !there([id])[0]) {
      engine.call(p.redo[0], { id, ...p.redo[1] });
      spare.add(id);
    }
    return id;
  };
  K.spares = (l) => {
    const was = [...spare];
    if (l) {
      spare.clear();
      l.forEach((id) => spare.add(id));
    }
    return was;
  };
  K.sweepUp = () => {
    const l = [...spare], marks = l.length ? there(l) : [], left = l.filter((_, i) => marks[i]);
    spare.clear();
    if (left.length) engine.call("mesh.delete", { ids: left });
  };
  K.used = () => {
    const was = new Map(used);
    return () => { used = was; };
  };
  K.scope = (fn) => {
    const was = used;
    used = new Map();
    try {
      return fn();
    } finally {
      used = was;
    }
  };
  K.roots = () => all.filter((p) => !p.parent && !p.hidden && (!K.manual || p.added));
  Object.assign(K, { Piece, Spot, Point, all, links, say });
})();

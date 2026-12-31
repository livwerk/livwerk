"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS } = K;
  const neg = (v) => V.mul(v, -1);
  const initialValue = (p) => p.game?.hinge?.value ?? p.game?.rail?.value;
  const all = [];
  const links = [];
  let used = new Map();
  const say = (p) => "“" + p.name + "”";

  class Piece {
    constructor(name, kind, spec, opts = {}) {
      this.name = String(name);
      this.kind = kind;
      this.spec = spec;
      if (opts.key !== undefined || opts.tags !== undefined) opts = K.identify(this, opts);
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
      if (this.ids) throw new Error(say(this) + " 已经造出来了,不能再" + what + ":把这一步挪到 build() 或出图之前");
      if (this.fixed) throw new Error(say(this) + " 的位置已经被别的零件用上了,不能再" + what + ":先把它自己摆好,再让别的零件靠着它");
    }
    meant(o) {
      if (o.float) this.afloat = true;
      if (o.through) this.through = true;
    }
    place(how, what) {
      this.open(what);
      if (this.held) throw new Error(say(this) + " 已经由 " + say(this.held) + " 的 assemble 摆了,不能再单独摆:改那里的规则,或者 .pose、.drag");
      K.touch(this.parent);
      this.site = new Error();
      this.how = how;
      return this;
    }
    local() {
      if (this.fixed) return this.fixed;
      if (this.busy) throw new Error(say(this) + " 的位置绕了一圈又靠到自己身上");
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
        if (!e.sited) Object.assign(e, { sited: true, stack: e + this.site.stack.slice(this.site.stack.indexOf("\n")) });
        throw e;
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
      return Fr.then(Fr.inv(top ? up(space, (q) => q === top)[0] : space.world()), f);
    }
    sup(d) {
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
        if (!(k instanceof Piece)) throw new Error(who + " 里只能放零件");
        if (k.parent) throw new Error(say(k) + " 已经在 " + say(k.parent) + " 里了,一个零件只能归一处");
        if (k.fixed && !k.parent) k.fixed = null;
        k.parent = this;
        this.kids.push(k);
      }
      return this;
    }
    named(name) {
      this.name = String(name);
      return this;
    }
    guide() {
      K.touch(this.parent);
      this.hidden = true;
      return this;
    }
    look(mat) {
      if (this.ids) throw new Error(say(this) + " 已经造出来了,材质要在这之前定");
      K.touch(this);
      K.wear(this, mat);
      if (this.shell || this.spec.chain) this.kids[0].look(K.stockOf(mat) ? this.opts.mat : mat);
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
      const core = this.shell ? this.kids[0] : this, back = (d) => (this.shell ? Fr.dirBack(core.local(), d) : d);
      if (!["box", "extrude", "cylinder"].includes(core.kind)) throw new Error(say(this) + " 不能选棱:round 的第二个参数只有 box、cyl、cone、plate、slab 能用");
      const all = [].concat(where), odd = all.find((w) => w !== "upright" && !WORDS[w]);
      if (odd) throw new Error(say(this) + " 的 round 不认识 " + odd + ":写 \"top\"、\"bottom\"、\"front\"、\"back\"、\"left\"、\"right\"(这一面四周的棱)或 \"upright\"(竖着的棱),几处就写 [\"top\", \"upright\"]");
      core.opts.round = r;
      core.opts.edge = { face: all.filter((w) => w !== "upright").map((w) => back(WORDS[w])), along: all.includes("upright") ? [back(Y)] : [] };
      return this;
    }
    swing(what, side, range, sides, how, opts) {
      if (!sides.includes(side) || !Array.isArray(range) || range.length !== 2 || !range.every(Number.isFinite)) throw new Error(say(this) + " 的 " + what + " 写成 " + how);
      const joint = { side, range };
      if (opts !== undefined || initialValue(this) !== undefined) {
        this.open("改关节初始位置");
        if (this.game?.[what === "rail" ? "hinge" : "rail"]) throw new Error(say(this) + " 设置初始位置时不能混用 hinge 和 rail");
        if (opts !== undefined) {
          const value = opts?.value, unit = what === "rail" ? "米" : "度";
          if (!opts || typeof opts !== "object" || Array.isArray(opts) || !Number.isFinite(value) || !(range[0] <= value && value <= range[1])) throw new Error(say(this) + " 的 " + what + " 第三个参数写 {value: 初始值},只能 " + range.join(" … ") + unit);
          if (this.seal || K.under(this) || this.held || this.mated || this.guest || this.flip) throw new Error(say(this) + " 的 " + what + " 初始位置只支持未封存、未装配、未镜像的独立零件");
          joint.value = value;
          joint.range = [range[0], range[1]];
        }
      }
      K.touch(this);
      this.game = { ...this.game, [what]: joint };
      return this;
    }
    hinge(side, range = [0, 90], opts) {
      return this.swing("hinge", side, range, ["left", "right", "top", "bottom"], ".hinge(\"left\", [0, 95]):轴在哪一边、能转几度到几度(正数往前开)", opts);
    }
    rail(side, range = [0, 0.3], opts) {
      return this.swing("rail", side, range, ["left", "right", "up", "down", "front", "back"], ".rail(\"front\", [0, 0.35]):往哪边拉、能走几米到几米", opts);
    }
    spot(name) {
      const s = this.spots?.[name];
      if (s) s.tag ??= name;
      if (!s) throw new Error(say(this) + " 没有叫 " + name + " 的挂点" + (this.spots ? ":有 " + Object.keys(this.spots).join("、") : ":零件里用 group(名字, […], { spots: { " + name + ": hook.bottom } }) 留出来"));
      return s;
    }
    collide(what = true) {
      if (![true, false, "box", "sphere", "cylinder", "hull", "mesh"].includes(what)) throw new Error(say(this) + " 的 collide 写 false(不参与碰撞)、true(按它本来的形状)、\"box\"、\"sphere\"、\"cylinder\"、\"hull\"、\"mesh\"");
      K.touch(this);
      this.game = { ...this.game, collide: what };
      return this;
    }
    grow(k) {
      this.open("放大");
      K.touch(typeof k === "number" ? this.parent : this);
      const v = typeof k === "number" ? [k, k, k] : k;
      if (typeof k === "number") this.size *= k;
      else if (this.kids.length) throw new Error(say(this) + " 是几个零件拼的,只能整体放大(给一个数)");
      else this.stretch = V.had(this.stretch, v);
      return this;
    }
    mirror() {
      this.open("左右翻转");
      K.touch(this.parent);
      this.flip = !this.flip;
      return this;
    }
    copy() {
      throw new Error("copy 改名了,写 .clone(" + (arguments[0] ? JSON.stringify(arguments[0]) : "") + ")");
    }
    clone(name, o) {
      if (o) return K.identify(this.clone(name), o, true);
      if (K.sealed(this)) return Object.assign(K.again(this), { name: name ?? this.name, tagged: this.tagged, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], afloat: this.afloat, through: this.through });
      const c = new Piece(name ?? this.name, this.kind, this.spec, { ...this.opts });
      Object.assign(c, { stretch: this.stretch, size: this.size, flip: this.flip, how: this.how, nudges: [...this.nudges], path: this.path, soft: this.soft, game: this.game, unit: this.unit, own: this.own, redo: this.redo, asis: this.asis, scan: this.scan, taken: this.taken, stood: this.stood, raw: this.raw, born: this.born, afloat: this.afloat, through: this.through, crew: this.crew, zones: this.zones, laid: this.laid, tagged: this.tagged, wiring: this.wiring, born: this.born });
      if (this.kids.length) {
        const map = new Map();
        for (const k of this.kids) {
          const placed = k.local(), value = initialValue(k);
          const f = value ? K.jointFrame(k, placed, -value) : placed;
          const d = k.clone();
          d.how = () => f;
          d.nudges = [];
          d.size = 1;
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
      return new Spot(this.piece, this.d, { ...this, turns: [...this.turns, ...K.wordsOf(o, say(this.piece) + " 的 turn").map(([, d, v]) => [d, Number(v)])] });
    }
    find(space) {
      const p = this.piece;
      if (this.end !== undefined) return this.onPath(space);
      const f = p.seen(space);
      let d = this.sky ? Fr.dirBack(f, Y) : this.d;
      for (const [a, deg] of this.turns) {
        const side = V.flat(a, d);
        if (V.len(side) < 1e-6) throw new Error(say(p) + " 的 turn:这个方向和射线平行,转不动");
        d = V.norm(V.add(V.mul(d, API.cosd(deg)), V.mul(V.norm(side), API.sind(deg))));
      }
      const plain = !Object.keys(this.off).length;
      const off = plain && !this.turns.length && (p.kind === "group" || p.kids.length && !K.crisp(p)) ? V.flat(V.sub(p.foot(neg(d)), p.mid), d) : V.flat(K.offset(this.off, (a) => p.sup(a), say(p), d), d);
      const hit = K.probe(p, d, off, !plain);
      return { p: Fr.point(f, hit.p), n: V.norm(Fr.dir(f, hit.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], t: K.tangent(hit.n).map((x) => V.norm(Fr.dir(f, x))), who: p, d: Fr.dir(f, d) };
    }
    onPath(space) {
      let p = this.piece;
      while (p.shell) p = p.kids[0];
      p = K.core(p);
      if (K.warped(this.piece)) throw new Error(say(this.piece) + " 弯过、贴过以后 tip、root、along 就不准了:改用 surface、closestPoint 查");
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
      return new Point(V.add(this.p, K.offset(o, () => 0, "这个点", this.n)), this.n);
    }
    find(space) {
      const f = space ? Fr.inv(space.world()) : Fr.ID;
      return { p: Fr.point(f, this.p), n: V.norm(Fr.dir(f, this.n)), m: [Fr.dir(f, X), Fr.dir(f, Y), Fr.dir(f, Z)], who: null };
    }
  }

  class Local extends Point {
    slide(o) {
      return new Local(V.add(this.p, K.offset(o, () => 0, "这个点", this.n)), this.n);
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
      return new Stuck(this.piece, V.add(this.p, K.offset(o, () => 0, "这个点", this.n)), this.n);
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
    throw new Error(who + " 的函数没有把零件交回来:用了花括号就要写 return,(c) => { …; return leg }");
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
    if (x === null) throw new Error("这里要一个位置,给的是 null:" + (K.missed?.() ?? "surface、raycast 没查到表面就回 null,先判断再用"));
    if (x === API.ground || x === undefined) return new Point([0, 0, 0]);
    if (x && x.left instanceof Piece) throw new Error("这是左右一对:要写 .left 或 .right");
    throw new Error("要靠着一个零件(body)、它的一处(body.top、head.front.turn({left: 20}))或者一个点 [x, y, z],不是 " + String(x));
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

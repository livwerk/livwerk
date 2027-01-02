"use strict";
(() => {
  const { Piece, Spot, Point } = K;
  const laws = new Map(), cells = new WeakMap(), outs = new WeakMap(), riders = new WeakMap(), rules = new WeakMap(), follows = new WeakMap();
  K.constructors = [];
  K.tick = 0;
  let count = 0;
  const live = (x) => (K.alive ? K.alive(x) : x);
  K.law = (kind, def) => { laws.set(kind, { kind, fields: [], ...def }); };
  K.lawOf = (kind) => laws.get(kind);
  const plain = (x) => x !== null && typeof x === "object" && (Object.getPrototypeOf(x) === null || K.record(x));
  const nodes = K.nodesOf = (x, out = new Set()) => {
    if (x === null || typeof x !== "object" && typeof x !== "function" || x === API.ground) return out;
    const cell = x instanceof Cell ? x : cells.get(x);
    if (cell) out.add(live(cell));
    else if (x instanceof Piece) out.add(live(x));
    else if (x instanceof Spot || x instanceof Point) [x.piece, x.a, x.b, x.how?.at].forEach((y) => nodes(y, out));
    else if (Array.isArray(x)) x.forEach((y) => nodes(y, out));
    else if (x.each && x.left) [x.left, x.right].forEach((y) => nodes(y, out));
    else if (x.axis instanceof Spot) nodes(x.axis, out);
    else if (typeof x === "object" && plain(x)) Object.values(x).forEach((y) => nodes(y, out));
    return out;
  };
  const list = (map, key) => {
    if (!map.has(key)) map.set(key, new Set());
    return map.get(key);
  };
  const watch = (p) => { for (let q = p; q && !q.watched; q = q.parent) q.watched = true; };
  const join = (n, cell) => {
    if (!(n instanceof Piece)) return n.outputs.add(cell);
    list(outs, n).add(cell);
    watch(n);
  };
  const told = (x) => (x instanceof Piece ? K.say(x) : x.piece ? x.kind + " of " + K.say(x.piece) : x.kind);
  const open = [];
  class Cell {
    constructor(kind, data, refs = {}, more) {
      const law = laws.get(kind);
      if (!law) throw new Error("Unknown design relation " + kind);
      Object.assign(this, { kind, law, data, refs, outputs: new Set(), tick: -1, kept: new Map(), seq: ++count, ...more });
      for (const n of nodes(refs)) join(n, this);
    }
    get piece() { return live(this.onPiece); }
    set piece(p) { this.onPiece = p; }
    get owner() { return live(this.inPiece); }
    set owner(p) { this.inPiece = p; }
    get value() {
      return this.at(this.piece ? K.scaleOf(this.piece.parent) : 1);
    }
    at(unit, within = null) {
      if (this.piece?.due) K.settle(this.piece);
      const { piece, owner } = this, space = piece ? piece.parent : owner ?? (this.law.loose ? within : null), loose = piece || this.law.loose;
      if (this.tick !== K.tick || loose && this.epoch !== K.epoch) {
        this.kept.clear();
        Object.assign(this, { tick: K.tick, epoch: K.epoch });
      }
      if (!this.kept.has(space)) this.kept.set(space, new Map());
      const kept = this.kept.get(space), key = Math.round(unit * 1e9);
      if (kept.has(key)) return kept.get(key);
      if (open.includes(this)) throw new Error("Circular design dependency: " + [...open.slice(open.indexOf(this)), this].map(told).join(" → "));
      open.push(this);
      try {
        const made = K.glance(() => this.law.solve(this.data, this.refs, { unit, cell: this, piece, space, of: (x) => K.cellOf(x).at(unit, space) }));
        kept.set(key, made);
        return made;
      } finally { open.pop(); }
    }
    run() {
      this.tick = -1;
      this.running = true;
      try {
        if (this.law.solve) this.value;
        this.law.apply?.(this.piece, this);
      } finally { this.running = false; }
    }
  }
  K.scaleOf = (p) => {
    let s = 1;
    for (let q = p; q; q = q.parent) s *= q.fixed?.s ?? q.rest ?? q.size;
    return s;
  };
  K.Cell = Cell;
  K.cellOf = (x) => live(x instanceof Cell ? x : x !== null && typeof x === "object" || typeof x === "function" ? cells.get(x) : undefined);
  K.bindCell = (x, cell) => { cells.set(x, cell); return x; };
  K.relations = (p) => rules.get(live(p)) ?? [];
  K.ruleCount = (p) => K.relations(p).length;
  K.relationCount = () => count;
  K.adoptRules = (p, l) => rules.set(p, l);
  K.relate = (p, kind, data, refs, more) => {
    for (const rec of K.watching) rec.dynamic = true;
    const op = new Cell(kind, data, refs, { ...more, piece: p });
    if (!rules.has(p)) rules.set(p, []);
    rules.get(p).push(op);
    const { pose, apply } = op.law;
    if (apply) op.run();
    if (pose && !more?.still) p.place(Object.assign((me, rough) => pose(me, rough, op), { op }), "place by " + kind);
    return op;
  };
  const ridden = (n) => (n instanceof Cell ? n.outputs : list(riders, n));
  K.depend = (p, x) => {
    const l = [...nodes(x)].filter((n) => n !== p);
    l.forEach((n) => ridden(n).add(p));
    return l;
  };
  K.follow = (p, x) => {
    for (const n of follows.get(p) ?? []) ridden(n).delete(p);
    follows.set(p, K.depend(p, x));
  };
  const sources = K.sourcesOf = (x, seen = new Set()) => {
    if (x instanceof Piece) return [x];
    if (seen.has(x)) return [];
    seen.add(x);
    return [...nodes(x instanceof Cell ? x.refs : x)].flatMap((n) => (n instanceof Cell && n.piece ? [n.piece] : sources(n, seen)));
  };
  K.followed = (p) => (follows.get(live(p)) ?? []).map(live);

  const reset = (p) => {
    Object.assign(p, { fixed: null, bared: null, was: null, slack: undefined, stamp: (p.stamp ?? 0) + 1 });
    p.resetPath?.();
  };
  const drop = (p) => {
    reset(p);
    for (let g = p.stood; !K.sealed(p) && g; g = g.stood) reset(g);
    if (!K.sealed(p) && p.kind === "csg") p.kids.forEach(drop);
  };
  const within = (p, top) => {
    for (let q = p; q; q = q.parent) if (q === top) return true;
    return false;
  };
  const leaves = (cell, top) => (cell.piece ? !within(cell.piece, top) : [...cell.outputs].map(live).some((q) => (q instanceof Cell ? leaves(q, top) : !within(q, top))));
  K.affected = (starts) => {
    const shape = new Set(), pose = new Map(), met = new Set(), queue = [], moved = (p) => queue.push([p, "pose", p]), changed = (p) => { queue.push([p, "shape"]); moved(p); };
    const start = (x) => (x instanceof Piece ? changed(x) : queue.push([x]));
    starts.forEach(start);
    while (queue.length) {
      const [x, how, top] = queue.pop(), n = live(x);
      if (n.gone) continue;
      if (n instanceof Cell) {
        if (met.has(n) || n.off) continue;
        met.add(n);
        for (const q of [...n.outputs].map(live)) if (q instanceof Cell) queue.push([q]); else moved(q);
        if (n.piece) changed(n.piece);
        (n.law.also?.(n) ?? []).forEach(start);
        continue;
      }
      if (n.hidden && n.gone) continue;
      const near = [...(outs.get(n) ?? [])].map(live), on = [...(riders.get(n) ?? [])].map(live), group = n.kind === "group" && !K.sealed(n);
      if (how === "shape") {
        if (shape.has(n)) continue;
        shape.add(n);
        near.forEach((c) => queue.push([c]));
        on.forEach(moved);
        if (group && n.mated) n.kids.forEach(moved);
        if (n.how || n.mated) moved(n);
        if (n.parent) queue.push([n.parent, "shape"]);
        continue;
      }
      if (!pose.has(n)) pose.set(n, new Set());
      if (pose.get(n).has(top)) continue;
      pose.get(n).add(top);
      near.filter((c) => leaves(c, top)).forEach((c) => queue.push([c]));
      on.filter((q) => !within(q, top)).forEach(moved);
      if (n !== top) for (const op of rules.get(n) ?? []) if (op.law.pose && sources(op.refs).some((q) => !within(q, top))) queue.push([op]);
      if (group) n.kids.forEach((k) => queue.push([k, "pose", top]));
      if (n === top && n.parent) queue.push([n.parent, "shape"]);
    }
    return { pieces: new Set([...shape, ...pose.keys()]), cells: met };
  };

  const held = (o) => {
    const keys = Object.keys(o).filter((k) => "value" in Object.getOwnPropertyDescriptor(o, k) && k !== "parent");
    const was = keys.map((k) => {
      const v = o[k];
      return [k, v, Array.isArray(v) ? [...v] : k === "mated" && v ? { ...v, values: { ...v.values } } : k === "opts" && v ? { ...v } : undefined];
    });
    return () => {
      for (const k of Object.keys(o)) if (k !== "parent" && !keys.includes(k) && "value" in Object.getOwnPropertyDescriptor(o, k)) delete o[k];
      for (const [k, v, copy] of was) {
        if (Array.isArray(copy)) v.splice(0, v.length, ...copy);
        else if (copy) { for (const x of Object.keys(v)) delete v[x]; Object.assign(v, copy); }
        o[k] = v;
      }
    };
  };
  const keep = (pieces, met) => {
    const back = [];
    for (const p of pieces) {
      back.push(held(p));
      for (let g = p.stood; !K.sealed(p) && g; g = g.stood) back.push(held(g));
      if (!K.sealed(p) && p.kind === "csg") p.kids.forEach((k) => back.push(held(k)));
      if (rules.has(p)) { const l = rules.get(p), was = [...l]; back.push(() => l.splice(0, l.length, ...was)); }
    }
    for (const c of met) { const { data } = c; back.push(() => { c.data = data; }); }
    return () => back.reverse().forEach((fn) => fn());
  };
  const round = (l) => l.map((x) => Math.round(x * 1e9) / 1e9);
  const look = (p) => {
    const f = p.world(), frame = [...f.m.flatMap(round), ...round(f.t), f.s];
    if (K.sealed(p) || p.kind === "group") return JSON.stringify(frame);
    const c = K.core(p), { id, box, ...spec } = c.spec, tools = p.kind === "csg" && !p.spec.chain ? [] : p.kids.slice(1).map((k) => [k.spec.size ?? 0, round(k.local().t)]);
    return JSON.stringify([c.kind, spec, c.path ? c.path().map(round) : 0, c.redo ?? 0, tools, frame]);
  };
  const sums = (pieces) => K.glance(() => new Map([...pieces].filter((p) => !p.husk).map((p) => { try { return [p, look(p)]; } catch { return [p, null]; } })));
  let busy = null;
  const settle = K.settle = (p) => {
    const due = p.due;
    p.due = null;
    if (due) for (const op of due) op.run();
    if (due) drop(p);
  };
  const refresh = () => {
    K.tick++;
    K.epoch++;
    busy.pieces.forEach((p) => { if (!p.gone) drop(p); });
  };
  const enlist = K.enlist = (starts) => {
    const got = K.affected(starts), pieces = [...got.pieces].filter((p) => !busy.pieces.has(p)), met = [...got.cells].filter((c) => !busy.cells.has(c)), built = pieces.find((p) => p.ids || K.under(p));
    if (built) throw new Error(K.say(built) + " is already built. Change the design before rendering or build()");
    busy.undo.push(keep(pieces, met));
    for (const [p, was] of sums(pieces)) busy.before.set(p, was);
    pieces.forEach((p) => busy.pieces.add(p));
    met.forEach((c) => busy.cells.add(c));
    for (const op of got.cells) if (op.piece && op.law.apply && !op.running) (op.piece.due ??= new Set()).add(op);
    refresh();
  };
  const solveAll = () => K.glance(() => {
    for (let round = 0; [...busy.pieces].some((p) => !p.gone && p.due); round++) {
      if (round > 64) throw new Error("This design does not settle: two relations keep changing each other");
      for (const p of busy.pieces) if (!p.gone && p.due) settle(p);
    }
    refresh();
    for (const c of busy.cells) if (c.law.solve && !c.off) c.value;
    for (const p of busy.pieces) if (!p.gone && !p.guest) p.local();
  });
  K.transact = (starts, change) => {
    if (busy) {
      enlist(starts);
      return { result: change(), updated: [] };
    }
    const count = K.all.length, links = K.links.length;
    busy = { pieces: new Set(), cells: new Set(), undo: [], before: new Map() };
    try {
      enlist(starts);
      const result = change();
      refresh();
      solveAll();
      const { before } = busy, after = sums([...before.keys()].filter((p) => !p.gone)), updated = [...after.keys()].filter((p) => after.get(p) !== before.get(p));
      refresh();
      for (const p of updated) p.revision = (p.revision ?? 0) + 1;
      return { result, updated };
    } catch (e) {
      busy.undo.reverse().forEach((fn) => fn());
      busy.pieces.forEach((p) => { if (!p.gone) p.due = null; });
      K.all.length = Math.min(count, K.all.length);
      K.links.length = Math.min(links, K.links.length);
      refresh();
      throw e;
    } finally { busy = null; }
  };

  K.changing = () => !!busy;
  K.graftRelations = (pairs, { old, lost, twin, host, home, moved, undo, forward }) => {
    const put = (m, k, v) => { const had = m.has(k), was = m.get(k); undo.push(() => { had ? m.set(k, was) : m.delete(k); }); v === undefined ? m.delete(k) : m.set(k, v); };
    const swap = (o, k, v) => { const was = o[k]; undo.push(() => { o[k] = was; }); o[k] = v; };
    const edit = (set, x, on) => { if (!set || set.has(x) === on) return; on ? set.add(x) : set.delete(x); undo.push(() => { on ? set.delete(x) : set.add(x); }); };
    const outside = (y, seen = new Set()) => {
      const x = live(y);
      if (!(x instanceof Cell)) return !x.gone && !old.has(x);
      if (x.off || seen.has(x)) return false;
      seen.add(x);
      return x.piece ? !old.has(x.piece) : [...x.outputs].some((q) => outside(q, seen));
    };
    const user = (x) => { const q = live(x); if (!(q instanceof Cell)) return K.say(q); return q.piece ? K.say(q.piece) : user([...q.outputs].find((n) => outside(n))); };
    const refuse = (x, what) => { throw new Error(user(x) + " follows " + what + ", which the new part does not have. Move " + user(x) + " first, or name the counterpart with map"); };
    const kill = (c) => { if (!(c instanceof Cell) || c.piece || c.off) return; swap(c, "off", true); c.outputs.forEach((q) => kill(live(q))); };
    for (const p of lost) if (!twin.has(p)) { const x = [...(outs.get(p) ?? []), ...(riders.get(p) ?? [])].find((q) => outside(q)); if (x) refuse(x, "“" + p.name + "”"); }
    for (const [a, b] of pairs) {
      const mine = rules.get(a) ?? [], fresh = rules.get(b) ?? [], rest = [...fresh];
      const kept = mine.filter((op, i) => (a === host ? i >= home.rules : op.seq > home.since && !op.law.pose && !op.law.apply && op.kind !== "port" && op.kind !== "edge"));
      for (const op of mine) if (!kept.includes(op)) {
        for (const n of nodes(op.refs)) edit(n instanceof Cell ? n.outputs : outs.get(n), op, false);
        const at = rest.findIndex((n) => n.kind === op.kind && n.data?.name === op.data?.name && n.data?.side === op.data?.side), far = [...op.outputs].filter((q) => outside(q));
        if (at < 0) {
          if (far.length) refuse(far[0], "the " + op.kind + " of “" + a.name + "”");
          swap(op, "off", true);
          continue;
        }
        const [to] = rest.splice(at, 1), own = Object.getOwnPropertyDescriptors(op), proto = Object.getPrototypeOf(op);
        far.forEach((q) => edit(to.outputs, live(q), true));
        undo.push(() => { Object.setPrototypeOf(op, proto); Object.defineProperties(op, own); });
        forward(op, to);
      }
      for (const op of fresh) swap(op, "piece", a);
      [...(outs.get(a) ?? [])].map(live).forEach((c) => { if (!outside(c) && !kept.includes(c)) kill(c); });
      put(rules, a, fresh.length + kept.length ? [...fresh, ...kept] : undefined);
      put(outs, a, new Set([...[...(outs.get(a) ?? [])].map(live).filter((c) => kept.includes(c) || outside(c)), ...(outs.get(b) ?? [])]));
      put(riders, a, new Set([...[...(riders.get(a) ?? [])].map(live).filter((q) => outside(q)), ...(riders.get(b) ?? [])]));
      if (a !== host || !moved) put(follows, a, follows.get(b));
    }
    for (const [p, q] of twin) {
      const to = live(q);
      put(outs, to, new Set([...(outs.get(to) ?? []), ...[...(outs.get(p) ?? [])].map(live).filter((c) => outside(c))]));
      put(riders, to, new Set([...(riders.get(to) ?? []), ...[...(riders.get(p) ?? [])].map(live).filter((c) => outside(c))]));
    }
  };

  const PLACES = ["on", "under", "hang", "against", "beside", "inside", "within", "at", "center", "pin", "connect", "frame"];
  const MOVES = ["set", "shift", "grow", "mirror", "pose", "drag", "bend", "twist", "taper", "wrap"];
  const SHOWN = ["on", "under", "hang", "against", "beside", "inside", "pin", "connect"];
  const release = (p) => {
    const l = rules.get(p), op = busy ? undefined : (p.stood?.how ?? p.how)?.op;
    if (!op || op.kind === "frame" || !l?.includes(op)) return;
    l.splice(l.indexOf(op), 1);
    op.off = true;
    for (const n of nodes(op.refs)) (n instanceof Cell ? n.outputs : outs.get(n))?.delete(op);
  };
  const placed = (name, fn) => function (...args) {
    release(this);
    if (!this.watched || busy || this.held) return fn.apply(this, args);
    K.transact([this], () => fn.apply(this, args));
    return this;
  };
  K.constructors.push(() => {
    const proto = Piece.prototype;
    proto.within = proto.inside;
    for (const name of PLACES) {
      const fn = proto[name];
      let deep = 0;
      proto[name] = placed(name, function (...args) {
        deep++;
        try {
          fn.apply(this, args);
        } finally { deep--; }
        if (!deep) {
          this.placing = { method: name, args };
          if (SHOWN.includes(name)) K.follow(this, args[0]);
          else K.follow(this, Array.isArray(args[0]) ? null : args[0]);
        }
        return this;
      });
    }
    for (const name of MOVES) {
      const fn = proto[name];
      proto[name] = function (...args) {
        if (!this.watched || busy) return fn.apply(this, args);
        return K.transact([this], () => fn.apply(this, args)).result;
      };
    }
    const { clone } = proto;
    proto.clone = function (...args) {
      const c = clone.apply(this, args);
      if (K.sealed(this)) return c;
      if (this.placing) {
        c.placing = this.placing;
        K.follow(c, this.placing.args[0]);
      }
      if (!this.kids.length) for (const op of rules.get(this) ?? []) if (op.law.pose) K.relate(c, op.kind, { ...op.data }, op.refs, { make: op.make, ready: op.ready });
      return c;
    };
    const own = proto.adopt;
    proto.adopt = function (l, who) {
      own.call(this, l, who);
      if (this.kids.some((k) => k.watched || K.relations(k).some((op) => op.law.pose && nodes(op.refs).size))) {
        K.epoch++;
        watch(this);
      }
      return this;
    };
  });
  K.plainData = plain;
})();

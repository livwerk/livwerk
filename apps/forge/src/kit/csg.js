"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const SAY = { union: "union", subtract: "subtraction", intersect: "intersection" }, OWN = ["round", "chamfer", "skin", "keep", "spots"], MELT = ["blend", "cell", "relax", "crease"], MAKE = ["mat", "float", "through", "noise", "grain"];
  const BODY = ["kind", "spec", "opts", "stretch", "kids", "path", "raw", "pinned", "born", "redo", "own", "scan", "taken", "soft", "drawn", "husk"];
  const plain = (x) => !!x && K.record(x) && !x.each;
  const costs = new WeakMap(), temps = K.temps = [], WORK = K.work = {}, called = (op) => SAY[op] ?? WORK[op].say;
  let count = 0;
  const hush = (fn) => {
    const was = K.quiet;
    K.quiet = true;
    try {
      return fn();
    } finally {
      K.quiet = was;
    }
  };
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const start = (p, n) => p.spec.steps.slice(0, n).reduce((s, x) => s + x.n, 1);

  const stirs = (p) => p.busy || !K.sealed(p) && p.kids.some(stirs);
  const made = (p, more, parent) => Object.defineProperty(Object.assign(Object.create(Piece.prototype), p, { busy: false, bared: null, was: null, slack: undefined }, more), "parent", { get: parent, set() {} });
  const before = (p, n) => {
    if (p.was?.stamp !== (p.stamp ?? 0)) p.was = { stamp: p.stamp ?? 0 };
    return p.was[n] ??= made(p, { seal: undefined, real: p.real ?? p, spec: { ...p.spec, steps: p.spec.steps.slice(0, n) }, kids: p.kids.slice(0, start(p, n)) }, () => p.parent);
  };
  K.now = (p) => {
    if (p.kind !== "csg" || !p.spec.steps.length) return p;
    const i = p.kids.findIndex(stirs), n = p.spec.steps.findIndex((_, k) => i < start(p, k + 1));
    return i < 0 ? p : before(p, i ? n : 0);
  };
  K.grown = (p) => (p.kind === "csg" ? p.kids.filter((_, i) => !i || K.stepOf(p, i).op === "union") : p.kids);
  K.stepOf = (p, x) => {
    const i = typeof x === "number" ? x : p.kids.indexOf(x);
    return p.spec.steps.find((_, k) => i < start(p, k + 1));
  };
  K.core = (p) => (p.spec.chain ? K.core(p.kids[0]) : p);
  K.blendOf = (p) => p.spec.steps?.find((s) => s.blend)?.blend ?? 0;
  K.crisp = (p) => p.kind === "csg" && p.spec.steps.length > 0 && !K.blendOf(p);
  K.meltable = (p, op) => {
    if (p.kind !== "csg") return p.kids.map((k) => [k, op]);
    if (K.organic(p) || p.spec.steps.some((s) => s.op === "intersect" || WORK[s.op] || s.round || s.chamfer || op && s.op === "subtract")) return null;
    return p.kids.map((k, i) => [k, i && K.stepOf(p, i).op === "subtract" ? "cut" : op]);
  };
  K.warped = (p) => p.kind === "csg" && p.spec.steps.some((s) => WORK[s.op]);
  K.guessed = (fn) => {
    const was = K.guess;
    K.guess = true;
    try {
      return fn();
    } finally {
      K.guess = was;
    }
  };
  const all = K.ends = (p) => (p.kids.length ? p.kids.flatMap(all) : [p]);
  K.matsOf = (p) => (p.kind === "csg" ? [...new Set([...all(p).map(K.matOf), ...p.spec.steps.filter((s) => s.skin).map((s) => K.paint(s.skin))])] : [...new Set([K.matOf(p), K.cutOf(p, K.matOf(p))].filter(Boolean))]);

  const NEAR = 1e-5, sides = [0, 1, 2].flatMap((i) => [1, -1].map((s) => [0, 1, 2].map((k) => (k === i ? s : 0))));
  const inPoly = (l, x, y) => l.reduce((s, a, i) => {
    const b = l[(i + 1) % l.length], d = [b[0] - a[0], b[1] - a[1]], t = API.clamp(((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1] || 1), 0, 1);
    if (Math.abs(a[0] + d[0] * t - x) + Math.abs(a[1] + d[1] * t - y) < NEAR) return { on: true };
    return s.on ? s : { in: a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * d[0] ? !s.in : s.in };
  }, { in: false });
  const HOLDS = {
    box: ({ size }, v) => v.every((x, i) => Math.abs(x) <= size[i] / 2 + NEAR),
    cylinder: ({ r, r_top, h }, [x, y, z]) => Math.abs(y) <= h / 2 + NEAR && Math.sqrt(x * x + z * z) <= API.lerp(r, r_top, y / h + 0.5) + NEAR,
    extrude({ outline, depth }, [x, y, z]) { const s = inPoly(outline, x, y); return Math.abs(z) <= depth / 2 + NEAR && !!(s.on || s.in); },
  };
  const third = (a, b) => [0.25, 0.5, 0.75].map((t) => V.mix(a, b, t));
  const EDGES = {
    box: ({ size }) => sides.flatMap((a, i) => sides.slice(i + 1).filter((b) => !V.dot(a, b)).map((b) => { const c = V.cross(a, b), m = V.had(V.add(a, b), size), at = (s) => V.mul(V.add(m, V.mul(V.had(c, size), s)), 0.5); return [[...a, ...b], third(at(-1), at(1))]; })),
    cylinder: ({ r, r_top, h }) => [1, -1].filter((s) => s < 0 || r_top > 0).map((s) => [[0, s, 0, 0, s, 0], Array.from({ length: 8 }, (_, i) => { const q = s > 0 ? r_top : r; return [q * API.cosd(i * 45), s * h / 2, q * API.sind(i * 45)]; })]),
    extrude({ outline, depth }) {
      const turn = outline.reduce((s, a, i) => { const b = outline[(i + 1) % outline.length]; return s + a[0] * b[1] - b[0] * a[1]; }, 0) < 0 ? -1 : 1;
      return outline.flatMap((a, i) => { const b = outline[(i + 1) % outline.length], n = V.norm([(b[1] - a[1]) * turn, (a[0] - b[0]) * turn, 0]); return [1, -1].map((s) => [[0, 0, s, ...n], third([...a, s * depth / 2], [...b, s * depth / 2])]); });
    },
  };
  const joints = (p) => {
    let top = p.real ?? p;
    while (top.parent?.kind === "csg") top = top.parent;
    if (top.met?.stamp === (top.stamp ?? 0)) return top.met.map;
    const l = K.leaves(top).filter((k) => HOLDS[k.kind] && k.stretch.every((x) => x === 1)).map((k) => [k, k.seen(top)]), map = new Map();
    if (l.length < 200) for (const [k, f] of l) {
      const met = EDGES[k.kind](k.spec).filter(([, pts]) => pts.filter((v) => { const w = Fr.point(f, v); return l.some(([q, g]) => q !== k && HOLDS[q.kind](q.spec, Fr.pointBack(g, w))); }).length * 2 > pts.length).map(([n]) => n);
      if (met.length) map.set(k, met);
    }
    top.met = { stamp: top.stamp ?? 0, map };
    return map;
  };

  const put = ({ key, tint }, id, f) => engine.call("__unit", { op: "put", key, mat: tint, names: [id], list: [Fr.placed(f)] });
  const many = (l) => [...l.reduce((m, k) => m.set(k.name, (m.get(k.name) ?? 0) + 1), new Map())].map(([n, c]) => n + (c > 1 ? "×" + c : "")).join(", ");
  const lay = (k, host, step, bare, whose) => {
    if (k.kind === "group") return k.kids.filter((q) => !q.hidden).flatMap((q) => lay(q, host, step, bare, whose));
    const id = "_csg" + ++count;
    whose.set(id, k);
    if (k.kind === "csg" && !K.organic(k)) {
      put(knit(k, bare), id, k.seen(host));
      return [id];
    }
    const opts = k.opts;
    k.world = () => k.seen(host);
    if (step && step.op !== "union") k.opts = { round: 0, ...opts };
    if (bare < 2) k.snug = joints(host).get(k);
    try {
      K.hands.one(k, id, bare);
    } finally {
      delete k.world;
      delete k.snug;
      k.opts = opts;
    }
    return [id];
  };
  const checked = (id) => {
    const r = engine.call("mesh.check", { ids: id, solid: true, selfhit: false }).objects[0];
    return { ...r, solid: r };
  };
  const cut = (p, whose, id, rest, more) => {
    if (!rest.length) return checked(id);
    const where = (v) => "[" + ((p.real ?? p).busy ? v : K.glance(() => Fr.point((p.real ?? p).world(), v))).map((x) => +x.toFixed(4)).join(", ") + "]", fail = (t) => { throw new Error(K.say(p) + " " + SAY[more.op] + " failed: " + t); };
    let r;
    try {
      r = engine.call("mesh.boolean", JSON.parse(JSON.stringify({ id, with: rest, ...more })));
    } catch (e) {
      if (!(e instanceof EngineError)) throw e;
      const at = /\[[-\d., ]+\]/, said = [...whose].reverse().reduce((s, [n, k]) => s.replace(new RegExp(n + "(?!\\d)", "g"), K.say(k)), e.detail);
      fail(said.replace(at, (m) => where(JSON.parse(m))) + (more.round || more.chamfer ? " (cutter: " + many(rest.map((x) => whose.get(x))) + ")" : "") + (e.hint ? ". " + e.hint : ""));
    }
    if (r.open) fail(K.say(whose.get(id)) + " is an open sheet with a boundary near " + where(r.open.at) + ". Give it thickness first");
    if (!r.tris) throw new Error(K.say(p) + " after " + SAY[more.op] + " has nothing left. Check the placement of " + many(rest.map((x) => whose.get(x))) + " in the scene");
    if (r.missed && !K.baring) engine.call("__warn", K.say(p) + " " + SAY[more.op] + ": " + many(r.missed.map((x) => whose.get(x))) + " did not intersect it; " + (more.op === "union" ? "the union still has separate pieces" : "nothing was removed"));
    call("mesh.delete", { ids: rest });
    return r;
  };
  const make = (p, key, bare) => K.alone(p, () => {
    const was = [K.baring, K.quiet], host = p.real ?? p, steps = p.spec.steps, i = steps.length - 1, s = steps[i], tools = p.kids.slice(start(p, i)), whose = new Map();
    K.baring = bare > 1 ? API.clamp(Math.max(...K.guessed(() => p.extent)) * 0.00025, 0.0001, 0.001) : undefined;
    K.quiet = true;
    try {
      const join = (l) => (l.length > 1 && cut(p, whose, l[0], l.slice(1), { op: "union" }), l[0]);
      const base = () => {
        if (!i) return join(lay(p.kids[0], host, null, bare, whose));
        const id = "_csg" + ++count;
        whose.set(id, host);
        put(knit(before(p, i), bare), id, Fr.ID);
        return id;
      };
      let id, r;
      if (s.blend) {
        const old = i ? base() : null, parts = [...(old ? [{ kind: "mesh", id: old }] : K.parts(p.kids[0], p.kids[0].local())), ...tools.flatMap((k) => K.parts(k, k.local()))];
        id = "_csg" + ++count;
        K.hands.form(p, id, s, parts, bare);
        if (old) call("mesh.delete", { ids: old });
        r = checked(id);
      } else if (WORK[s.op]) {
        const l = i ? [base()] : lay(p.kids[0], host, null, bare, whose);
        [id] = l;
        if (l.length > 1) call("mesh.join", { ids: l, id });
        WORK[s.op].run(id, s, bare);
        r = checked(id);
      } else {
        id = base();
        const rest = s.op === "intersect" ? tools.map((k) => join(lay(k, host, s, bare, whose))) : tools.flatMap((k) => lay(k, host, s, bare, whose));
        r = cut(p, whose, id, rest, { op: s.op, ...(bare < 2 && { round: s.round, chamfer: s.chamfer, segs: s.round && K.rings.edge(p, s.round), mat: s.skin && !bare ? K.paint(s.skin) : undefined }) });
      }
      const map = { tris: r.tris, volume: r.solid.volume, closed: r.solid.closed, touch: r.touch, box: bare ? engine.call("sculpt.probe", { ids: [id] }).bounds : undefined };
      return engine.call("__unit", { op: "keep", key, ids: [id], names: ["@"], map: JSON.stringify(map) });
    } finally {
      [K.baring, K.quiet] = was;
    }
  });
  const knit = (p, how, pose) => {
    const t = K.tell(p, true), woven = t.mats.filter(K.grained), bare = how === 1 && !woven.length ? 0 : how, s = p.spec.steps.at(-1), fine = bare > 1 ? 0 : [[...new Set(all(p).map(K.slackOf))], all(p).map((k) => joints(p).get(k) ?? 0)], id = (p.real ?? p).name + " " + called(s.op) + " " + many(p.kids.slice(start(p, p.spec.steps.length - 1)));
    const had = engine.call("__unit", { op: "find", id, ...K.traceOf(p, pose, K.batch), step: p.spec.steps.length, mat: t.tint, hush: bare > 0, desc: toArgs(["csg", bare, fine, t.core]), mats: bare ? [] : woven, objs: t.objs });
    const k = had.names ? had : make(p, had.key, bare);
    if (bare < 2 && !costs.has(s)) costs.set(s, { ms: k.ms, kept: !!had.names });
    return { key: k.key, tint: t.tint, ...JSON.parse(k.map) };
  };
  K.weave = (p, id) => {
    const f = p.world();
    put(knit(p, K.feeling ? 1 : 0, f), id, f);
  };
  K.bare = (p) => {
    if (p.bared?.stamp !== (p.stamp ?? 0) || !temps.includes(p.bared.id)) {
      const k = knit(p, 2), id = "_csg" + ++count;
      put(k, id, Fr.ID);
      temps.push(id);
      p.bared = { stamp: p.stamp ?? 0, id, box: k.box };
    }
    return p.bared.id;
  };
  K.clear = (own = []) => {
    const ids = [...own, ...temps.splice(0)];
    if (ids.length) engine.call("mesh.delete", { ids });
  };
  K.boxed = (p, d) => {
    K.bare(p);
    const [lo, hi] = p.bared.box;
    return d.reduce((s, x, k) => s + x * (x > 0 ? hi[k] : lo[k]), 0);
  };

  const read = (title, args, made) => {
    const l = [...args], o = plain(l.at(-1)) ? l.pop() : {}, own = [...OWN, ...(title === "union" ? MELT : []), ...(made ? MAKE : [])];
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(title + " does not recognize " + odd + ". Options: " + own.join(", "));
    for (const k of ["round", "chamfer", "blend", "cell"]) if (o[k] !== undefined && !(Number.isFinite(o[k]) && o[k] > 0)) throw new Error(title + " " + k + " requires a positive number (meters)");
    if ([o.round, o.chamfer, o.blend].filter(Boolean).length > 1) throw new Error(title + ": round (fillet), chamfer (bevel)" + (title === "union" ? " and blend (smooth union)" : "") + " are mutually exclusive");
    if (!o.blend && MELT.some((k) => o[k] !== undefined)) throw new Error("cell, relax and crease apply only to blend. Specify blend too");
    const parts = K.flat(l), bad = parts.find((p) => !(p instanceof Piece));
    if (bad !== undefined) throw new Error(title + " accepts parts only, got " + String(bad));
    return [parts, o];
  };
  const seize = (p, spare) => {
    for (const m of all(p)) if (m.kind === "mesh" && !m.own) {
      const id = "_own" + ++count, was = m.spec.id;
      engine.call("mesh.copy", { from: was, id });
      Object.assign(m, { spec: { id }, own: true, taken: true });
      if (!spare && !K.all.some((x) => !K.sealed(x) && x.spec?.id === was)) engine.call("mesh.delete", { ids: was });
    }
  };
  K.seize = seize;
  const take = (n, list, title, keep, guest) => {
    for (const t of list) {
      if (t === n) throw new Error(K.say(t) + " cannot be combined with itself using " + SAY[title]);
      const copy = t.parent || t.ids || keep, q = copy ? t.clone() : t;
      if (copy) K.adoptRules(q, []);
      if (copy) Object.assign(q, { how: guest ? (me) => t.seen(me.parent) : () => t.seen(null), nudges: [] });
      seize(q, copy);
      q.hidden = false;
      n.adopt([q], title);
      if (guest) q.guest = guest;
    }
  };
  const step = (op, n, o) => ({ op, n, ...Object.fromEntries(["round", "chamfer", ...MELT].filter((k) => o[k] !== undefined).map((k) => [k, o[k]])), ...(o.skin === undefined ? {} : { skin: { mat: K.paint(o.skin) } }) });

  const stand = (g, me) => (g.size === me.size && g.flip === me.flip && g.parent === me.parent ? g : made(g, { size: me.size, flip: me.flip, fixed: null }, () => me.parent)).local();
  K.stand = (p, { s, flip }) => {
    if (!K.sealed(p)) return p.stood && stand(p.stood, p);
    const r = p.seal.rest;
    return r && { ...r, s, flip, t: V.mul(flip === r.flip ? r.t : [-r.t[0], r.t[1], r.t[2]], s / r.s) };
  };
  K.unmoved = (p) => (p.stood && (!p.how || p.how.of === p.stood) ? p.stood : null);
  const hold = K.hold = (p) => {
    if (p.kind === "csg" && K.unmoved(p) && !p.nudges.length) return p.stood;
    const g = made(p, { nudges: [...p.nudges], kids: [...p.kids], real: p.kind === "csg" ? p : undefined }, () => p.parent);
    if (p.kind !== "csg") {
      const core = K.make(p.name, p.kind, {}, {});
      for (const k of BODY) core[k] = p[k];
      for (const k of BODY) p[k] = undefined;
      Object.assign(p, { kind: "csg", spec: { steps: [], chain: true }, opts: {}, stretch: [1, 1, 1], kids: [core] });
      Object.assign(core, { parent: p, site: p.site, how: (_, f) => f });
      core.kids.forEach((k) => { k.parent = core; });
      if (K.longBoxes.has(p)) K.longBoxes.add(core).add(g);
      seize(core);
      if (core.raw) {
        K.pathOf(core, core.raw);
        g.path = () => core.path();
      }
    }
    Object.assign(p, { stood: g, nudges: [] });
    if (p.how) p.how = Object.assign((me) => stand(g, me), { of: g });
    return g;
  };
  const chain = (op) => function (...args) {
    const [parts, o] = read(op, args);
    if (this.ids) throw new Error(K.say(this) + " is already built. Call " + op + " before rendering or build()");
    if (!parts.length) throw new Error(K.say(this) + "." + op + " requires parts");
    const g = hold(this), n = this.kids.length;
    take(this, parts, op, o.keep, g);
    this.spec = { ...this.spec, steps: [...this.spec.steps, step(op, this.kids.length - n, o)] };
    K.touch(this);
    return K.hooks(this, o.spots);
  };
  const whole = (op) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [parts, o] = read(op, args, true);
    if (parts.length < (op === "union" ? 1 : 2)) throw new Error(op + " requires parts: " + op + "(\"name\", a, b)");
    const p = K.make(name ?? parts[0].name, "csg", { steps: [step(op, parts.length - 1, o)] }, Object.fromEntries(MAKE.filter((k) => o[k] !== undefined).map((k) => [k, o[k]])));
    if (typeof o.noise === "number") p.opts.noise = { amount: o.noise };
    take(p, parts, op, o.keep);
    return K.hooks(p, o.spots);
  };
  for (const op of Object.keys(SAY)) {
    Piece.prototype[op] = chain(op);
    API[op] = whole(op);
  }
  K.rimmed = (p, r, where) => {
    if (where !== undefined) throw new Error(K.say(p) + " has a Boolean operation. round(meters) rounds the last cut without face selection. To round original edges, call it before " + p.spec.steps[0].op + " instead");
    const steps = [...p.spec.steps], { chamfer, ...s } = steps.pop();
    if (WORK[s.op]) throw new Error(K.say(p) + " has already undergone " + called(s.op) + ". Call round first");
    p.spec = { ...p.spec, steps: [...steps, { ...s, round: r || undefined }] };
    return p;
  };

  WORK.fillet = { say: "round edges", run: (id, s) => { const { solid, ...r } = engine.call("mesh.fillet", { id, ...s.how }); return r; } };
  Piece.prototype.fillet = function (r, at, o = {}) {
    const who = K.say(this) + " fillet";
    if (this.ids) throw new Error(K.say(this) + " is already built. Call fillet before rendering or build()");
    if (![].concat(r).length || [].concat(r).some((x) => !(Number.isFinite(x) && x > 0))) throw new Error(who + " expects fillet(0.006, [x, y, z]): radius in meters (or a list for variable radius), then one or more points near the edge");
    const l = at === undefined ? undefined : Array.isArray(at) && typeof at[0] === "number" ? [at] : [].concat(at), f = this.world();
    const pts = l?.map((p) => { const v = p?.point ?? p; if (!Array.isArray(v) || v.length !== 3 || !v.every(Number.isFinite)) throw new Error(who + " needs a point [x, y, z] near the edge, got " + K.lit(p)); return Fr.point(Fr.inv(f), v); });
    K.hold(this);
    this.spec = { ...this.spec, steps: [...this.spec.steps, { op: "fillet", n: 0, how: { r: [].concat(r).map((x) => x / f.s), at: pts, crease: o.crease, skin: o.skin === undefined ? undefined : K.paint(o.skin) } }] };
    K.touch(this);
    return this;
  };

  const inside = (p) => {
    const l = [], walk = (q) => q.kids.flatMap(K.inner).forEach((k) => { l.push(k); walk(k); });
    walk(p);
    const seen = new Map(), total = new Map();
    l.forEach((k) => total.set(k.name, (total.get(k.name) ?? 0) + 1));
    return l.map((k) => { seen.set(k.name, (seen.get(k.name) ?? 0) + 1); return [k, k.name + (total.get(k.name) > 1 ? "#" + seen.get(k.name) : "")]; });
  };
  K.insides = inside;
  Piece.prototype.inner = function (name) {
    const l = inside(this), got = l.filter(([, n]) => n === name);
    if (got.length === 1) return got[0][0];
    const same = got.length ? [] : l.filter(([k]) => k.name === name).map(([k]) => k);
    if (same.length > 1 && same.slice(1).every((k) => inside(same[0]).some(([q]) => q === k))) return same[0];
    throw new Error(K.say(this) + ": " + (l.some(([k]) => k.name === name) ? "multiple matches for " + name + ". Specify one of: " : "no match for " + name + ". Available: ") + l.map(([, n]) => n).filter((n) => got.length || !l.some(([k]) => k.name === name) || n.startsWith(name + "#")).join(", "));
  };
  const sized = (p) => {
    const q = K.core(p);
    if (q.born) return " " + q.born.title + q.born.args.map((x) => (plain(x) ? { ...x, mat: undefined } : x)).filter((x) => x !== undefined && !(plain(x) && Object.values(x).every((v) => v === undefined))).map((x) => " " + K.lit(x)).join("");
    return q.kids.length ? "" : " " + q.kind;
  };
  const how = (s) => {
    const c = costs.get(s);
    return called(s.op) + ["round", "chamfer", "blend"].filter((k) => s[k]).map((k) => " " + k + " " + s[k]).join("") + (s.skin ? " skin" : "") + (c && !c.kept ? "  recomputed in " + c.ms.toFixed(0) + " ms" : "  reused");
  };
  Piece.prototype.tree = function () {
    if (this.mated) return K.mateTree(this);
    const names = new Map(inside(this)), out = [], steps = (p) => (p.kind === "csg" ? p.spec.steps : []);
    const told = steps(this).length ? hush(() => K.glance(() => knit(this, 1))) : null;
    const row = (p) => ({ text: sized(p) + (steps(p).length === 1 && !p.spec.chain ? " = " + how(steps(p)[0]) : ""), name: names.get(p) ?? p.name, called: p.name, kids: under(p) });
    const pack = (l) => l.reduce((m, r) => {
      const last = m.at(-1);
      if (last && !r.kids.length && !last.kids.length && last.called === r.called && last.text === r.text) last.to = r.name;
      else m.push(r);
      return m;
    }, []);
    const under = (p) => {
      if (steps(p).length < 2 && !p.spec.chain) return pack(p.kids.flatMap(K.inner).map(row));
      return [...(p.spec.chain ? under(p.kids[0]) : K.inner(p.kids[0]).map(row)), ...steps(p).map((s, i) => ({ text: how(s), name: "", kids: pack(p.kids.slice(start(p, i), start(p, i + 1)).flatMap(K.inner).map(row)) }))];
    };
    const print = (r, head, tail) => {
      out.push(head + r.name + (r.to ? "…" + r.to : "") + r.text);
      r.kids.forEach((k, i) => { const end = i === r.kids.length - 1; print(k, tail + (end ? "└ " : "├ "), tail + (end ? "  " : "│ ")); });
    };
    print(row(this), "", "");
    if (told) out[0] += "  volume " + told.volume.toPrecision(5) + " m³, " + told.tris + " triangles, " + (told.closed ? "closed" : "open");
    return out.join("\n");
  };
})();

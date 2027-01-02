"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const small = (p) => Math.min(...p.extent);
  const { bevel, rings } = K;
  const arc = (cx, cy, r, a0, a1, n) => Array.from({ length: n + 1 }, (_, i) => {
    const a = a0 + (a1 - a0) * i / n;
    return [Math.max(0, cx + r * API.cosd(a)), cy + r * API.sind(a)];
  });
  const swell = (r) => {
    const at = (i) => r[API.clamp(i, 0, r.length - 1)];
    return Array.from({ length: (r.length - 1) * 6 + 1 }, (_, j) => {
      const i = Math.min(Math.floor(j / 6), r.length - 2), t = j / 6 - i, [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
      return Math.max(0, b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * b - a - 3 * c + d))));
    });
  };

  const spared = (p) => (p.opts.keep ? [...(p.snug ?? []), ...p.opts.keep] : p.snug);
  const CRISP = {
    ball(p, id, s, call) {
      const [segs, tall] = rings.ball(p, Math.max(...p.spec.r));
      call("mesh.sphere", { id, mat: s.mat, r: p.spec.r, segs, rings: tall });
    },
    box(p, id, s, call) {
      const e = bevel(p);
      call("mesh.box", { id, mat: s.mat, size: p.spec.size });
      if (e > 1e-6) call("mesh.bevel", { id, width: e, segments: rings.edge(p, e), ...p.opts.edge, skip: spared(p) });
    },
    cylinder(p, id, s, call) {
      const { r, r_top: t, h } = p.spec, e = bevel(p), n = p.opts.segs ?? rings.ring(p, Math.max(r, t));
      const at = (d) => (!spared(p)?.some((s) => s[1] === d) && (!p.opts.edge || p.opts.edge.face.some((f) => f[1] * d > 0.5)) ? e : 0);
      const a = Math.min(at(-1), r * 0.9), b = Math.min(at(1), t * 0.9), y = h / 2;
      const profile = [[0, -y], ...(a > 1e-6 ? arc(r - a, -y + a, a, -90, 0, rings.edge(p, a)) : [[r, -y]]), ...(b > 1e-6 ? arc(t - b, y - b, b, 0, 90, rings.edge(p, b)) : [[t, y]]), ...(t > 1e-6 ? [[0, y]] : [])];
      call("mesh.lathe", { id, mat: s.mat, profile, segs: n, crease: p.opts.crease ?? (n > 16 ? 50 : 20) });
    },
    torus: (p, id, s, call) => call("mesh.torus", { id, mat: s.mat, r: p.spec.r, tube: p.spec.tube, segs: p.opts.segs ?? rings.ring(p, p.spec.r) * 2, sides: p.opts.segs ? Math.max(5, Math.round(p.opts.segs / 2)) : rings.tube() }),
    lathe: (p, id, s, call) => call("mesh.lathe", { id, mat: s.mat, profile: p.opts.curve ? rings.run(p, p.spec.profile).map((i) => p.spec.profile[i]) : p.spec.profile, caps: K.ringed(p.spec.profile) ? false : undefined, segs: rings.lathe(p, p.sup([1, 0, 0])), crease: p.opts.crease ?? 35 }),
    extrude(p, id, s, call) {
      const { outline, holes, depth } = p.spec;
      const e = bevel(p, depth * 0.3), segs = rings.edge(p, e), some = p.opts.edge ?? (spared(p) && { face: [[0, 0, 1], [0, 0, -1]] });
      call("mesh.extrude", { id, mat: s.mat, outline, holes, depth, ...(e > 1e-6 && !some ? { bevel: e, segs } : {}) });
      call("mesh.move", { id, rot: [-90, 0, 0] });
      call("mesh.move", { id, at: [0, 0, depth / 2] });
      if (e > 1e-6 && some) call("mesh.bevel", { id, width: e, segments: segs, ...some, skip: spared(p) });
    },
    limb(p, id, s, call) {
      let path = p.path();
      const r = [].concat(p.spec.r), rs = r.length > 2 ? swell(r) : r, big = Math.max(...rs), flat = p.spec.flat ?? 1;
      let scales = path.map((_, i) => {
        if (rs.length < 2) return 1;
        const q = i / Math.max(1, path.length - 1) * (rs.length - 1), k = Math.min(Math.floor(q), rs.length - 2);
        return API.lerp(rs[k], rs[k + 1], q - k) / big;
      });
      const kept = rings.run(p, path.map((q, i) => [...q, scales[i] * big]));
      [path, scales] = [path, scales].map((l) => kept.map((i) => l[i]));
      if (!p.opts.crisp) {
        const cap = (end, near, k) => rings.cap().map((a) => ({ p: V.add(end, V.mul(V.norm(V.sub(end, near)), big * k * API.sind(a) * (flat < 0.5 ? flat : 1))), k: k * API.cosd(a) }));
        const n = path.length - 1;
        const head = cap(path[0], path[1], scales[0]), tail = cap(path[n], path[n - 1], scales[n]).reverse();
        path = [...head.map((c) => c.p), ...path, ...tail.map((c) => c.p)];
        scales = [...head.map((c) => c.k), ...scales, ...tail.map((c) => c.k)];
      }
      const sides = rings.side(p, big);
      const w = p.opts.strip ? bevel(p, big * flat * 0.9) : 0;
      const section = flat < 1 ? (p.opts.strip ? [[-1, -1], [1, -1], [1, 1], [-1, 1]].flatMap(([x, y]) => (w ? (x * y > 0 ? [[x * big, y * (big * flat - w)], [x * (big - w), y * big * flat]] : [[x * (big - w), y * big * flat], [x * big, y * (big * flat - w)]]) : [[x * big, y * big * flat]])) : Array.from({ length: sides }, (_, i) => [big * API.cosd(i * 360 / sides), big * flat * API.sind(i * 360 / sides)])) : undefined;
      const across = p.spec.side && section ? section.map(([x, y]) => [-y, x]) : section;
      call("mesh.sweep", { id, mat: s.mat, path, ...(section ? { section: across, up: p.spec.side ?? K.lie(p) } : { radius: big, sides }), scales: scales.every((k) => k === 1) ? undefined : scales.map((k) => Math.max(k, 0.02)) });
    },
  };

  const bake = (p, id, mat, pose, plan, bare, move) => {
    const trace = bare ? {} : K.traceOf(p, pose, K.batch);
    const desc = toArgs(plan.map(([op, { id, mat, ...args }]) => [op, args]));
    const hit = engine.call("__unit", { op: "shape", id, mat, desc, ...trace });
    if (hit == null && move) return call(plan[0][0], { ...plan[0][1], ...move });
    if (hit !== true) {
      for (const [name, args] of plan) call(name, args);
      if (hit === false) engine.call("__unit", { op: "freeze", id });
    }
    if (move) call("mesh.move", { id, ...move });
  };
  const bypass = (p, id, mat, pose, reason, bare) => {
    if (!bare && K.tracing) engine.call("__unit", { op: "shape", id, mat, skip: reason, ...K.traceOf(p, pose) });
  };

  const organic = K.organic = (p) => p.opts.noise || p.opts.grow || p.opts.sym;
  const cellOf = (p, s) => {
    if (s.cell) return s.cell;
    const far = K.baring ? 1 : p.world().s, big = Math.max(...K.guessed(() => p.extent)) * far;
    const thin = K.leaves(p).reduce((m, k) => Math.min(m, k.thin * (K.baring ? 1 : k.world().s)), Infinity);
    const melt = s.blend > 0 ? s.blend * far / 4 : Infinity;
    return API.clamp(Math.min(thin / 2.2, melt), big / 260, big / 110) * rings.cell();
  };
  K.leaves = (p) => (p.kids.length ? K.grown(p).flatMap(K.leaves) : [p]);
  Object.defineProperty(Piece.prototype, "thin", { get() {
    if (this.kind === "limb") return Math.min(...[].concat(this.spec.r).filter((r) => r > 0)) * 2 * (this.spec.flat ?? 1);
    if (this.kind === "torus") return this.spec.tube * 2;
    return small(this);
  } });

  const nameOf = (p) => {
    const l = [];
    for (let q = p; q; q = q.parent) {
      const top = q === K.home?.top;
      if (top ? !q.husk || q === p : q.name !== "pair" && !q.husk) l.unshift(top ? "@" : q.key === undefined ? q.name : q.name.replace(/[.#|]/g, "_") + "#" + q.key);
      if (top) return K.home.tag + l.join(".");
    }
    return l.join(".");
  };

  const draped = (p, id, f) => {
    const o = K.layOf(p);
    if (!o) return false;
    const who = K.say(p) + " fabric", b = p.extent, { to = [0, 1, 2].map((i) => +(b[i] === Math.max(...b))), ...more } = o, d = Array.isArray(to) ? to : K.WORDS[to];
    if (!d) throw new Error(who + ": cut to must specify a direction like \"front\", \"up\" or [x, y, z]");
    const got = K.tellOff("uv.drape", { id, ...more, to: f ? Fr.dir(f, d) : d });
    if (got.closed) engine.call("__warn", who + ": this surface closes on itself and cannot be flattened without distorting the weave. Split it into panels or use grain: \"along\"");
    else if (got.pull > 0.12) engine.call("__warn", who + ": strong curvature distorts the weave by up to " + Math.round(got.pull * 100) + "%. Split into panels for a more even weave");
    return true;
  };
  const dotted = (id, mat) => {
    if (!K.speckled(mat) || !call("uv.facet", { id, from: [API.rand(K.turnCount * 31 + 7), API.rand(K.turnCount * 57 + 3)] }).bent) return false;
    K.turnCount++;
    return true;
  };
  const boxed = (p, id, mat, done) => {
    if (K.pictured(mat)) return call("uv.picture", { id });
    if (!K.grained(mat) || draped(p, id) || dotted(id, mat)) return;
    const b = p.extent, way = p.opts.grain, long = (way ? (Array.isArray(way) ? way : K.WORDS[way]).map(Math.abs) : b).reduce((m, x, i, l) => (x > l[m] ? i : m), 0), n = K.turnCount++, along = K.runs(mat) ?? b[1] <= Math.min(b[0], b[2]);
    call("uv.box", { id, into: "uv", grain: !way && (done && !K.runs(mat) || !along || Math.max(...b) < 1.15 * Math.min(...b)) ? undefined : ["x", "y", "z"][long], from: [API.rand(n * 31 + 7), API.rand(n * 57 + 3)] });
  };
  const form = (p, id, s = {}, parts = K.parts(p, p.world()), bare, pose) => {
    const mat = bare ? undefined : K.matOf(K.core(p));
    const plan = [["sculpt.form", { id, mat, parts, blend: s.blend, size: cellOf(p, s), relax: s.relax, crease: s.crease }]];
    if (K.detail > 1) plan.push(["clean.simplify", { id, ratio: 0.001, max_error: K.slackOf(p) / 2 }]);
    if (parts.some((q) => q.kind === "mesh" || q.mat !== undefined && q.mat !== mat)) {
      bypass(p, id, mat, pose, "composite-form", bare);
      for (const [name, args] of plan) call(name, args);
    } else {
      plan[0][1].parts = parts.map(({ mat, ...q }) => q);
      bake(p, id, mat, pose, plan, bare);
    }
    if (!bare) boxed(p, id, mat, true);
  };

  const thin = (p) => p.own && (p.redo?.[0] === "mesh.plane" || p.redo?.[2]);
  const shape = (p, id, bare) => {
    if (!bare && !K.feeling) K.ends(p).filter(thin).forEach((q) => call("mat.set", { name: K.matOf(q), two_sided: true }));
    if (organic(p)) {
      const f = p.world(), was = Object.getOwnPropertyDescriptor(p, "world");
      p.world = () => Fr.ID;
      try {
        form(p, id, {}, undefined, bare, f);
      } finally {
        if (was) Object.defineProperty(p, "world", was);
        else delete p.world;
      }
      return call("mesh.move", { id, ...Fr.placed(f) });
    }
    if (p.kind === "csg") {
      K.weave(p, id);
      if (!bare && K.grained(K.matOf(p))) draped(p, id, p.world());
      return;
    }
    const mat = bare ? undefined : K.matOf(p);
    const s = { mat }, f = p.world();
    if (p.kind === "mesh") {
      if (p.own) {
        if (p.redo) {
          const [make, { cut, ...args }] = p.redo;
          if (cut === undefined && ["mesh.raw", "mesh.sweep", "mesh.loft", "mesh.plane"].includes(make)) {
            bake(p, id, mat, f, [[make, { ...args, id, mat }]], bare, Fr.placed(f, p.stretch));
          } else {
            bypass(p, id, mat, f, "special-mesh", bare);
            call(make, { id, mat, ...args, cut: K.cutOf(p, mat), ...Fr.placed(f, p.stretch) });
          }
          if (!bare && K.grained(mat) && !draped(p, id, f) && (args.uv || !dotted(id, mat))) {
            const along = p.opts.grain === "along", path = ["mesh.loft", "mesh.sweep"].includes(make);
            if (along && !path && !args.uv) throw new Error(K.say(p) + " cannot use grain: \"along\". Use loft or tube with section. For a custom solid, supply uv in meters to follow the UV layout");
            if (args.uv || along) call("uv.fit", { id, plain: args.uv ? true : undefined });
            else call("uv.box", { id, into: "uv" });
          }
          if (!bare && !args.uv && K.pictured(mat)) call("uv.picture", { id });
          return;
        }
        bypass(p, id, mat, f, "source-mesh", bare);
        call("mesh.copy", { from: p.spec.id, id, ...Fr.placed(f, p.stretch) });
        if (!bare && p.opts.mat !== undefined) call("mat.assign", { id, mat, sel: {} });
        return;
      }
      bypass(p, id, mat, f, "external-mesh", bare);
      if (p.stretch.some((k) => k !== 1) || f !== Fr.ID && (V.len(f.t) > 0 || f.s !== 1 || f.flip || p.how)) call("mesh.move", { id: p.spec.id, ...Fr.placed(f, p.stretch) });
      if (!bare && p.opts.mat !== undefined) call("mat.assign", { id: p.spec.id, mat, sel: {} });
      return;
    }
    const plan = [], add = (n, a) => plan.push([n, a]);
    CRISP[p.kind](p, id, s, add);
    if (p.stretch.some((k) => k !== 1)) add("mesh.move", { id, scale: p.stretch });
    if (["box", "cylinder"].includes(p.kind) || p.kind === "lathe" && !p.opts.curve) add("mesh.even", { id, crease: p.opts.crease ?? { cylinder: p.opts.segs <= 16 ? 20 : 50, lathe: 35 }[p.kind] ?? 32 });
    bake(p, id, mat, f, plan, bare);
    const round = !bare && K.fitted(mat) && { lathe: [1, 1], cylinder: [1, 1], limb: [1, 1], ball: p.spec.r && [2 * Math.PI * p.spec.r[0], Math.PI * p.spec.r[1]], torus: [2 * Math.PI * p.spec.r, 2 * Math.PI * p.spec.tube] }[p.kind];
    if (round && K.grained(mat) && !K.layOf(p) && !(p.kind !== "cylinder" && dotted(id, mat))) {
      const turned = ["lathe", "cylinder"].includes(p.kind), rim = turned && 2 * Math.PI * p.sup([1, 0, 0]), high = !turned || p.kind === "cylinder" ? p.spec.h : p.spec.profile.reduce((s, q, i, l) => s + (i ? Math.hypot(q[0] - l[i - 1][0], q[1] - l[i - 1][1]) : 0), 0);
      call("uv.fit", { id, span: round, caps: turned || undefined, cross: turned && K.runs(mat) && rim > high || undefined, from: API.rand(K.turnCount++ * 57 + 3) });
    } else if (!bare) boxed(p, id, mat);
    call("mesh.move", { id, ...Fr.placed(f) });
  };
  const one = (p, id, bare) => {
    try {
      shape(p, id, bare);
    } catch (e) {
      if (!(e.cause instanceof EngineError)) throw e;
      throw new Error(K.say(p) + " could not be built: " + e.cause.detail, { cause: e.cause });
    }
  };
  K.turnCount = 1;

  const build = (p) => {
    if (p.ids) return p.ids;
    if (p.kind === "group") p.ids = p.kids.flatMap(build);
    else {
      const id = p.kind === "mesh" && !p.own ? p.spec.id : K.unique(nameOf(p));
      p.world();
      one(p, id);
      K.spotted(p, id);
      p.ids = [id];
      p.refs = [[id, "", 0, 0]];
    }
    return p.ids;
  };

  const apart = engine.call("__asked", null).apart === true;
  const twins = (list) => {
    if (apart) return;
    const by = new Map(), mover = K.movers();
    for (const p of list) {
      if (p.kind === "mesh" || p.kids.length && p.kind !== "csg" || p.ids || p.opts.over || K.moves(p) || K.footed(p) || K.hewn(p)) continue;
      const f = p.world();
      const t = p.kids.length ? K.tell(p) : null;
      if (t?.objs.length) continue;
      const key = toArgs([p.kind, t ? t.desc : p.spec, p.stretch, p.soft, K.slackOf(p), K.layOf(p), { ...p.opts, mat: K.matOf(p) }, p.path && !p.pinned ? p.path() : p.pinned ? p.name + K.turnCount++ : 0, nameOf(p.twin ?? p), organic(p) ? f.s : 0, mover(p)]);
      by.set(key, [...(by.get(key) ?? []), p]);
    }
    for (const l of by.values()) {
      if (l.length < 6 && !(l.length > 1 && l.some((p) => p.twin))) continue;
      const proto = K.unique("_one_" + l[0].name), id = K.unique(nameOf(l[0]));
      const keep = l[0].world;
      l[0].world = () => Fr.ID;
      const was = K.batch;
      K.batch = l;
      try {
        one(l[0], proto);
      } finally {
        l[0].world = keep;
        K.batch = was;
      }
      call("mesh.place", { from: proto, id, list: l.map((p) => Fr.placed(p.world())) });
      call("mesh.delete", { ids: proto });
      l.forEach((p, i) => { p.ids = [id]; p.shared = true; p.refs = [[id, "", 0, i]]; });
    }
  };

  K.hands = { build, twins, nameOf, one, form };
  const late = [];
  const dress = () => {
    const l = late.splice(0);
    if (!l.length) return;
    K.finish(l.flatMap((x) => x.roots).filter((p) => !p.hidden), l.flatMap((x) => x.singles));
    K.clear();
    const asked = engine.call("__asked", null);
    if (K.worn.size && !asked.plain && !asked.world) (engine.call("stage.wear", { worn: [...K.worn].map(([mat, w]) => ({ mat, ...w })), eyes: K.eyes(), fine: K.fine }).told ?? []).forEach((t) => engine.call("__warn", t));
  };
  K.flush = (bare = K.testing) => {
    const was = K.tracing;
    try {
      K.tracing = !K.testing;
      if (K.tracing) K.indexPaths(K.roots());
      flush();
      if (!bare) dress();
    } finally {
      K.tracing = was;
    }
  };
  const flush = () => {
    const roots = K.roots().filter((p) => !p.ids);
    K.ready(roots);
    if (!roots.length) return;
    K.crowded = roots.length > 9;
    const singles = K.wholes(roots);
    twins(roots.flatMap(function down(p) {
      return p.ids ? [] : p.kind === "group" ? p.kids.flatMap(down) : [p];
    }));
    roots.forEach((p) => build(p));
    K.saw();
    const up = (p) => {
      let q = p;
      while (q && !q.ids) q = q.parent;
      return q?.ids ?? [];
    };
    const mine = K.all.filter((p) => p.own && !K.sealed(p) && !p.redo), done = (p) => up(p).length > 0 || K.under(p)?.standin;
    const own = [...new Set(mine.filter((p) => done(p) && !p.gone && !mine.some((q) => !done(q) && q.spec === p.spec)).map((p) => p.spec.id))];
    K.clear(own);
    K.sweepUp();
    mine.forEach((p) => { if (done(p)) p.gone = true; });
    K.loaded.clear();
    engine.call("stage.names", { list: K.names() });
    const open = K.all.filter((p) => !K.under(p) && K.label(p)), shut = open.filter((p) => p.whole && K.sealed(p)), head = (p, l) => l.map((n) => K.label(p) + "." + n);
    for (const p of open) if (p.wires && !K.sealed(p)) K.links.push(...p.wires.splice(0));
    const pairs = [...K.links.splice(0).map((l) => l.map(K.label)).filter(([a, b]) => a && b && a !== b), ...shut.flatMap((p) => p.seal.links.map((l) => head(p, l)))];
    const marked = (k) => [...open.filter((p) => p[k]).map(K.label).filter(Boolean), ...shut.flatMap((p) => head(p, p.seal[k + "s"]))];
    engine.call("stage.links", { pairs, float: marked("afloat"), scans: open.filter((p) => p.scan).flatMap(up), through: marked("through"), crews: marked("crew"), zones: [...open.filter((p) => !(p.whole && K.sealed(p)) && p.zones).flatMap((p) => p.zones.map((z) => K.zoned(p.world(), z, K.label(p)))), ...shut.flatMap((p) => (p.seal.zones ?? []).map((z) => K.zoned(p.world(), z, [K.label(p), z.who].filter(Boolean).join("."))))] });
    if (!K.testing) late.push({ roots, singles });
    K.clear();
  };
  Piece.prototype.build = function () {
    const was = K.tracing;
    try {
      if (!this.ids && !was && !K.testing) {
        K.tracing = true;
        K.indexPaths(K.roots());
      }
      const ids = build(this);
      return ids.length === 1 ? ids[0] : ids;
    } finally {
      K.tracing = was;
    }
  };

  const FLUSH = /^(film\.(?!sky)|view|file|stage|print|clean|ref|bake\.grime)\b/;
  const swap = (v) => (v instanceof Piece ? v.build() : Array.isArray(v) ? v.flatMap((x) => (x instanceof Piece ? K.flat(x.build()) : [swap(x)])) : v && K.record(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, swap(x)])) : v);
  K.before = (name, args) => {
    if (/^(light\.|film\.sky|render\.set)/.test(name)) K.lit = K.lamped = true;
    if (name === "film.sky") K.photo = null;
    if (K.quiet) return args;
    if (name === "file.save" && args?.live !== undefined) K.live = args.live, args = Object.fromEntries(Object.entries({ ...(args.live ? { bake: false } : {}), ...args }).filter(([k]) => k !== "live"));
    for (const w of K.watching) w.bad = true;
    if (typeof args?.id === "string") K.sites.set(args.id, new Error());
    if (name === "file.load" && args.id) K.files.add(args.id);
    if (!FLUSH.test(name)) K.ready(null, args);
    K.quiet = true;
    try {
      const a = swap(args);
      if (FLUSH.test(name)) K.flush(/^stage\b/.test(name));
      if (/^(film|view|print|clean|file\.save|bake\.grime)\b/.test(name)) K.season();
      return a;
    } finally {
      K.quiet = false;
    }
  };
  K.end = () => {
    const edits = engine.call("__unit", { op: "edits" });
    if (edits !== null) K.editScene(typeof edits === "string" ? JSON.parse(edits) : edits);
    K.tellNeeds();
    K.glance(() => K.outsized());
    K.quiet = true;
    K.flush();
    if (engine.call("__out", null) || engine.call("__asked", null).render === false) K.season();
    K.sweepUp();
    K.tidy();
    K.sweepUp();
    if (!engine.call("__bare", null)) K.record0();
    K.clear();
    K.film();
    if (K.waiting() && K.tried === undefined) API.settle();
    K.quiet = true;
    K.develop();
    K.quiet = false;
    K.over = true;
    K.stow();
    K.leftover();
  };
})();

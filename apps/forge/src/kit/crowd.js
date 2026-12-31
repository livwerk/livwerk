"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1);
  const waiting = [], molds = new Set();
  const SAME = ["count", "gap", "scale", "turn", "lean", "sink", "follow", "slope", "height", "clear", "clump", "loose", "skip", "eye", "seed", "at"];
  const KEYS = [...SAME, "on", "area", "along", "side", "grid", "avoid", "map", "vary"];
  const GRID = ["on", "cols", "rows", "stagger", "margin", "size"];
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " 不认识 " + odd + ":有 " + l.join("、"));
  };
  class Crowd {
    constructor(name) {
      this.name = name;
      this.ids = [];
    }
    toString() {
      return this.name;
    }
  }
  const every = (p) => (K.sealed(p) ? [p] : [p, ...p.kids.flatMap(every)]);
  const spot = (q, who) => {
    if (Array.isArray(q) && q.length === 3 && q.every(Number.isFinite)) return { at: q };
    if (!q || typeof q !== "object" || q instanceof Piece) throw new Error(who + " 的位置清单里每一项写 [x, y, z]、{ at, spin, scale, lean } 或 { point, normal }");
    const at = q.at ?? q.point, up = V.norm(q.normal ?? Y), odd = Object.keys(q).find((k) => !["at", "point", "normal", "spin", "scale", "lean", "kind", "who", "distance"].includes(k));
    if (!at || odd) throw new Error(who + " 的位置清单" + (odd ? "不认识 " + odd : "里有一项没写 at") + ":每一项写 [x, y, z]、{ at, spin, scale, lean } 或 { point, normal }");
    let m = Fr.basis(up, Z);
    if (q.spin) m = Fr.basis(up, V.turn(m[2], up, q.spin));
    for (const [, d, deg] of K.wordsOf(q.lean, who + " 的 lean")) {
      const k = V.norm(V.cross(up, Fr.app(m, d)));
      m = m.map((c) => V.turn(c, k, deg));
    }
    return { at, rot: Fr.euler(m), scale: q.scale, kind: q.kind };
  };

  const sorts = (who, kinds, o) => {
    const l = typeof kinds === "function" ? Array.from({ length: o.vary ?? 4 }, (_, k) => kinds(k)) : [].concat(kinds instanceof Piece || typeof kinds === "string" ? [kinds] : kinds);
    if (!l.length) throw new Error(who + " 要给至少一种东西:crowd(\"林子\", [松, 桦], { … })");
    const names = new Map();
    return l.map((x) => {
      const [one, part] = Array.isArray(x) && x.length === 2 && typeof x[1] === "number" ? x : [x, 1];
      if (!(one instanceof Piece) && typeof one !== "string") throw new Error(who + " 的每一种写零件、物体名,或 [零件, 占几份]" + (one === undefined ? ":函数没有把零件交回来,花括号里要写 return" : ""));
      if (one instanceof Piece) {
        if (one.parent) throw new Error(who + ":" + K.say(one) + " 已经在 " + K.say(one.parent) + " 里了");
        if (one.how && !one.shell) throw new Error(who + ":" + K.say(one) + " 是样板,不要自己摆位置;原点贴地、正面朝前造好就行");
        one.hidden = true;
      }
      const name = String(one), n = (names.get(name) ?? 0) + 1;
      names.set(name, n);
      return { one, part, name: n > 1 ? name + n : name };
    });
  };

  const built = (x) => {
    if (typeof x === "string") return [x];
    if (x instanceof Crowd) return x.ids;
    if (x instanceof Spot) return built(x.piece);
    if (x?.ids) return x.ids;
    K.ready([x]);
    if (x.unit) {
      const was = x.hidden;
      x.hidden = false;
      K.wholes([x]);
      x.hidden = was;
      if (x.ids) return x.ids;
    }
    return [].concat(x.build());
  };
  const mold = (p) => {
    if (typeof p === "string") {
      molds.add(p);
      return [p];
    }
    if (molds.has(p)) return p.ids;
    molds.add(p);
    const ids = built(p);
    K.facet?.(ids);
    if (K.shading !== false && !p.scan && !p.whole) K.shade({ ids, among: ids, slack: K.slackOf(p) });
    return ids;
  };
  const line = (x, who) => {
    if (x instanceof Piece) {
      const l = x.path?.() ?? x.redo?.[1].path, f = x.world();
      if (!l) throw new Error(who + " 的 along 要一根有走向的零件(tube、limb、ribbon)或一串点");
      return l.map((q) => Fr.point(f, q));
    }
    const pts = x.map((q) => (Array.isArray(q) ? (q.length === 2 ? [q[0], 0, q[1]] : q) : K.spot(q, "mid0").find(null).p));
    return pts.length > 2 ? K.curve(pts) : pts;
  };
  const banned = (l, who) => {
    const v = { ids: [], spots: [], ways: [] };
    for (const x of [].concat(typeof l?.[0] === "number" ? [l] : l ?? [])) {
      if (Array.isArray(x) && x.length === 3 && x.every((n) => typeof n === "number")) v.spots.push(x);
      else if (x?.path) v.ways.push({ path: line(x.path, who), width: x.width });
      else v.ids.push(...built(x));
    }
    return v;
  };
  const face = (x, g, who) => {
    const b = x instanceof Piece ? x.extent : null, s = K.spot(x, b && b[1] < Math.min(b[0], b[2]) ? "top" : "front"), a = s.find(null), p = s.piece, n = a.n, flat = n[1] > 0.7;
    if (!p) {
      if (!g.size) throw new Error(who + " 的 grid 没有靠着零件时要写 size: [宽, 高]");
      return { at: a.p, right: X, up: Z.map((v) => -v), normal: Y, size: g.size };
    }
    const f = p.world(), up = V.norm(V.flat(flat ? neg(a.m[2]) : Y, n)), right = V.norm(V.cross(up, n));
    const wide = (d) => { const q = Fr.dirBack(f, d); return [p.sup(q) * f.s, p.sup(V.mul(q, -1)) * f.s]; };
    const [r0, r1] = wide(right), [u0, u1] = wide(up), [m0, m1] = [].concat(g.margin ?? 0, g.margin ?? 0).slice(0, 2);
    const at = V.add(V.add(f.t, V.mul(right, (r0 - r1) / 2)), V.add(V.mul(up, (u0 - u1) / 2), V.mul(n, wide(n)[0])));
    const size = g.size ?? [r0 + r1 - 2 * m0, u0 + u1 - 2 * m1];
    if (Math.min(...size) <= 0) throw new Error(who + " 的 grid:" + K.say(p) + " 这一面只有 " + (r0 + r1).toFixed(2) + " × " + (u0 + u1).toFixed(2) + " 米,扣掉 margin 就没地方了");
    return { at, right, up, normal: n, size };
  };
  const shade = (fn, box) => {
    const n = 160, v = [];
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) v.push(API.clamp(Number(fn(API.lerp(box[0], box[2], i / (n - 1)), API.lerp(box[1], box[3], j / (n - 1)))) || 0, 0, 1));
    return { w: n, v };
  };

  const run = (c) => {
    const { name, list, o, who } = c, a = Object.fromEntries(SAME.filter((k) => o[k] !== undefined).map((k) => [k, o[k]]));
    const kinds = list.map((k) => ({ ids: mold(k.one), part: k.part, name: k.name }));
    if (Array.isArray(o.eye) === false && o.eye !== undefined) a.eye = K.spot(o.eye, "mid0").find(null).p;
    if (o.avoid) a.avoid = banned(o.avoid, who);
    const on = o.on === undefined || o.on === API.ground ? [] : [].concat(o.on), jobs = [];
    if (o.list) jobs.push({ ...a, list: o.list.map((q) => spot(q, who)) });
    else if (o.grid) {
      const g = o.grid;
      known(g, GRID, who + " 的 grid");
      for (const [i, x] of [].concat(g.on ?? [[0, 0, 0]]).entries()) jobs.push({ ...a, seed: (a.seed ?? 1) + i * 101, grid: { ...face(Array.isArray(x) || x instanceof Piece || x instanceof Spot ? x : g.on, g, who), cols: g.cols, rows: g.rows, stagger: g.stagger } });
    } else if (o.along) {
      const many = Array.isArray(o.along) && Array.isArray(o.along[0]) && Array.isArray(o.along[0][0]);
      for (const [i, x] of (many ? o.along : [o.along]).entries()) jobs.push({ ...a, on: on.flatMap(built), seed: (a.seed ?? 1) + i * 101, along: { path: line(x, who), side: o.side === undefined ? undefined : [].concat(o.side) } });
    } else {
      const side = on.find((x) => x instanceof Spot && !x.sky), ids = on.flatMap(built);
      if (typeof o.map === "function") {
        const flat = Array.isArray(o.area) && typeof o.area[0] === "number" ? [-o.area[0] / 2 + (o.at?.[0] ?? 0), -o.area[1] / 2 + (o.at?.[2] ?? 0), o.area[0] / 2 + (o.at?.[0] ?? 0), o.area[1] / 2 + (o.at?.[2] ?? 0)] : null;
        const l = ids.length ? engine.call("stage.list", {}).objects.filter((q) => ids.includes(q.id)) : [], m = (f, k) => f(...l.map((q) => q[f === Math.min ? "min" : "max"][k]));
        a.map = shade(o.map, l.length ? [m(Math.min, 0), m(Math.min, 2), m(Math.max, 0), m(Math.max, 2)] : flat ?? [-1, -1, 1, 1]);
      } else if (o.map) a.map = o.map;
      jobs.push({ ...a, on: ids, area: o.area, face: side ? side.find(null).n : undefined });
    }
    const sum = {};
    for (const [i, j] of jobs.entries()) {
      const r = API.forge.call("scatter.crowd", JSON.parse(JSON.stringify({ id: jobs.length > 1 ? name + "." + (i + 1) : name, kinds, ...j })));
      c.crowd.ids.push(...r.objects);
      for (const [k, n] of Object.entries(r.kinds)) sum[k] = (sum[k] ?? 0) + n;
      if (r.short) engine.call("__warn", who + ":" + r.short);
    }
    const n = Object.values(sum).reduce((x, y) => x + y, 0);
    c.crowd.count = n;
    engine.call("__echo", name + ":" + n + " 件" + (Object.keys(sum).length > 1 ? "(" + Object.entries(sum).map(([k, v]) => k + " " + v).join("、") + ")" : ""));
  };

  API.crowd = (name, kinds, o = {}) => {
    if (typeof name !== "string") return API.crowd("crowd", name, kinds);
    const who = "crowd “" + name + "”";
    if (Array.isArray(o)) o = { list: o };
    else known(o, KEYS, who);
    if ([o.list, o.grid, o.along, o.on ?? o.area].filter((x) => x !== undefined).length === 0) throw new Error(who + " 要写摆在哪:一串位置 [[x, y, z], …],或 on: 地面(铺满一片)、area: [宽, 深]、along: 路(沿一条线)或 grid: { on: 墙.front }(排格子)");
    const c = { name: K.unique(name), who, o, list: sorts(who, kinds, o), crowd: new Crowd(name), site: new Error() };
    waiting.push(c);
    K.crowds.add(c.crowd);
    return c.crowd;
  };
  K.crowds = new Set();
  K.landed = (x) => {
    const i = waiting.findIndex((c) => c.crowd === x), quiet = K.quiet;
    if (i >= 0) {
      K.quiet = true;
      try {
        run(waiting.splice(i, 1)[0]);
      } finally {
        K.quiet = quiet;
      }
    }
    return x.ids;
  };
  const flush = K.flush;
  K.flush = () => {
    flush();
    if (!waiting.length && !molds.size) return;
    for (const c of waiting.splice(0)) {
      try {
        run(c);
      } catch (e) {
        if (!e.sited) Object.assign(e, { sited: true, stack: e + c.site.stack.slice(c.site.stack.indexOf("\n")) });
        throw e;
      }
    }
    const gone = [];
    for (const p of molds) {
      if (typeof p === "string") gone.push(p);
      else {
        gone.push(...p.ids);
        every(p).forEach((q) => { q.ids = null; q.fixed = null; });
      }
    }
    molds.clear();
    engine.call("mesh.delete", { ids: [...new Set(gone)] });
    K.sweepUp();
  };
  const BED = ["area", "on", "front", "water", "sea", "avoid", "clear", "seed", "full", "north", "lat", "moist", "spray", "y", "cell", "path"];
  const LIKES = ["plant", "width", "height", "sun", "wet", "back", "salt", "slope", "herd", "share", "apart"];
  API.garden = (name, plants, o = {}) => {
    const who = "garden “" + name + "”", rings = (x) => (x === undefined ? [] : typeof x[0][0] === "number" ? [x] : x), grown = Object.entries(plants).filter(([, p]) => p.plant), quiet = K.quiet;
    known(o, BED, who);
    for (const [k, p] of Object.entries(plants)) known(p, LIKES, who + " 的 " + k);
    for (const [, p] of grown) if (p.plant instanceof Piece) p.plant.hidden = true;
    let r;
    K.quiet = true;
    try {
      K.flush();
      const { area, on, front, water, sea, avoid, ...more } = o, near = (x) => (x === undefined ? undefined : banned(x, who));
      r = engine.call("scatter.garden", JSON.parse(JSON.stringify({ ...more, areas: rings(area), on: [].concat(on ?? []).flatMap(built), front: rings(front), water: near(water), sea: near(sea), avoid: near(avoid), plants: Object.entries(plants).map(([k, { plant, ...p }]) => ({ name: k, ...p })) })));
    } finally {
      K.quiet = quiet;
    }
    const at = new Map(grown.map(([k], i) => [k, i]));
    if (grown.length) API.crowd(name, grown.map(([, p]) => p.plant), r.list.filter((q) => at.has(q.kind)).map((q) => ({ ...q, kind: at.get(q.kind) })));
    engine.call("__echo", name + ":" + Object.entries(r.kinds).map(([k, n]) => k + " " + n).join("、") + ",地 " + r.area + " 平方米,日照 " + r.sun + ",湿 " + r.wet + ",盐 " + r.salt);
    return r.list;
  };
})();

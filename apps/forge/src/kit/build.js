"use strict";
(() => {
  const { V, Piece } = K;
  const neg = (v) => V.mul(v, -1);
  const call = (n, a) => engine.call(n, a);
  const COMMON = ["mat", "round", "noise", "grow", "sym", "segs", "crease", "float", "through", "grain"];
  const lit = K.lit = (v) => {
    if (typeof v === "number") return String(+v.toFixed(6));
    if (Array.isArray(v)) return "[" + v.map(lit).join(", ") + "]";
    if (v && K.record(v)) return "{ " + Object.entries(v).filter(([, x]) => x !== undefined).map(([k, x]) => k + ": " + lit(x)).join(", ") + " }";
    return typeof v === "string" ? JSON.stringify(v) : "…";
  };
  const renamed = K.renamed = (title, name, ...args) => {
    throw new Error(title + " now uses named arguments. Use: " + title + "(" + [...(name ? [JSON.stringify(name)] : []), ...args.map(lit)].join(", ") + ")");
  };
  const known = (title, name, o, own) => {
    if (K.defs?.[title]) return;
    K.known(o, [...own, ...COMMON], title + (name ? " " + name : ""));
  };
  const positive = (v, who) => {
    if (typeof v === "number" && Number.isFinite(v) && v > 0) return v;
    throw new Error(who + " requires a positive number in meters, got " + lit(v));
  };
  const list = (title, own, read) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [x, o = {}] = args;
    if (x === undefined) throw new Error(title + " missing dimensions");
    const who = title + (name ? " " + name : ""), got = read(x, o, who, name);
    known(title, name, o, own);
    const p = new Piece(name ?? title, got.kind, got.spec, got.opts ?? o);
    if (got.path) K.pathOf(p, got.path);
    p.born = { title, name, args: [x, o], own };
    return p;
  };
  const named = (title, own, read) => (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : null, [x, o = {}] = args, who = title + (name ? " " + name : "");
    if (Array.isArray(x) || x?.r !== undefined || x?.h !== undefined) {
      const { r, h, ...more } = Array.isArray(x) ? o : x, [a, b] = Array.isArray(x) ? x : [];
      renamed(title, name, own.includes("tube") ? { radius: a ?? r, tube: b, ...more } : { radius: a ?? r, height: b ?? h, ...more });
    }
    if (!x || typeof x !== "object" || x instanceof Piece) throw new Error(who + " expects " + title + "(name, " + (own.includes("tube") ? "{ radius: 0.5, tube: 0.1 }" : "{ radius: 0.1, height: 0.5 }") + ")");
    known(title, name, x, own);
    const { kind, spec, path, opts } = read(x, who), p = new Piece(name ?? title, kind, spec, { ...x, ...opts });
    if (path) K.pathOf(p, path);
    p.born = { title, name, args: [x], own };
    return p;
  };
  Piece.prototype.set = function (o) {
    if (this.spec.chain) return this.kids[0].set(o), this;
    const m = this.born;
    if (!m) throw new Error(K.say(this) + " has no editable dimensions. Use set on ball, box, cyl, lathe, plate or limb parts");
    this.open("resize");
    const [x, more] = m.args, key = K.first[m.title];
    const { [key]: now, points, ...rest } = o, size = now ?? points, args = key ? [size ?? x, { ...more, ...rest }] : [{ ...x, ...o }];
    const q = API[m.title](this.name, ...args);
    K.all.splice(K.all.indexOf(q), 1);
    K.touch(this);
    Object.assign(this, { spec: q.spec, kind: q.kind, opts: { ...q.opts, ...(this.opts.mat && !o.mat ? { mat: this.opts.mat } : {}) }, path: q.path, pinned: q.pinned, born: q.born });
    return this;
  };

  const outline = (pts, who, mend) => {
    if (!Array.isArray(pts) || pts.length < 2) throw new Error(who + " expects points [[x, y], …]");
    if (pts.some((p) => Array.isArray(p) && p.length > 2)) mend(pts.map((p) => (Array.isArray(p) && p[2] ? { at: [p[0], p[1]], round: p[2] } : [p[0], p[1]])));
    return pts.map((p) => {
      const at = Array.isArray(p) ? p : p?.at;
      if (!Array.isArray(at) || at.length !== 2 || !at.every(Number.isFinite)) throw new Error(who + " expects [x, y] or { at: [x, y], round: 0.02 }, got " + lit(p));
      return p.round ? [at[0], at[1], p.round] : [at[0], at[1]];
    });
  };
  const turned = (pts, who) => {
    if (!Array.isArray(pts) || pts.length < 2) throw new Error(who + " expects points [{ radius: 0, height: 0 }, …]");
    return pts.map((x) => {
      const p = Array.isArray(x) && x.length === 2 ? { radius: x[0], height: x[1] } : x;
      if (!Number.isFinite(p?.radius) || !Number.isFinite(p?.height)) throw new Error(who + " expects [radius, height] or { radius: 0.2, height: 0.5, round: 0.01 }, got " + lit(p));
      return p.round ? [p.radius, p.height, p.round] : [p.radius, p.height];
    });
  };
  const soften = (pts, closed, who) => {
    if (!pts.some((p) => p.length > 2)) return pts;
    const n = pts.length, out = [];
    for (const [i, p] of pts.entries()) {
      const r = p[2] ?? 0, at = [p[0], p[1]];
      if (!(r > 0) || !closed && (i === 0 || i === n - 1)) {
        out.push(at);
        continue;
      }
      const go = (q) => { const d = [q[0] - at[0], q[1] - at[1]], l = Math.sqrt(d[0] * d[0] + d[1] * d[1]) || 1; return { d: [d[0] / l, d[1] / l], l }; };
      const a = go(pts[(i + n - 1) % n]), b = go(pts[(i + 1) % n]), half = API.acosd(API.clamp(a.d[0] * b.d[0] + a.d[1] * b.d[1], -1, 1)) / 2;
      if (half > 89.5) {
        out.push(at);
        continue;
      }
      const share = (q, l) => (q[2] > 0 ? l * r / (r + q[2]) : l);
      const t = r / API.tand(half), room = Math.min(share(pts[(i + n - 1) % n], a.l), share(pts[(i + 1) % n], b.l));
      if (t > room + 1e-9) throw new Error(who + " point " + (i + 1) + " [" + at.join(", ") + "] has rounding radius " + r + " too large for adjacent edges. Maximum: " + (room * API.tand(half)).toFixed(4));
      const h = r / API.sind(half), m = [a.d[0] + b.d[0], a.d[1] + b.d[1]], ml = Math.sqrt(m[0] * m[0] + m[1] * m[1]), c = [at[0] + m[0] / ml * h, at[1] + m[1] / ml * h];
      const from = API.atan2d(at[1] + a.d[1] * t - c[1], at[0] + a.d[0] * t - c[0]);
      let turn = API.atan2d(at[1] + b.d[1] * t - c[1], at[0] + b.d[0] * t - c[0]) - from;
      turn -= Math.round(turn / 360) * 360;
      const slack = K.loose ?? Math.max(0.0001, r * 0.0015), k = API.clamp(Math.ceil(Math.abs(turn) / (2 * API.acosd(1 - Math.min(0.5, slack / r)))), 1, 24);
      for (let j = 0; j <= k; j++) out.push([c[0] + r * API.cosd(from + turn * j / k), c[1] + r * API.sind(from + turn * j / k)]);
    }
    return out;
  };
  const uncrossed = (l, who) => {
    const n = l.length, side = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for (let i = 0; n < 300 && i < n; i++) for (let j = i + 2; j < n - (i ? 0 : 1); j++) {
      const [a, b, c, d] = [l[i], l[(i + 1) % n], l[j], l[(j + 1) % n]];
      if (side(a, b, c) * side(a, b, d) >= 0 || side(c, d, a) * side(c, d, b) >= 0) continue;
      const t = side(c, d, a) / (side(c, d, a) - side(c, d, b)), at = [0, 1].map((k) => +(a[k] + (b[k] - a[k]) * t).toFixed(4));
      engine.call("__warn", who + " has a self-intersecting outline at [" + at.join(", ") + "]. The edge from [" + a.map((x) => +x.toFixed(4)).join(", ") + "] crosses the edge from [" + c.map((x) => +x.toFixed(4)).join(", ") + "], causing reversed or missing faces");
      return l;
    }
    return l;
  };
  const ring = K.ring = (x, who) => (typeof x === "number" || Array.isArray(x) && x.length === 2 && x.every((v) => typeof v === "number") ? x : soften(outline(x, who, () => { throw new Error(who + " expects [x, y] points"); }), true, who));
  K.allowed = known;
  const swept = (name, x, o) => {
    const path = (Array.isArray(x) ? x : []).map((q) => q?.point ?? q);
    K.points(path, "tube " + (name ?? "") + " path");
    if (path.length < 2 || !path.every(Array.isArray)) throw new Error("A tube with section needs a path of [x, y, z] points. The section [[right, up], …] follows it. Set loop: true to close it");
    known("tube", name, o, ["section", "loop", "up", "radius", "scale", "twist", "to", "curve"]);
    const n = path.reduce((s, p, i) => V.add(s, V.cross(p, path[(i + 1) % path.length])), [0, 0, 0]), d = V.sub(path[1], path[0]);
    const flat = V.norm(n, Math.abs(d[1]) > 0.6 * V.len(d) ? [0, 0, 1] : [0, 1, 0]), k = [1, 2, 0].find((i) => Math.abs(flat[i]) > 0.3) ?? 1;
    const id = K.fresh("_tube"), p = new Piece(name ?? "tube", "mesh", { id }, o), up = o.up ?? (flat[k] < 0 ? neg(flat) : flat);
    if ([o.scale, o.twist, o.to, o.curve].some((x) => x !== undefined && x !== false) || !Array.isArray(Array.isArray(o.section?.[0]) ? o.section[0] : o.section?.[0]?.at)) {
      const soft = o.curve === false || path.length < 3 ? path : K.curve(o.loop ? [...path, path[0]] : path), run = o.loop && o.curve !== false ? soft.slice(0, -1) : soft;
      return Object.assign(p, { own: true, redo: ["mesh.loft", { path: run, section: ring(o.section, "tube section"), to: o.to === undefined ? undefined : ring(o.to, "tube to"), girth: o.scale, twist: o.twist, loop: o.loop, up, crease: o.crease }], asis: true });
    }
    const cut = outline(o.section, "tube section", (l) => renamed("tube", name, "path", { ...o, section: l }));
    const how = { path, section: soften(cut, true, "section"), loop: o.loop, up, miter: true, crease: o.crease ?? 35 };
    return Object.assign(p, { own: true, redo: ["mesh.sweep", how], asis: true });
  };
  const LONG = ["radius", "flat", "up", "curve", "sag", "over", "lift"];
  const told = new Set();
  const long = (title, own, usual, spec) => list(title, own, (x, o, who, name) => {
    const { r, w, t, ...more } = o, [size] = own;
    if (r !== undefined || w !== undefined || t !== undefined) renamed(title, name, "path", own.includes("width") ? { width: w, thick: t, ...more } : { radius: r, ...more });
    if (!Array.isArray(x)) throw new Error(who + " expects [[x, y, z], …] (part locations or surface hits also accepted)");
    if (o[size] === undefined && !told.has(who)) engine.call("__warn", told.add(who) && who + " has no " + size + ", so " + size + ": " + usual + " is used");
    const opts = { ...o };
    return { kind: "limb", path: x, opts, spec: spec({ ...o, [size]: o[size] ?? usual }, opts) };
  });
  K.files = new Set();
  const RAW = ["pos", "tris", "uv", "color", "crease", "nrm"];
  const raw = (name, x, o = {}) => {
    const odd = Object.keys(x).find((k) => !RAW.includes(k));
    if (odd || !x.pos || !x.tris) throw new Error("solid expects an object name or a mesh { pos: [[x, y, z], …], tris: [0, 1, 2, …], uv, color, crease, nrm }");
    if (Array.isArray(x.tris[0])) x = { ...x, tris: x.tris.flat() };
    if (x.color?.some((c) => typeof c === "string" || c.length === 3)) {
      const read = (c, i) => {
        const l = typeof c === "string" && /^#[0-9a-f]{6}$/i.test(c) ? [1, 3, 5].map((k) => (parseInt(c.slice(k, k + 2), 16) / 255) ** 2.2) : c;
        if (!Array.isArray(l) || !l.every((v) => v >= 0 && v <= 1)) throw new Error("solid color expects \"#c9a56a\" or [r, g, b] (0 … 1) per vertex. Vertex " + (i + 1) + " has " + lit(c));
        return [...l.map((v) => Math.round(v * 255)), 255];
      };
      x = { ...x, color: x.color.map(read) };
    }
    const id = K.fresh("_raw");
    const box = [Math.min, Math.max].map((f) => [0, 1, 2].map((k) => x.pos.reduce((m, p) => f(m, p[k]), x.pos[0][k])));
    return Object.assign(new Piece(name ?? "mesh", "mesh", { id, box }, o), { own: true, redo: ["mesh.raw", x], asis: true });
  };
  const whole = (...a) => {
    const p = list("solid", [], (x) => ({ kind: "mesh", spec: { id: String(x) } }))(...a);
    return K.files.has(p.spec.id) ? Object.assign(p, { scan: true }) : p;
  };
  const round = long("tube", LONG, 0.01, (o, opts) => {
    opts.crisp = true;
    return { r: o.radius };
  });
  const flat = (title) => list(title, ["depth", "holes"], (x, o, who, name) => {
    const { holes, ...more } = o, mend = (l) => renamed(title, name, l, { ...more, holes });
    const cuts = holes?.map((h) => outline(h, who + " hole", (l) => renamed(title, name, x, { ...more, holes: holes.map((q) => (q === h ? l : q)) })));
    return { kind: "extrude", spec: { outline: uncrossed(soften(outline(x, who, mend), true, who), who), depth: o.depth ?? 0.02, holes: cuts?.map((h) => soften(h, true, who + " hole")) } };
  });
  const plate = flat("plate"), slab = flat("slab");
  const post = (top) => (o, who) => ({ kind: "cylinder", spec: { r: positive(o.radius, who + " radius"), r_top: o.top ?? (top === undefined ? o.radius : top), h: positive(o.height, who + " height") } });
  const POST = ["radius", "height", "top"];
  Object.assign(API, {
    ball: list("ball", [], (x, o, who, name) => {
      if (x?.r !== undefined) renamed("ball", name, x.r);
      return { kind: "ball", spec: { r: K.vec(x, who) } };
    }),
    box: list("box", [], (x, o, who, name) => {
      if (x?.size !== undefined) renamed("box", name, x.size, { ...x, size: undefined });
      return { kind: "box", spec: { size: K.vec(x, who) } };
    }),
    cyl: named("cyl", POST, post()),
    cone: named("cone", POST, post(0)),
    rod: named("rod", POST, (o, who) => {
      const r = positive(o.radius, who + " radius"), h = positive(o.height, who + " height");
      return { kind: "limb", path: [[0, 0, 0], [0, h, 0]], opts: { crisp: true }, spec: { r: o.top !== undefined ? [r, o.top] : r } };
    }),
    torus: named("torus", ["radius", "tube"], (o, who) => ({ kind: "torus", spec: { r: positive(o.radius, who + " radius"), tube: positive(o.tube, who + " tube") } })),
    lathe: list("lathe", ["curve"], (x, o, who, name) => {
      const raw = turned(x, who);
      const done = o.curve ? K.turned(raw) : soften(raw, false, who);
      const rim = K.ringed(done) ? done : [[0, done[0][1]], ...done, [0, done[done.length - 1][1]]];
      const p = rim.reduce((s, a, i) => s + a[0] * rim[(i + 1) % rim.length][1] - rim[(i + 1) % rim.length][0] * a[1], 0) < 0 ? [...done].reverse() : done;
      if (K.ringed(p)) return { kind: "lathe", spec: { profile: p } };
      const [from, to] = [p[0], p[p.length - 1]], high = Math.max(...p.map((q) => q[1]));
      if (from[0] > 0 && to[0] > 0 && high - Math.max(from[1], to[1]) > (high - Math.min(...p.map((q) => q[1]))) * 0.05) engine.call("__warn", who + " has an open profile; the base was filled. Repeat the first point at the end for a hollow shape");
      return { kind: "lathe", spec: { profile: [...(from[0] > 0 ? [[0, from[1]]] : []), ...p, ...(to[0] > 0 ? [[0, to[1]]] : [])] } };
    }),
    plate,
    slab: (...args) => slab(...args).lay("front"),
    limb: long("limb", LONG, 0.05, (o) => ({ r: o.radius, flat: o.flat, up: o.up })),
    tube: (...args) => {
      const [name, x, o] = typeof args[0] === "string" ? args : [null, ...args];
      return o?.section ? swept(name, x, o) : round(...args);
    },
    ribbon: long("ribbon", ["width", "thick", "side", "up", "curve", "sag", "over", "lift"], 0.03, (o, opts) => {
      const w = [].concat(o.width), t = o.thick ?? 0.003;
      Object.assign(opts, { crisp: true, strip: true });
      return { r: w.map((v) => v / 2), flat: Math.min(1, t / Math.max(...w)), up: o.up, side: o.side };
    }),
    solid: (a, b, c) => (typeof a === "object" ? raw(null, a, b) : b?.pos ? raw(a, b, c) : typeof b === "string" ? whole(a, b, c) : whole(a, a, b)),
  });
  API.words = (name, str, o = {}) => {
    const id = K.fresh("_" + name);
    const how = { text: str, size: o.size ?? 0.1, depth: o.depth ?? 0.02, font: o.font, align: "center", steps: K.detail > 1 ? Math.max(2, Math.round(6 / Math.sqrt(K.detail))) : undefined };
    return Object.assign(new Piece(name, "mesh", { id }, o), { own: true, redo: ["mesh.text", how] });
  };
})();

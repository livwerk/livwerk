"use strict";
(() => {
  const { V, Fr, Piece } = K, { define, lin } = K.stocks;
  const core = (p) => (p.kind === "csg" && p.kids.length ? core(p.kids[0]) : p), whole = (p) => (p.kind === "group" ? p.kids.flatMap(whole) : [p]);
  const SPUN = ["lathe", "cylinder", "torus", "ball"], SIDE = { w: 0, h: 1, d: 2 };
  const course = (p, grain) => {
    const q = core(p), f = q.world(), run = q.redo?.[1].path ?? (q.path && !q.pinned ? q.path() : null), size = q.extent;
    if (grain !== undefined && grain !== "around" && !(grain in SIDE)) throw new Error(K.say(p) + " grain must be \"around\" (local vertical axis) or \"w\", \"h\", \"d\" (width, height, depth)");
    if (grain === "around" || grain === undefined && SPUN.includes(q.kind)) return { way: "around", at: Fr.point(f, [0, 0, 0]), axis: Fr.dir(f, [0, 1, 0]) };
    if (grain === undefined && run) return { way: "path", path: run.map((x) => Fr.point(f, x)), loop: !!q.redo?.[1].loop };
    const k = grain === undefined ? size.indexOf(Math.max(...size)) : SIDE[grain];
    return { way: "run", at: Fr.point(f, q.mid), axis: Fr.dir(f, [0, 1, 2].map((i) => +(i === k))) };
  };
  define("metal", {
    own: ["color", "patina", "feed", "line", "seed"],
    base: { color: "#b9b6b0", patina: "#3a2a1c", feed: 0.12, line: 0.09, seed: 1 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { polish = 0.5, turned = 0, brush = 0, tarnish = 0, coat = 0 } = c.finish, id = "metal_" + K.short(JSON.stringify([key, c.finish]));
      const set = { "surf.rough": +(0.045 + 0.5 * (1 - polish) ** 1.6).toFixed(3), "surf.metal": 1, "surf.aniso": +(0.8 * Math.max(turned, brush)).toFixed(3), "surf.cavity": 0.001, "spec.strength": 1, ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.06 } : {}) };
      API.forge.call("mat.set", { name: id, color: s.color, set });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 3, "stock.tool": [turned, s.feed / 1000, brush], "stock.line": s.line / 1000, "stock.oxide": lin(s.patina), "stock.tarnish": tarnish } });
      return id;
    },
    saw(c, ids, p) {
      const list = whole(p).filter((q) => q.ids?.length);
      for (const q of p.kind === "group" ? list : [p]) for (const id of [q.ids].flat()) API.forge.call("stock.grain", { id, only: [c.mat], ...course(q, c.how.grain) });
    },
  });

  const OWN = ["thick", "lift", "rim", "cell", "step", "curve"];
  const at = (f, usual) => (typeof f === "function" ? f : () => f ?? usual);
  API.press = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "press", [line, o = {}] = args, who = "press " + name;
    if (!Array.isArray(line) || line.length < 3) throw new Error(who + " needs a planar outline [[right, front], …] in meters. Set thick and lift to numbers or (x, z, distanceFromEdge) => meters");
    K.allowed("press", name, o, OWN);
    const { thick, lift, rim, cell, step, curve, ...more } = o, T = at(thick, 0.002), L = at(lift, 0);
    const l = curve ? K.curve([...line, line[0]].map(([x, z]) => [x, 0, z])).slice(0, -1).map(([x, , z]) => [x, z]) : K.ring(line, who);
    const wide = [0, 1].map((k) => Math.max(...l.map((p) => p[k])) - Math.min(...l.map((p) => p[k]))), size = cell ?? Math.max(...wide) / 110, edge = rim ?? Math.min(...wide) * 0.04;
    const { pts, tris, rim: n } = API.forge.call("press.plan", { line: l, cell: size, step: step ?? size, rim: edge }), m = pts.length, pos = [], low = (i) => (i < n ? i : i + m - n);
    const swell = (x, z, d) => T(x, z, d) * 0.5 * (d < edge ? Math.sqrt(Math.max(0, 1 - (1 - Math.max(0, d) / edge) ** 2)) : 1), H = Math.min(2e-5, edge * 0.05), nrm = [];
    const steep = (F, x, z, d, gx, gz) => [(F(x + H, z, d + H * gx) - F(x - H, z, d - H * gx)) / (2 * H), (F(x, z + H, d + H * gz) - F(x, z - H, d - H * gz)) / (2 * H)];
    const half = pts.map(([x, z, d]) => {
      const t = T(x, z, d), y = L(x, z, d);
      if (!(t > 0) || !Number.isFinite(y)) throw new Error(who + " at [" + x.toFixed(4) + ", " + z.toFixed(4) + "] has thickness " + t + " and lift " + y + ". Thickness must be positive");
      return [y, swell(x, z, d)];
    });
    for (const [i, [x, z]] of pts.entries()) pos.push([x, half[i][0] + half[i][1], z]);
    for (let i = n; i < m; i++) pos.push([pts[i][0], half[i][0] - half[i][1], pts[i][1]]);
    for (const [i, [x, z, d, gx, gz]] of pts.entries()) {
      if (i < n) { nrm[i] = [-gx, 0, -gz]; continue; }
      const [a, b] = steep(L, x, z, d, gx, gz), [p, q] = steep(swell, x, z, d, gx, gz);
      nrm[i] = V.norm([-a - p, 1, -b - q]);
      nrm[i + m - n] = V.norm([a - p, -1, b - q]);
    }
    return API.solid(name, { pos, nrm: Array.from({ length: 2 * m - n }, (_, i) => nrm[i]), tris: tris.flatMap(([a, b, c]) => [a, c, b, low(a), low(b), low(c)]) }, more);
  };

  define("rind", {
    own: ["color", "green", "flesh", "depth", "pore", "pores", "pit", "tone", "streak", "scar"],
    base: { color: "#e07a1c", green: "#8a9a2a", flesh: "#ffb070", depth: 3, pore: 1, pores: 1, pit: 0, tone: 0, streak: 0, scar: 0.2 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { polish = 0.4, ripe = 0.8, bloom = 0 } = c.finish, id = "rind_" + K.short(JSON.stringify([key, c.finish])), glow = lin(s.flesh), top = Math.max(...glow);
      const set = { "surf.rough": +(0.66 - 0.4 * polish).toFixed(3), "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": 1, "surf.coat": +(0.55 * polish).toFixed(3), "surf.coat_rough": +(0.34 - 0.22 * polish).toFixed(3), "surf.trans": +Math.min(1, s.depth / 10).toFixed(3) };
      API.forge.call("mat.set", { name: id, color: s.color, set });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 4, "stock.tool": [ripe, s.streak, bloom], "stock.oxide": lin(s.green), "stock.pore": [s.tone, s.pore / 1000, s.pit / 1000], "stock.fibre": s.pores, "stock.tarnish": s.scar, "surf.trans_color": glow.map((x) => x / top) } });
      return id;
    },
    saw: () => {},
  });

  const FRUIT = ["lobes", "uneven", "segs", "seed", "sun", "many", "crease"];
  API.fruit = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "fruit", [line, o = {}] = args, who = "fruit " + name;
    if (!Array.isArray(line) || line.length < 3 || line.some((p) => !(p.length === 2 && p[0] >= 0))) throw new Error(who + " needs a radius profile from blossom end to stem [[radius, height], …] in meters");
    K.allowed("fruit", name, o, FRUIT);
    const { lobes = 0, uneven = 0.02, segs = 40, seed = 1, sun = 0, many, crease = 80, ...more } = o, n = line.length, far = [0];
    for (let i = 1; i < n; i++) far.push(far[i - 1] + Math.hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]));
    const pos = [], tris = [], uv = [], wide = Math.max(...line.map((p) => p[0]));
    for (const [nth, one] of (many ?? [{}]).entries()) {
      const { at = [0, 0, 0], up = [0, 1, 0], size = 1, sun: face = sun } = one, y = V.norm(up), x = V.norm(V.cross(Math.abs(y[2]) > 0.9 ? [1, 0, 0] : [0, 0, 1], y)), z = V.cross(x, y), r0 = seed + nth * 17.31, dice = (k) => API.rand(r0 + k * 3.7);
      const swell = (a, v) => {
        const mid = API.sind(180 * v), k = lobes ? API.cosd(lobes * a + 360 * dice(1)) * (0.55 + 0.9 * dice(2 + Math.floor((((a * lobes) / 360 + dice(1)) % lobes + lobes) % lobes))) : 0;
        return 1 + uneven * ((lobes ? 0.5 * k * (1.1 - 0.5 * mid) : 0) + 0.7 * API.cosd(2 * a + 360 * dice(31)) * mid + 0.45 * API.cosd(3 * a + 360 * dice(32) + 90 * v) * mid + 0.5 * API.cosd(a + 360 * dice(33)) * (v - 0.4));
      }, base = [];
      for (let i = 0; i < n; i++) {
        const v = far[i] / far[n - 1], pole = line[i][0] < wide * 0.004;
        base.push(pos.length);
        for (let j = 0; j < (pole ? 1 : segs); j++) {
          const a = (360 * j) / segs, r = pole ? 0 : line[i][0] * swell(a, v) * size, h = line[i][1] * size, p = [r * API.sind(a), h, r * API.cosd(a)];
          pos.push([0, 1, 2].map((q) => at[q] + x[q] * p[0] + y[q] * p[1] + z[q] * p[2]));
          uv.push([nth + 0.01 + 0.98 * v, pole ? 0.5 : 0.5 + 0.5 * API.cosd(a - face)]);
        }
      }
      for (let i = 0; i + 1 < n; i++) for (let j = 0; j < segs; j++) {
        const lone = (q) => (q + 1 < n ? base[q + 1] : pos.length) - base[q] === 1, k = (j + 1) % segs, A = lone(i), B = lone(i + 1), a = base[i] + (A ? 0 : j), b = base[i] + (A ? 0 : k), c = base[i + 1] + (B ? 0 : j), d = base[i + 1] + (B ? 0 : k);
        if (!A) tris.push(a, b, c);
        if (!B) tris.push(A ? a : b, d, c);
      }
    }
    return API.solid(name, { pos, tris, uv, crease }, more);
  };
  const TOME = ["width", "height", "sheets", "paper", "board", "round", "square", "bands", "lift", "ribbon", "seed", "print", "cover", "pages", "band"];
  API.book = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "book", o = args[0] ?? {}, who = "book " + name;
    K.allowed("book", name, o, TOME);
    const { width = 0.15, height = 0.22, sheets = 160, paper = 0.11, board = 2.4, round = 0.5, square = 3, bands = 0, lift = 0.4, ribbon, seed = 1, print = (u, v) => [u, v], cover, pages, band, ...more } = o;
    const mm = 0.001, b = board * mm, t = sheets * paper * mm, T = t + 2 * b, D = width, H = height, hard = board > 1, sq = hard ? square * mm : 0, dice = (k) => API.rand(seed * 7.13 + k * 3.7);
    if (!(t > 0.001) || T > D) throw new Error(who + " sheets × paper (mm) gives a thickness of " + (t * 1000).toFixed(1) + " mm, unrealistic for a book");
    const back = D / 2 - round * 0.24 * T, sag = D / 2 - back, path = [], n = 10;
    const side = (s) => { const l = [[s * T / 2, -D / 2, 0], [s * T / 2, -D / 4, 0], [s * T / 2, back - 0.012, 0]]; if (hard) l.push([s * T / 2, back - 0.0095, 0.15], [s * (T / 2 - 0.0009), back - 0.0072, 0.6], [s * (T / 2 - 0.0013), back - 0.0055, 1], [s * (T / 2 - 0.0009), back - 0.0036, 0.6], [s * T / 2, back - 0.0014, 0.15]); return l; };
    path.push(...side(1));
    for (let i = 0; i <= n; i++) { const a = 90 - (180 * i) / n; path.push([(T / 2) * API.sind(a), back + (sag + 1e-5) * API.cosd(a) ** (hard ? 1 : 0.5), 0, 1]); }
    path.push(...side(-1).reverse());
    const m = path.length, far = [0], dir = path.map((_, i) => { const p = path[Math.max(0, i - 1)], q = path[Math.min(m - 1, i + 1)], l = Math.hypot(q[0] - p[0], q[1] - p[1]); return [(q[1] - p[1]) / l, -(q[0] - p[0]) / l]; });
    for (let i = 1; i < m; i++) far.push(far[i - 1] + Math.hypot(path[i][0] - path[i - 1][0], path[i][1] - path[i - 1][1]));
    const r = Math.min(b * 0.45, 0.0009), skin = hard ? b : Math.max(b, 0.0002), ring = [];
    const rungs = [...new Set([0, 1, ...Array.from({ length: 7 }, (_, k) => k / 6), ...(bands ? Array.from({ length: bands }, (_, j) => [-1.6, -1.15, -0.85, -0.45, 0, 0.45, 0.85, 1.15, 1.6].map((q) => (j + 1) / (bands + 1) + (q * 0.0021) / H)).flat() : [])])].sort((p, q) => p - q);
    for (const k of rungs) ring.push([0, r + (H - 2 * r) * k, k]);
    ring.push([r * 0.3, H - r * 0.3, -1], [r, H, -1], [skin - r * 0.5, H, -1], [skin, H - r * 0.5, -1], [skin, r * 0.5, -1], [skin - r * 0.5, 0, -1], [r, 0, -1], [r * 0.3, r * 0.3, -1]);
    const pos = [], uv = [], tris = [], w = ring.length, edge = (i) => far[i] / far[m - 1], from = edge(path.findIndex((p) => p[3])), to = 1 - from;
    for (let i = 0; i < m; i++) for (const [deep, y, k] of ring) {
      const ridge = bands && path[i][3] && k >= 0 ? 0.0021 * Math.max(...Array.from({ length: bands }, (_, j) => Math.exp(-((((k - (j + 1) / (bands + 1)) * H) / 0.0021) ** 4)))) * Math.max(0, 1 - Math.abs(path[i][0] / (T / 2)) ** 8) : 0;
      pos.push([path[i][0] + dir[i][0] * (ridge - deep), y, path[i][1] + dir[i][1] * (ridge - deep)]);
      uv.push(print(edge(i), y / H, [from, to]));
    }
    for (let i = 0; i + 1 < m; i++) for (let k = 0; k < w; k++) { const a = i * w + k, c = i * w + ((k + 1) % w); tris.push(a, c, a + w, c, c + w, a + w); }
    for (const [i, flip] of [[0, 0], [m - 1, 1]]) { const at = pos.length; pos.push([path[i][0] - dir[i][0] * skin / 2, H / 2, path[i][1]]); uv.push(print(edge(i), 0.5, [from, to])); for (let k = 0; k < w; k++) { const a = i * w + k, c = i * w + ((k + 1) % w); tris.push(...(flip ? [at, a, c] : [at, c, a])); } }
    const shell = API.solid(name + "壳", { pos, uv, tris, crease: 50 });
    if (cover) shell.look(cover);
    const cols = Math.max(8, Math.min(36, Math.round(t / 0.0008))), P = [], U = [], X = [], lo = sq, hi = H - sq, near = back - 0.0012, fore = -D / 2 + sq, puff = [], tone = [];
    for (let i = 0; i <= cols; i++) { const g = Math.floor((i * t) / cols / 0.0014); puff.push(lift * ((dice(g + 5) > 0.78 ? 0.0009 : 0.00022) * (dice(g + 40) - 0.35) + 0.00009 * (dice(i + 90) - 0.5))); tone.push(lift * 0.00016 * (dice(i + 200) - 0.5)); }
    for (let i = 0; i <= cols; i++) {
      const s = i / cols, x = (s - 0.5) * t * 0.999, k = 1 - (2 * s - 1) ** 2, z0 = fore + round * 0.13 * T * k + puff[i], z1 = near + round * 0.2 * T * k, q = tone[i];
      for (const [y, z] of [[lo - q, z1], [lo - q, z0 + 0.0002], [lo + 0.0002, z0], [H / 2, z0 + 0.4 * q], [hi - 0.0002, z0], [hi + q, z0 + 0.0002], [hi + q, (z0 + z1) / 2], [hi + q, z1]]) { P.push([x, y, z]); U.push([x, y + z]); }
    }
    for (let i = 0; i < cols; i++) for (let k = 0; k < 7; k++) { const a = i * 8 + k, c = a + 1; X.push(a, c, a + 8, c, c + 8, a + 8); }
    const block = API.solid(name + "页", { pos: P, uv: U, tris: X, crease: 50 });
    if (pages) block.look(pages);
    const list = [shell, block], arch = Array.from({ length: 8 }, (_, i) => { const s = i / 7, x = (s - 0.5) * t * 0.99; return [x, near + round * 0.2 * T * (1 - (2 * s - 1) ** 2) - 0.0006]; });
    if (hard) for (const y of [lo - 0.0002, hi + 0.0002]) { const e = API.tube(name + "堵头布" + (y > H / 2 ? "上" : "下"), arch.map(([x, z]) => [x, y, z]), { section: [0, 72, 144, 216, 288].map((a) => [0.00085 * API.cosd(a), 0.00085 * API.sind(a)]), curve: false }); if (band) e.look(band); list.push(e); }
    if (ribbon) { const x = 0.12 * t, at = [[x, hi, near - 0.004], [x + 0.0002, hi + 0.0006, 0], [x, hi - 0.002, fore - 0.0006], [x + 0.001, H * 0.5, fore - 0.0016], [x + 0.003, -0.0, fore - 0.003]]; const e = API.tube(name + "书签带", K.curve(at), { section: [[-0.0022, 0], [0.0022, 0], [0.0022, 0.0003], [-0.0022, 0.0003]], up: [0, 0, 1], curve: false }); e.look(ribbon); list.push(e); }
    return API.group(name, list, more);
  };
  define("crumb", {
    own: ["color", "crust", "hole", "holes", "fine", "flour", "vein", "veins", "depth", "seed"],
    base: { color: "#ead9b4", crust: "#8a4a1c", hole: 6, holes: 0.35, fine: 0.5, flour: 0, vein: "#39505a", veins: 0, depth: 3, seed: 1 },
    data: (s) => s,
    mat(c) {
      const { spec: s, key } = c.stock, { bake = 0.6, polish = 0.1 } = c.finish, id = "crumb_" + K.short(JSON.stringify([key, c.finish]));
      API.forge.call("mat.set", { name: id, color: s.color, set: { "surf.rough": +(0.9 - 0.55 * polish).toFixed(3), "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": 1, "surf.trans": +Math.min(1, s.depth / 10).toFixed(3), ...(polish > 0.3 ? { "surf.coat": +(0.5 * polish).toFixed(3), "surf.coat_rough": 0.3 } : {}) } });
      API.forge.call("stock.wear", { id, from: id, mean: lin(s.color), set: {}, more: { "stock.on": 5, "stock.tool": [bake, s.flour, s.holes], "stock.line": s.hole / 1000, "stock.oxide": lin(s.crust), "stock.pore": lin(s.vein), "stock.tarnish": s.veins, "stock.fibre": s.fine, "surf.trans_color": [1, 0.78, 0.5] } });
      return id;
    },
    saw: () => {},
  });

  const LOAF = ["width", "height", "length", "from", "to", "slashes", "uneven", "seed", "full", "segs", "foot"];
  API.loaf = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "loaf", o = args[0] ?? {};
    K.allowed("loaf", name, o, LOAF);
    const { width: wide = 0.18, height: tall = 0.09, length: long = 0.24, from = -0.5, to = 0.5, slashes = [], uneven = 0.04, seed = 1, full = 0.55, segs = 170, foot = 0.2, ...more } = o, dice = (k) => API.rand(seed * 9.1 + k * 3.3), a0 = from * long, a1 = to * long;
    const wave = (x, y, z) => { let s = 0; for (let k = 1; k <= 5; k++) s += (API.sind(x * 1900 * k + 360 * dice(k)) * API.cosd(z * 1700 * k + 360 * dice(k + 9)) + API.sind(y * 2300 * k + 360 * dice(k + 20)) * 0.6) / k; return s * 0.42; };
    const lines = slashes.map((s) => ({ ...s, at: K.curve(s.path.map(([x, z]) => [x, 0, z])).map(([x, , z]) => [x, z]) }));
    const groove = (x, z) => {
      let dig = 0, pale = 0, ear = 0;
      for (const { at, depth: deep = 0.008, width: open = 0.007 } of lines) {
        let best = 9, side = 1, run = 0;
        for (let i = 0; i + 1 < at.length; i++) { const p = at[i], q = at[i + 1], dx = q[0] - p[0], dz = q[1] - p[1], k = Math.max(0, Math.min(1, ((x - p[0]) * dx + (z - p[1]) * dz) / (dx * dx + dz * dz))), ex = x - p[0] - dx * k, ez = z - p[1] - dz * k, d = Math.hypot(ex, ez); if (d < best) { best = d; side = Math.sign(dx * ez - dz * ex) || 1; run = (i + k) / (at.length - 1); } }
        const live = Math.min(1, 6 * run, 6 * (1 - run)), w = open * (0.35 + 0.65 * API.sind(180 * run)), g = Math.exp(-((best / w) ** 2)) * live, e = side > 0 ? Math.exp(-(((best - 1.35 * w) / (0.5 * w)) ** 2)) * live : 0.3 * Math.exp(-(((best - 1.4 * w) / (0.6 * w)) ** 2)) * live;
        dig += deep * g - 0.42 * deep * e; pale = Math.max(pale, g); ear = Math.max(ear, e);
      }
      return [dig, pale, ear];
    };
    const outline = (x) => {
      const u = Math.min(1, Math.abs((2 * x) / long)), w = (wide / 2) * Math.max(0, 1 - u ** 2.3) ** full, h = tall * Math.max(0, 1 - u ** 2.5) ** (full * 0.92), low = foot * h;
      return Array.from({ length: segs }, (_, k) => {
        const f = k < segs * 0.72 ? (180 * k) / (segs * 0.72) : 180 + (180 * (k - segs * 0.72)) / (segs * 0.28), c = API.cosd(f), s = API.sind(f), z = w * Math.sign(c) * Math.abs(c) ** 0.88, y = s >= 0 ? low + (h - low) * s ** 0.86 : low * (1 - Math.abs(s) ** 0.42), [dig, pale, ear] = s > 0.1 ? groove(x, z) : [0, 0, 0], k2 = 1 + uneven * wave(x, y, z) * (s > -0.2 ? 1 : 0.2), up = Math.min(1, Math.max(0, s * 2));
        return [[x, Math.max(0, y * k2 - dig * up), z * k2], Math.max(0, Math.min(1, 0.5 + 0.28 * s + 0.34 * ear - 0.6 * pale + 0.12 * wave(x * 2, y, z * 2) - (s < 0 ? 0.1 : 0)))];
      });
    };
    const n = Math.max(3, Math.round((a1 - a0) / Math.min(0.0018, long / 90))), ease = (t) => (from <= -0.5 && to >= 0.5 ? 0.5 - 0.5 * API.cosd(180 * t) : from <= -0.5 ? 1 - API.cosd(90 * t) : to >= 0.5 ? API.sind(90 * t) : t), pos = [], uv = [], tris = [], rings = [];
    for (let i = 0; i <= n; i++) { const x = a0 + (a1 - a0) * ease(i / n), l = outline(Math.max(-0.4995 * long, Math.min(0.4995 * long, x))); rings.push(l); for (const [p, b] of l) { pos.push([x, p[1], p[2]]); uv.push([-0.02, b]); } }
    for (let i = 0; i < n; i++) for (let k = 0; k < segs; k++) { const a = i * segs + k, b = i * segs + ((k + 1) % segs); tris.push(a, a + segs, b, b, a + segs, b + segs); }
    const face = (l, x, flip) => {
      const p = l.map(([q]) => q), mid = [0, 1, 2].map((j) => p.reduce((s, q) => s + q[j], 0) / segs), steps = [0, 0.02, 0.05, 0.1, 0.18, 0.32, 0.5, 0.7, 0.88], base = pos.length, small = Math.min(...p.map((q) => Math.hypot(q[1] - mid[1], q[2] - mid[2])));
      for (const t of steps) for (const q of p) { pos.push([x, q[1] + (mid[1] - q[1]) * t, q[2] + (mid[2] - q[2]) * t]); uv.push([t * (0.6 * small + 0.4 * Math.hypot(q[1] - mid[1], q[2] - mid[2])), 0]); }
      pos.push([x, mid[1], mid[2]]); uv.push([small, 0]);
      const last = pos.length - 1, m = steps.length;
      for (let j = 0; j < m; j++) for (let k = 0; k < segs; k++) { const a = base + j * segs + k, b = base + j * segs + ((k + 1) % segs), t = j + 1 < m ? [a, b, a + segs, b, b + segs, a + segs] : [a, b, last]; for (let q = 0; q < t.length; q += 3) tris.push(...(flip ? t.slice(q, q + 3) : [t[q], t[q + 2], t[q + 1]])); }
    };
    const tip = (l, x, flip) => { const o = pos.length; pos.push([x, l.reduce((s, [q]) => s + q[1], 0) / segs, 0]); uv.push([-0.02, 0.45]); const base = flip ? 0 : n * segs; for (let k = 0; k < segs; k++) { const a = base + k, b = base + ((k + 1) % segs); tris.push(...(flip ? [o, a, b] : [o, b, a])); } };
    (from > -0.5 ? face : tip)(rings[0], a0, true);
    (to < 0.5 ? face : tip)(rings[n], a1, false);
    return API.solid(name, { pos, uv, tris, crease: 62 }, more);
  };
})();
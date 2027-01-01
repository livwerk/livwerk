"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const lin = (c) => (typeof c === "string" ? [1, 3, 5].map((i) => { const x = parseInt(c.slice(i, i + 2), 16) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }) : c);
  const pick = (who, o, own) => {
    if (!K.record(o)) throw new Error(who + " expects options { … }. Available: " + own.join(", "));
    const odd = Object.keys(o).find((k) => !own.includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Options: " + own.join(", "));
    return o;
  };
  const ACROSS = 0.4096, LOGS = 8;
  const KINDS = {};
  const define = (kind, spec) => {
    KINDS[kind] = spec;
    API[kind] = (o = {}) => new Stock(kind, { ...spec.base, ...pick(kind, o, spec.own) });
  };
  define("wood", {
    own: ["ring", "contrast", "color", "wave", "pore", "seed", "log", "vary", "streak", "red", "ray"],
    base: { ring: 2.4, contrast: 0.35, color: "#6b4730", wave: 8, pore: 0.2, seed: 1, log: 380, vary: 0.45, streak: 1, red: 0 },
    data(s) {
      const c = lin(s.color), k = s.contrast, dark = c.map((x, i) => x * Math.exp(-1.75 * k * [0.86, 1.08, 1.2][i])), light = c.map((x, i) => Math.min(0.9, x * Math.exp(1.1 * k * [0.9, 1.05, 1.18][i])));
      const deep = dark.map((x, i) => x * Math.exp(-1.1 * k * [0.9, 1.05, 1.15][i])), d = s.pore;
      return {
        seed: s.seed, color: s.color, logs: LOGS, wide: [s.ring * 1.15, s.ring * 0.85], vary: s.vary, keep: 0.55,
        late: [0.3, 2.2, 0.34], year: 0.12, bands: [[3, 0.16 * s.streak], [13, 0.36 * s.streak], [38, 0.24 * s.streak]], line: [8, 0.75 * s.streak, 1.3], drift: 0.26,
        tones: [light, c, dark, deep], flush: [7, s.red], flushed: [c[0] * 1.25, c[1] * 0.9, c[2] * 0.8],
        sap: [s.log, 6], sapwood: light.map((x) => Math.min(0.75, x * 1.9)),
        big: [Math.min(8, 0.13 / d / d), d * 0.6, d * 1.25], small: [Math.min(30, 0.35 / d / d), d * 0.3, d * 0.6], fibre: [[0.35, 0.5], [0.9, 0.7], [2.6, 0.8], [8, 0.9]],
      };
    },
    wear: (s) => ({ "stock.on": 1, "stock.wave": [s.wave / 1000 * 3, s.wave / 1000 * 0.9, 1 / LOGS], "stock.fibre": 0.13 + 0.14 * s.contrast, "stock.pore": [0.8, s.pore * 0.00022, 0], ...(s.ray ? { "stock.ray": s.ray } : {}) }),
  });
  define("stone", {
    own: ["vein", "gap", "color", "dye", "contrast", "flow", "seed", "thread", "strands", "twigs", "hairs", "fan", "rust", "dark", "grit", "block", "net", "shard", "pale", "fill"],
    base: { vein: 14, gap: 420, color: "#dcd5cb", dye: "#6f5a40", contrast: 0.5, flow: 35, seed: 1 },
    data(s) {
      const c = lin(s.color), d = lin(s.dye), k = s.contrast, open = Math.min(3, 420 / s.gap);
      return {
        seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: c, dye: d, rust: s.rust ? lin(s.rust) : d.map((x, i) => Math.min(1, x * [1.7, 1.25, 0.8][i])), cloud: s.dark ? lin(s.dark) : c.map((x, i) => x * (1 - 0.32 * k * [0.9, 1.05, 1.15][i])),
        lie: [API.cosd(s.flow), API.sind(s.flow), 0.32], fan: s.fan ?? 26, gap: s.gap, vein: s.vein, thread: s.thread ?? s.vein * 0.11, strands: s.strands ?? 3, twigs: s.twigs ?? 16 * open, hairs: s.hairs ?? 60 * open, murk: k, grit: s.grit ?? 0.03, net: s.net ?? 0, shard: s.shard ?? 90, mist: s.pale ? lin(s.pale) : c.map((x, i) => x + (d[i] - x) * 0.45), fill: s.fill ?? 0,
      };
    },
  });
  define("porous", {
    own: ["band", "contrast", "color", "pore", "holes", "flow", "seed", "wave", "dark", "pale", "grit", "block"],
    base: { band: 9, contrast: 0.5, color: "#c3b29c", pore: 14, holes: 0.5, flow: 0, seed: 1 },
    data(s, { fill = 0 }) {
      const c = lin(s.color);
      return {
        seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: c, mud: s.dark ? lin(s.dark) : c.map((x, i) => x * [0.56, 0.48, 0.4][i]), pale: s.pale ? lin(s.pale) : c.map((x, i) => Math.min(0.92, x * [1.32, 1.36, 1.4][i])),
        lie: [-API.sind(s.flow), API.cosd(s.flow), 0.12], band: s.band, contrast: s.contrast, wave: s.wave ?? 14, pore: s.pore, holes: s.holes, fill, grit: s.grit ?? 0.05,
      };
    },
  });
  define("rock", {
    own: ["grain", "color", "dark", "pale", "black", "white", "spot", "spots", "flow", "band", "layer", "cloud", "rust", "stain", "seed", "block"],
    base: { grain: 2, color: "#7d776d", black: 0.15, white: 0.2, seed: 1 },
    data: (s, { split = 0, wear = 0 }) => ({
      grain: s.grain, seed: s.seed, size: s.block ?? [7, 3.6, 1.2], color: lin(s.color), dark: s.dark ? lin(s.dark) : lin(s.color).map((x) => x * 0.16), pale: s.pale ? lin(s.pale) : lin(s.color).map((x) => Math.min(0.85, 0.12 + x * 1.7)),
      black: s.black, white: s.white, spot: s.spot ?? 6, spots: s.spots ?? 0, flow: s.flow ?? 0, band: s.band ?? 20, layer: s.layer ?? 0, cloud: s.cloud ?? 0.4, rust: lin(s.rust ?? "#8a5a33"), stain: s.stain ?? 0, lie: [0.05, 1, 0.12], split, worn: wear,
    }),
  });
  define("cast", {
    own: ["color", "cloud", "pock", "pit", "pits", "leak", "grit", "cone", "seed"],
    base: { color: "#a8a49c", cloud: 0.5, pock: 0.5, pit: 8, pits: 0.2, leak: 0.5, seed: 1 },
    data: (s) => s,
  });
  define("bark", {
    own: ["color", "dark", "ridge", "length", "depth", "gap", "flake", "grey", "green", "moss", "seed"],
    base: { color: "#7a6a54", ridge: 46, length: 230, depth: 12, gap: 0.16, flake: 0.5, grey: 0.3, green: 0, seed: 1 },
    data: (s) => s,
  });
  define("plaster", {
    own: ["color", "blade", "arc", "depth", "wave", "drag", "cloud", "seed"],
    base: { color: "#b8ab99", blade: 240, arc: 620, depth: 0.35, wave: 1.4, drag: 0.5, cloud: 0.4, seed: 1 },
    data: (s) => s,
  });
  const sent = new Map(), sheets = new Map(), rained = new Map();
  (K.keyed ??= []).push(sheets);

  class Stock {
    constructor(kind, spec) {
      Object.assign(this, { kind, spec, used: 0, key: K.short(JSON.stringify([kind, spec])) });
    }
    with(o) {
      return new Stock(this.kind, { ...this.spec, ...pick(this.kind + " with", o, KINDS[this.kind].own) });
    }
    body() {
      return KINDS[this.kind].body?.(this.spec);
    }
    cut(o = {}) {
      return new Cut(this, pick(this.kind + " cut", o, KINDS[this.kind].cut ?? CUT), {});
    }
  }
  const CUT = ["w", "h", "d", "turn", "leaf", "match", "from", "off", "grain", "log", "depth", "fold", "mm", "tile", "tie", "many", "wrap"];
  const slabCut = [...CUT, "fullBack"];
  for (const kind of ["stone", "porous", "rock"]) KINDS[kind].cut = slabCut;
  class Cut {
    constructor(stock, how, finish, nth = stock.used++) {
      Object.assign(this, { stock, how, finish, nth });
    }
    done(o) {
      return new Cut(this.stock, this.how, { ...this.finish, ...o }, this.nth);
    }
    get mat() {
      const { mat } = KINDS[this.stock.kind];
      if (mat) return this.slab ??= mat(this);
      if (this.stock.kind !== "wood") return this.slab ??= this.shine("板_" + this.stock.key + "_" + this.nth + (this.how.fullBack === true ? "_fullBack" : ""));
      const { stock: s } = this, { polish = 0.3, coat = 0, fill = 0 } = this.finish;
      if (!sent.has(s.key)) sent.set(s.key, API.forge.call("stock.wood", { id: "stock_" + s.key, ...KINDS[s.kind].data(s.spec) }));
      const id = "stock_" + s.key + "_" + K.short(JSON.stringify(this.finish));
      if (!sent.has(id)) sent.set(id, API.forge.call("stock.wear", { id, from: "stock_" + s.key, mean: sent.get(s.key).mean, set: { "surf.rough": +(0.72 - 0.6 * polish).toFixed(3), "surf.rough_map": 0, "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": +(0.22 + 0.78 * polish).toFixed(3), ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.12 } : {}) }, more: (({ "stock.pore": p, ...r }) => ({ ...r, "stock.pore": [p[0], p[1] * (1 - fill), p[2]] }))(KINDS[s.kind].wear(s.spec)) }));
      return id;
    }
  }

  const WORK = { polish: [0.6], coat: [1, "wood stone porous rock cast plaster metal fabric hide"], fill: [1, "wood porous"], split: [8, "rock", 500], wear: [0.5, "rock"], rain: [1, "cast", 100], turned: [0.5, "metal"], brush: [0.5, "metal"], tarnish: [0.4, "metal"], sheen: [0.3, "fabric"], ripe: [0.8, "rind"], bloom: [0.5, "rind"], bake: [0.6, "crumb"] };
  for (const [name, [usual, kinds, top = 1]] of Object.entries(WORK)) Cut.prototype[name] = function (k = usual) {
    const { kind } = this.stock, can = () => Object.entries(WORK).filter(([, w]) => !w[1] || w[1].split(" ").includes(kind)).map(([n]) => n).join(", ");
    if (kinds && !kinds.split(" ").includes(kind)) throw new Error(kind + " does not support the " + name + " finish. Available: " + can());
    if (!(typeof k === "number" && k >= 0 && k <= top)) throw new Error(name + " expects a number from 0 to " + top + " inclusive");
    return this.done({ [name]: k });
  };

  Cut.prototype.shine = function (id) {
    const { split, wear, coat = 0, polish: k = split || wear ? -0.2 : this.stock.kind === "plaster" || this.stock.kind === "bark" ? 0 : 0.8 } = this.finish;
    this.gloss = +(0.05 + 0.6 * (1 - k) ** 1.3).toFixed(3);
    API.forge.call("mat.set", { name: id, color: "#ffffff", set: { "surf.rough": this.gloss, "surf.metal": 0, "surf.cavity": 0.001, "spec.strength": +(0.6 + 0.6 * k).toFixed(3), ...(coat ? { "surf.coat": coat, "surf.coat_rough": 0.08 } : {}) } });
    return id;
  };
  const fits = (who, size, want) => size.forEach((x, i) => { if (x > want[i] + 0.0005) throw new Error(who + " is too small. Required: " + size.map((q) => q.toFixed(3)).join(" × ") + " m, cut size: " + want.map((q) => q.toFixed(3)).join(" × ")); });
  const CORE = 0.045, BARK = 0.025;
  const leaves = (c, wide, long, who) => {
    const { turn = c.how.sawn ?? 0, leaf = 0.2, match = "mix", off = [0, 0], log, depth } = c.how, R = c.stock.spec.log / 1000, flat = turn > 45, mix = match === "mix", out = [];
    const n = parseInt(c.stock.key.slice(0, 5), 36) % 9973 + c.nth * 17.3, dice = (i, k) => API.rand(n + i * k), far = (i) => (depth !== undefined ? depth : CORE + 0.35 * R * (mix ? dice(i, 2.3) : dice(1, 2.3)));
    const room = flat ? 2 * Math.sqrt(Math.max(0, R * R - far(0) ** 2)) : R - CORE;
    if (leaf > room + 1e-6) throw new Error(who + ": veneer width " + leaf + " m exceeds the limit for this log (radius " + R + " m). Maximum cut width: " + room.toFixed(3) + " m. Reduce leaf or increase log (radius in mm), currently " + c.stock.spec.log);
    for (let i = 0, at = 0; at < wide - 1e-6; i++) {
      const k = mix ? leaf * (0.72 + 0.56 * dice(i, 13.7)) : leaf, w = wide - at < k + leaf * 0.2 ? wide - at : k, tip = dice(i, 6.1) - 0.5, steep = mix && !flat && dice(i, 8.7) < 0.16;
      const tilt = (flat ? turn - 90 : turn) + (mix ? 14 * (dice(i, 3.3) - 0.5) + (steep ? 45 : 0) : 0), u = [API.cosd(tilt), API.sind(tilt), 0], m = [-API.sind(tilt), API.cosd(tilt), 0], flip = match === "book" && i % 2 ? -1 : 1;
      const slope = mix ? tip : dice(match === "book" ? 1 : i, 6.1) - 0.5, v = V.norm(V.add(V.add(V.mul(u, 0.014 * (dice(i, 1.9) - 0.5) * +mix), V.mul(m, flat ? Math.sign(slope) * (0.012 + 0.045 * Math.abs(slope)) : 0.05 * slope)), [0, 0, 1]));
      const near = flat ? V.add(V.mul(u, -w / 2), V.mul(m, far(i) + 0.0006 * i)) : V.add(V.mul(u, CORE + (mix ? Math.max(0, Math.min((room - w) * dice(i, 9.1), room - w - BARK)) : 0)), V.mul(m, mix ? 0.03 * (dice(i, 5.9) - 0.5) : 0.0006 * i));
      const go = V.mul(u, flip), head = flip > 0 ? near : V.add(near, V.mul(u, w));
      out.push({ to: at + w, at: V.add(V.sub(head, V.mul(go, at)), [0, 0, off[1] + 3 * (mix ? dice(i, 4.7) : dice(1, 4.7))]), u: go, v, n: V.mul(m, flip), row: ((mix ? Math.floor(dice(i, 7.1) * LOGS) : (log ?? c.nth) % LOGS) + 0.5) / LOGS });
      at += w;
    }
    out[out.length - 1].to = 1e6;
    return out;
  };

  K.stocks = { define, KINDS, Stock, Cut, fits, lin, pick };
  K.clad = (p, m) => {
    const c = m instanceof Stock ? m.cut() : m, { stock: { kind } } = c, own = KINDS[kind], lay = own.lay?.(c.how);
    if (p) p.stock = c;
    if (p && (own.saw || !own.mat)) sheets.set(p, c);
    if (!p && !own.mat) throw new Error(kind + " must be cut onto a part. Only numeric look settings, fabric, hide or metal are allowed here");
    return { mat: c.mat, ...(lay ? { lay } : {}) };
  };
  K.stockOf = (m) => (m instanceof Stock || m instanceof Cut ? m : null);
  Object.defineProperty(Piece.prototype, "material", {
    get() { return this.stock; },
    set(m) {
      this.look(m);
    },
  });
  K.hewn = (p) => { for (let q = p; q; q = q.parent) if (q.stock) return true; return false; };
  const lay = (p, c) => {
    const f = p.world(), who = K.say(p) + " stock", [w, h, d] = p.extent, mid = p.mid, free = loose(c), whole = free && [w, h, d].sort((a, b) => a - b)[1] < c.stock.spec.log / 1000 - CORE - BARK;
    if (c.how.wrap) {
      const { w: a, h: b, grain } = c.how;
      if (!(a > 0 && b > 0)) throw new Error(who + ": wrap follows the part UVs in meters. Specify w (across grain) and h (along grain) in cut");
      return { wrap: true, turn: grain === "w", face: {}, leaves: leaves(c, a, b, who) };
    }
    const how = whole ? { ...c.how, w, h, d } : c.how;
    if (how.w !== undefined && how.h !== undefined && how.d !== undefined) {
      const E = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], size = [w, h, d], want = [how.w, how.h, how.d];
      fits(who, size, want);
      const long = how.grain ? "whd".indexOf(how.grain) : want.indexOf(Math.max(...want)), [a, b] = [0, 1, 2].filter((i) => i !== long).sort((i, j) => want[j] - want[i]), v = E[long], n = E[b], u = V.cross(v, n);
      const from = V.add(V.sub(V.sub(mid, V.mul(u, want[a] / 2)), V.mul(v, want[long] / 2)), V.mul(n, size[b] / 2)), list = leaves({ stock: c.stock, nth: c.nth, how: { ...how, leaf: want[a], match: "slip" } }, want[a], want[long], who);
      return { face: { from: Fr.point(f, from), u: Fr.dir(f, u), v: Fr.dir(f, v) }, leaves: list };
    }
    const level = free ? h < Math.min(w, d) : how.d !== undefined && how.h === undefined, side = !level && w < d && how.d === undefined, size = level ? [w, d] : side ? [d, h] : [w, h], want = [how.w ?? size[0], (level ? how.d : how.h) ?? size[1]];
    fits(who, size, want);
    const A = side ? [0, 0, -1] : [1, 0, 0], B = level ? [0, 0, -1] : [0, 1, 0], along = how.grain ?? (free ? (size[0] > size[1] ? "w" : "h") : level ? "w" : "h");
    const [u, v] = along === "w" ? [V.mul(B, -1), A] : [A, B], [wide, long] = along === "w" ? [want[1], want[0]] : want;
    const corner = V.sub(V.sub(mid, V.mul(u, wide / 2)), V.mul(v, long / 2)), n = V.cross(u, v), front = V.add(corner, V.mul(n, (level ? h : side ? w : d) / 2));
    const list = leaves(c, wide, long, who);
    return { face: { from: Fr.point(f, front), u: Fr.dir(f, u), v: Fr.dir(f, v) }, leaves: list, edge: { at: [0.12, 0.004, 0], row: list[0].row } };
  };
  const slab = (top, c) => {
    const f = top.world(), who = K.say(top) + " stock", s = KINDS[c.stock.kind].data(c.stock.spec, c.finish), { how } = c, [w, h, d] = top.extent, mid = top.mid, level = how.d !== undefined && how.h === undefined, off = [...(how.off ?? [0, 0]), 0.034 * c.nth];
    const tall = how.fold && level ? h : 0, side = !level && w < d, size = level ? [w + 2 * tall, d] : [side ? d : w, h], want = [(how.w ?? size[0] - 2 * tall) + 2 * tall, (level ? how.d : how.h) ?? size[1]];
    fits(who, size, want);
    if (!how.tile && (want[0] > s.size[0] || want[1] > s.size[1])) throw new Error(who + ": requires a slab of " + want.map((q) => q.toFixed(2)).join(" × ") + " m, but this stone is only " + s.size.slice(0, 2).join(" × ") + " m. Split into multiple cuts or increase block");
    const E = [1, 0, 0], N = [0, 1, 0], Q = [0, 0, -1], all = (p) => (p.kids.length && p.kind === "group" ? p.kids.flatMap(all) : [p]);
    const AXES = { T: [E, Q, N], R: [[0, -1, 0], Q, E], L: [N, Q, [-1, 0, 0]], F: [E, N, [0, 0, 1]], S: [Q, N, E] }, FROM = { T: [0, h / 2, 0], R: [w / 2, h / 2, 0], L: [-w / 2, h / 2, 0], F: [0, 0, d / 2], S: [w / 2, 0, 0] };
    const piece = (p) => {
      const [a, b, e] = p.extent, q = Fr.point(Fr.inv(f), Fr.point(p.world(), p.mid)), face = level ? (tall && a < Math.min(b, e) ? (q[0] > mid[0] ? "R" : "L") : "T") : side ? "S" : "F";
      const base = { ids: [p.ids ?? []].flat(), from: Fr.point(f, V.add(mid, FROM[face])), axes: AXES[face].map((x) => Fr.dir(f, x)), tile: how.tile }, leaf = how.leaf ?? size[0] / 2, i = how.match === "book" ? Math.floor((V.dot(V.sub(q, mid), AXES[face][0]) + size[0] / 2) / leaf + 1e-6) : 0;
      if (i % 2 === 0) return { ...base, at: [off[0] + ({ R: w / 2, L: -w / 2 }[face] ?? 0) - i * leaf, off[1], off[2] + i * 0.034] };
      return { ...base, at: [off[0] - size[0] / 2 + leaf + (i * leaf - size[0] / 2), off[1], off[2] + i * 0.034], to: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] };
    };
    const got = API.forge.call("stock.slab", { id: c.mat, stock: s, ...(how.fullBack === true && { fullBack: true }), mm: dot ?? (how.mm ?? 1) * rough, rough: c.gloss, pieces: all(top).map(piece).filter((x) => x.ids.length) });
    if (got.mm > got.asked * 1.01) engine.call("__warn", who + ": texture exceeds one image. Increased pixel size from " + got.asked + " mm to " + got.mm.toFixed(2) + " mm. Use multiple cuts for finer detail");
  };
  KINDS.bark.mat = (c) => {
    const { tile = [1.1, 1.1], mm = 1.1 } = c.how, id = c.shine("皮_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.bark", { id, ...c.stock.spec, tile, size: 2 ** Math.round(Math.log2(tile[0] * 1000 / (dot ?? mm * rough))), rough: c.gloss }));
    return id;
  };
  KINDS.bark.saw = () => {};
  KINDS.plaster.mat = (c) => c.shine("抹_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
  KINDS.plaster.saw = (c, ids) => {
    const { tile = [4.8, 4.8], from = 0, mm = 2.35 } = c.how, id = c.mat, { spec: s } = c.stock;
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.trowel", { id, ...s, tile, size: dot ? Math.min(8192, Math.ceil(tile[0] * 1000 / dot)) : rough > 1 ? 1024 : Math.min(8192, 2 ** Math.round(Math.log2(tile[0] * 1000 / mm))), rough: c.gloss }));
    for (const x of ids) API.forge.call("stock.form", { id: x, mat: id, only: [id], tile, tie: [0, 0], many: [1, 1], seed: s.seed, base: from, cone: 0 });
  };
  KINDS.cast.mat = (c) => c.shine("浇_" + K.short(JSON.stringify([c.stock.key, c.how, c.finish])));
  KINDS.cast.saw = (c, ids) => {
    const { tile = [1.8, 0.9], tie = [0.6, 0.45], from = 0 } = c.how, many = dot ? [1, 1] : c.how.many ?? [4, 8], id = c.mat, { spec: s } = c.stock;
    if (!sent.has(id)) sent.set(id, API.forge.call("stock.cast", { id, ...s, tile, tie, many, size: dot ? Math.ceil(tile[0] * many[0] * 1000 / dot) : rough > 1 ? 1024 : 4096, rough: c.gloss }));
    for (const x of ids) API.forge.call("stock.form", { id: x, mat: id, only: [id], tile, tie, many, seed: s.seed, base: from, cone: s.cone ?? 14 });
    if (c.finish.rain) rained.set(id, { years: c.finish.rain, base: from, seed: s.seed, ids: [...(rained.get(id)?.ids ?? []), ...ids] });
  };
  const asked = engine.call("__asked", null), rough = asked.plain ? 8 : asked.render === false || engine.call("__draft", null) ? 3 : 1, dot = asked.patch;
  const loose = (c) => ["w", "h", "d", "leaf", "match", "turn"].every((k) => c.how[k] === undefined), solids = (p) => (p.kind === "group" ? p.kids.flatMap(solids) : [p]);
  K.saw = () => {
    for (const [p, c] of sheets) {
      const ids = [p.ids ?? []].flat();
      if (!ids.length) continue;
      const { saw } = KINDS[c.stock.kind];
      if (saw) {
        saw(c, ids, p);
        sheets.delete(p);
        continue;
      }
      const each = p.kind === "group" && loose(c) && c.stock.kind === "wood" ? solids(p).filter((k) => k.ids?.length && !sheets.has(k)) : [];
      if (each.length) {
        sheets.delete(p);
        for (const k of each) for (const id of k.ids) API.forge.call("stock.cut", { id, mat: c.mat, only: [c.mat], ...lay(k, new Cut(c.stock, c.how, c.finish)) });
        continue;
      }
      if (c.stock.kind !== "wood") {
        slab(p, c);
        sheets.delete(p);
        continue;
      }
      const how = lay(p, c);
      for (const id of ids) API.forge.call("stock.cut", { id, mat: c.mat, only: [c.mat], ...how });
      sheets.delete(p);
    }
  };
  K.season = () => {
    if (asked.plain) return;
    if (rained.size) {
      const have = new Set(engine.call("stage.list", {}).objects.map((o) => o.id));
      for (const [mat, { ids, base, ...r }] of rained) API.forge.call("stock.rain", { mat, ids: ids.filter((x) => have.has(x)), ground: base, most: 2048, ...r });
      rained.clear();
    }
    if (K.live) return;
    const ids = engine.call("stock.bake", {}).raw;
    if (ids.length) API.forge.call("stock.bake", { ids, px: dot ? 1000 / dot : Math.min(1400, 1158 / (K.near ?? 1.2)) / rough, ...(rough > 1 || dot ? {} : { eyes: K.eyes() }), ...(rough > 1 ? { most: 1024 } : {}) });
  };
  API.faces = (list, { width: wide = 2, mm = 1, tiled = false } = {}) => {
    const rocks = new Map(), cells = [], at = [];
    let x = 0, y = 0, tall = 0;
    list.forEach((c, i) => {
      if (!(c instanceof Cut) || !["rock", "stone", "porous"].includes(c.stock.kind)) throw new Error("faces entry " + (i + 1) + " must use rock({…}).cut({ w, h }); stone and porous are also supported");
      const { w = 0.3, h = w, turn = 0 } = c.how, own = KINDS[c.stock.kind].data(c.stock.spec, c.finish), key = JSON.stringify(own), far = (k) => 9 * API.rand(i * 7.7 + k);
      if (x + w > wide + 1e-6) [x, y, tall] = [0, y + tall, 0];
      if (!rocks.has(key)) rocks.set(key, [rocks.size, own]);
      cells.push({ at: [x, y], size: [w, h], of: rocks.get(key)[0], turn, from: [far(1), far(2), far(3)], edge: (c.finish.split ?? 0) * 1.1 });
      at.push([x, y, x + w, y + h]);
      [x, tall] = [x + w, Math.max(tall, h)];
    });
    const size = [wide, y + tall], id = list[0].shine("面_" + K.short(JSON.stringify([cells, [...rocks.keys()], mm, tiled])));
    API.forge.call("stock.faces", { id, size, tiled, wide: ((n) => Math.round(n / 4 / 2 ** Math.ceil(Math.log2(n / 256))) * 4 * 2 ** Math.ceil(Math.log2(n / 256)))(Math.max(256, wide * 1000 / mm / rough)), rough: list[0].gloss, rocks: [...rocks.values()].map((r) => r[1]), cells });
    return { mat: id, size, at };
  };
})();

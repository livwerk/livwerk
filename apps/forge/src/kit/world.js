"use strict";
(() => {
  const own = (o, l, who) => K.known(o, l, who);
  const mix = (a, b, t) => a + (b - a) * t;
  const long = (a, b) => Math.sqrt(a * a + b * b);
  const steep = (r) => {
    const k = r > 1 ? 1 / r : r, s = k * k, a = k * (0.99997726 + s * (-0.33262347 + s * (0.19354346 + s * (-0.11643287 + s * (0.05265332 - s * 0.01172120)))));
    return (r > 1 ? 1.5707963267948966 - a : a) * 57.29577951308232;
  };
  const ease = (t) => (t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t));
  const hash = (i, j, s) => {
    let h = Math.imul(i, 0x8da6b343) ^ Math.imul(j, 0xd8163841) ^ Math.imul(s, 0xcb1ab31f);
    h = Math.imul(h ^ (h >>> 16), 0x7feb352d);
    h = Math.imul(h ^ (h >>> 15), 0x846ca68b);
    return (h ^ (h >>> 16)) >>> 0;
  };
  const chance = (i, j, s) => hash(i, j, s) / 4294967296;
  const GX = Float64Array.from({ length: 32 }, (_, i) => API.cosd(i * 11.25)), GZ = Float64Array.from({ length: 32 }, (_, i) => API.sind(i * 11.25));
  const turned = (h) => {
    h = Math.imul(h ^ (h >>> 16), 0x7feb352d);
    h = Math.imul(h ^ (h >>> 15), 0x846ca68b);
    return (h ^ (h >>> 16)) & 31;
  };
  const noise = (x, z, seed = 1) => {
    const i = Math.floor(x), j = Math.floor(z), u = x - i, v = z - j, k = Math.imul(seed, 0xcb1ab31f);
    const i0 = Math.imul(i, 0x8da6b343), i1 = Math.imul(i + 1, 0x8da6b343), j0 = Math.imul(j, 0xd8163841) ^ k, j1 = Math.imul(j + 1, 0xd8163841) ^ k;
    const a = turned(i0 ^ j0), b = turned(i1 ^ j0), c = turned(i0 ^ j1), d = turned(i1 ^ j1);
    const s = u * u * u * (u * (u * 6 - 15) + 10), t = v * v * v * (v * (v * 6 - 15) + 10);
    const p = mix(GX[a] * u + GZ[a] * v, GX[b] * (u - 1) + GZ[b] * v, s), q = mix(GX[c] * u + GZ[c] * (v - 1), GX[d] * (u - 1) + GZ[d] * (v - 1), s);
    return mix(p, q, t) * 1.5;
  };
  const layered = (one) => (x, z, { size = 200, seed = 1, octaves = 5, gain = 0.5 } = {}) => {
    let sum = 0, all = 0, k = 1, f = 1 / size;
    for (let o = 0; o < octaves; o++) {
      sum += one(noise(x * f + o * 17.3, z * f - o * 9.1, seed + o * 101)) * k;
      all += k;
      k *= gain;
      f *= 2.03;
    }
    return sum / all;
  };
  const fbm = layered((n) => n), ridge = layered((n) => { const r = 1 - Math.abs(n); return r * r; });

  const smooth = (path, every, who) => {
    const p = path.map((q) => (Array.isArray(q) && (q.length === 2 || q.length === 3) && q.every(Number.isFinite) ? q.length === 2 ? [q[0], NaN, q[1]] : q : null));
    if (p.length < 2 || p.includes(null)) throw new Error(who + " path must be at least two points, [x, z] or [x, y, z]");
    const out = [], at = (i) => p[API.clamp(i, 0, p.length - 1)];
    for (let i = 0; i < p.length - 1; i++) {
      const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)], n = Math.max(1, Math.round(long(c[0] - b[0], c[2] - b[2]) / every));
      for (let j = 0; j < n; j++) {
        const t = j / n, f = (k) => 0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t * t * t);
        out.push([f(0), mix(b[1], c[1], t), f(2)]);
      }
    }
    return [...out, p[p.length - 1]];
  };
  const blur = (y, r) => {
    const sum = [0];
    y.forEach((v, i) => sum.push(sum[i] + v));
    return y.map((_, i) => { const k = Math.min(r, i, y.length - 1 - i); return (sum[i + k + 1] - sum[i - k]) / (2 * k + 1); });
  };
  const WAY = ["path", "type", "width", "shoulder", "depth", "look", "level", "kind", "every", "side", "turn", "rough"], EVERY = 2, GRID = 32, REACH = 24;
  const keyOf = (i, j) => (i + 32768) * 65536 + j + 32768;

  class Land {
    constructor(w) {
      this.w = w;
      this.pages = new Map();
      this.tints = new Map();
      this.grid = new Map();
      this.pads = new Map();
      this.lines = [];
      const { ways = {}, sites } = w;
      sites.forEach((s) => {
        if (!s.pad) return;
        s.y ??= this.round(w.ground.height(s.x, s.z));
        this.spread(this.pads, s.x, s.z, s.x, s.z, s.pad + s.rim, s);
      });
      const order = Object.entries(ways).flatMap(([name, l]) => [].concat(l).map((o) => [name, o])).sort((a, b) => (b[1].type === "river") - (a[1].type === "river"));
      for (const [name, o] of order) this.lines.push(this.line(name, o));
    }
    round(h) {
      if (!Number.isFinite(h)) throw new Error(this.w.who + " ground.height must return a number in meters for every [x, z]");
      return Math.round(h * 1024) / 1024;
    }
    spread(map, x0, z0, x1, z1, far, what) {
      for (let i = Math.floor((Math.min(x0, x1) - far) / GRID); i <= Math.floor((Math.max(x0, x1) + far) / GRID); i++) for (let j = Math.floor((Math.min(z0, z1) - far) / GRID); j <= Math.floor((Math.max(z0, z1) + far) / GRID); j++) {
        const k = keyOf(i, j);
        map.has(k) ? map.get(k).push(what) : map.set(k, [what]);
      }
    }
    line(name, o) {
      const who = this.w.who + " way " + name;
      own(o, WAY, who);
      const type = o.type ?? "road", half = (o.width ?? (type === "line" ? 0.5 : 6)) / 2;
      if (!["road", "river", "line"].includes(type)) throw new Error(who + " type must be road, river or line");
      const p = smooth(o.path, EVERY, who), n = p.length, raw = p.map((q) => (Number.isNaN(q[1]) ? this.padded(q[0], q[2]) : q[1]));
      let y = type === "line" ? raw : blur(blur(raw, Math.ceil(half * 2)), Math.ceil(half * 2));
      if (type === "river") y = y.map(((low) => (v) => (low = Math.min(low, v)))(Infinity));
      const worn = o.rough ?? 0, right = p.map((q, i) => { const a = p[Math.max(0, i - 1)], b = p[Math.min(n - 1, i + 1)], l = (long(b[0] - a[0], b[2] - a[2]) || 1) / (1 + worn * 2 * noise(q[0] * 0.13, q[2] * 0.13, 97)); return [(b[2] - a[2]) / l, -(b[0] - a[0]) / l]; });
      const run = [0];
      for (let i = 1; i < n; i++) run.push(run[i - 1] + long(p[i][0] - p[i - 1][0], p[i][2] - p[i - 1][2]));
      const line = { name, type, half, p, y, right, run, depth: o.depth ?? half * 0.5, shoulder: o.shoulder ?? (type === "river" ? half * 2 : half * 1.2), level: o.level ?? type !== "line", mat: o.look === undefined ? undefined : K.paint(o.look), kind: o.kind, every: o.every ?? 4, side: [].concat(o.side ?? 0), turn: o.turn ?? 0 };
      if (o.kind !== undefined) this.w.kindOf(o.kind, who);
      for (let i = 0; i < n - 1; i++) this.spread(this.grid, p[i][0], p[i][2], p[i + 1][0], p[i + 1][2], Math.max(REACH, half + line.shoulder) + half, { line, i });
      return line;
    }
    near(x, z) {
      const l = this.grid.get(keyOf(Math.floor(x / GRID), Math.floor(z / GRID)));
      if (!l) return null;
      const out = new Map();
      for (const { line, i } of l) {
        const a = line.p[i], b = line.p[i + 1], ux = b[0] - a[0], uz = b[2] - a[2], t = API.clamp(((x - a[0]) * ux + (z - a[2]) * uz) / (ux * ux + uz * uz || 1), 0, 1);
        const d = long(x - a[0] - ux * t, z - a[2] - uz * t), had = out.get(line);
        if (!had || d < had.d) out.set(line, { d, y: mix(line.y[i], line.y[i + 1], t) });
      }
      return out;
    }
    padded(x, z) {
      let h = this.w.ground.height(x, z);
      for (const s of this.pads.get(keyOf(Math.floor(x / GRID), Math.floor(z / GRID))) ?? []) h = mix(s.y, h, ease((long(x - s.x, z - s.z) - s.pad) / s.rim));
      return h;
    }
    height(x, z) {
      let h = this.padded(x, z);
      const near = this.near(x, z);
      if (near) for (const line of this.lines) {
        const at = near.get(line);
        if (!at || !line.level || at.d > line.half + line.shoulder) continue;
        const k = at.d / line.half, goal = line.type === "river" && k < 1 ? at.y - line.depth * (1 - k * k) : at.y;
        h = mix(goal, h, ease((at.d - line.half) / line.shoulder));
      }
      return this.round(h);
    }
    page(map, i, j, make) {
      const k = keyOf(i >> 6, j >> 6);
      if (!map.has(k)) map.set(k, make());
      return map.get(k);
    }
    sample(i, j) {
      const page = this.page(this.pages, i, j, () => new Float64Array(4096).fill(NaN)), k = (j & 63) * 64 + (i & 63);
      if (Number.isNaN(page[k])) page[k] = this.height(this.w.from[0] + i * this.w.step, this.w.from[1] + j * this.w.step);
      return page[k];
    }
    spot(x, z) {
      const u = (x - this.w.from[0]) / this.w.step, v = (z - this.w.from[1]) / this.w.step, i = Math.floor(u), j = Math.floor(v);
      const [a, b, c, d] = [this.sample(i, j), this.sample(i + 1, j), this.sample(i, j + 1), this.sample(i + 1, j + 1)];
      return this.point(x, z, mix(mix(a, b, u - i), mix(c, d, u - i), v - j), long(b + d - a - c, c + d - a - b) / (2 * this.w.step));
    }
    point(x, z, y, rise) {
      let near;
      return { x, z, y, slope: steep(rise), near: (name) => {
        near ??= this.near(x, z) ?? new Map();
        let d = Infinity;
        for (const [line, at] of near) if (name === undefined || line.name === name) d = Math.min(d, at.d - line.half);
        return d;
      } };
    }
    tint(i, j) {
      const page = this.page(this.tints, i, j, () => new Int32Array(4096).fill(-1)), k = (j & 63) * 64 + (i & 63);
      if (page[k] < 0) {
        const rise = long(this.sample(i + 1, j) - this.sample(i - 1, j), this.sample(i, j + 1) - this.sample(i, j - 1)) / (2 * this.w.step);
        page[k] = shade(this.w.ground.color(this.point(this.w.from[0] + i * this.w.step, this.w.from[1] + j * this.w.step, this.sample(i, j), rise)), this.w.who);
      }
      return page[k];
    }
  }
  const LIN = Array.from({ length: 256 }, (_, i) => Math.round(API.fm.pow(i / 255, 2.2) * 255));
  const shade = (c, who) => {
    if (typeof c === "string" && /^#[0-9a-f]{6}$/i.test(c)) {
      const n = parseInt(c.slice(1), 16);
      return LIN[n >> 16] << 16 | LIN[n >> 8 & 255] << 8 | LIN[n & 255];
    }
    if (!Array.isArray(c) || c.length !== 3 || !c.every((v) => v >= 0 && v <= 1)) throw new Error(who + " ground.color must return \"#rrggbb\" or linear [r, g, b] from 0 to 1");
    return c.reduce((n, v) => n << 8 | Math.round(v * 255), 0);
  };

  const SPEC = ["size", "cell", "step", "seed", "sea", "deep", "ground", "ways", "kinds", "cover", "sites", "fill", "start", "texture"], SITE = ["kind", "make", "at", "spin", "scale", "pad", "rim", "y", "name"];
  K.worlds = [];
  class World {
    constructor(name, o) {
      const who = this.who = "world “" + name + "”";
      own(o, SPEC, who);
      Object.assign(this, { name, cell: o.cell ?? 128, step: o.step ?? 2, seed: o.seed ?? 1, sea: o.sea, deep: o.deep ?? 12, kinds: o.kinds ?? {}, cover: o.cover ?? {}, ways: o.ways, fill: o.fill, texture: o.texture ?? 1024 });
      this.size = o.size ?? 1024;
      this.top = Math.log2(this.size / this.cell);
      this.quads = this.cell / this.step;
      if (!Number.isInteger(this.top) || this.top < 0 || this.top > 12) throw new Error(who + " size must be the cell size times a power of two, such as 1024, 2048 or 4096 with cell 128");
      if (!Number.isInteger(Math.log2(this.quads)) || this.quads < 8 || this.quads > 256) throw new Error(who + " step must divide the cell into a power of two from 8 to 256 parts, such as cell 128 with step 2");
      const g = o.ground ?? {};
      own(g, ["height", "color", "look"], who + " ground");
      this.ground = { height: g.height ?? (() => 0), color: g.color ?? (() => [1, 1, 1]), mat: K.paint(g.look ?? { color: g.color ? "#ffffff" : "#7d8a5c", rough: 0.95 }) };
      this.from = [-this.size / 2, -this.size / 2];
      this.insides = {};
      this.kinds = Object.fromEntries(Object.entries(this.kinds).map(([k, v]) => {
        if (!v || typeof v !== "object" || !K.record(v)) return [k, v];
        own(v, ["make", "inside"], who + " kind " + k);
        if (typeof v.make !== "function") throw new Error(who + " kind " + k + " needs make: () => parts");
        if (v.inside !== undefined) this.insides[k] = v.inside;
        return [k, v.make];
      }));
      this.start = o.start;
      this.sites = (o.sites ?? []).map((s, i) => {
        own(s, SITE, who + " site " + (i + 1));
        if (!Array.isArray(s.at) || s.at.length !== 2 || !s.at.every(Number.isFinite)) throw new Error(who + " site " + (i + 1) + " needs at: [x, z]");
        if ((s.kind === undefined) === (s.make === undefined)) throw new Error(who + " site " + (i + 1) + " needs kind: a name from kinds, or make: () => parts");
        if (s.kind !== undefined) this.kindOf(s.kind, who + " site " + (i + 1));
        const pad = s.pad ?? 0;
        return { kind: s.kind ?? "site " + (s.name ?? i + 1), make: s.make, x: s.at[0], z: s.at[1], spin: s.spin ?? 0, scale: s.scale ?? 1, pad, rim: s.rim ?? Math.max(4, pad * 0.6), y: s.y };
      });
    }
    kindOf(name, who) {
      if (!Object.hasOwn(this.kinds, name)) throw new Error(who + ": no kind named " + name + ". Available: " + Object.keys(this.kinds).join(", "));
      return name;
    }
    get land() {
      return this.ready ??= new Land(this);
    }
    height(x, z) {
      return this.land.height(x, z);
    }
    tour(path, { above = 12, ahead = 40, tilt = 0.12, keys = 24, ...view } = {}) {
      const p = smooth(path, 4, this.who + " tour"), floor = this.sea ?? -Infinity, run = [0];
      p.forEach((q, i) => i && run.push(run[i - 1] + long(q[0] - p[i - 1][0], q[2] - p[i - 1][2])));
      const ground = p.map((q) => Math.max(floor, this.height(q[0], q[2]))), wide = Math.ceil(ahead / 4);
      const high = blur(blur(ground.map((_, i) => Math.max(...ground.slice(Math.max(0, i - wide), i + wide + 1))), wide), wide), all = run.at(-1);
      const at = (s) => {
        let i = 0;
        while (i < run.length - 2 && run[i + 1] < s) i++;
        const t = (s - run[i]) / (run[i + 1] - run[i] || 1);
        return [mix(p[i][0], p[i + 1][0], t), mix(high[i], high[i + 1], Math.min(t, 1)) + above, mix(p[i][2], p[i + 1][2], t)];
      };
      const list = Array.from({ length: keys + 1 }, (_, k) => {
        const eye = at(all * k / keys), to = at(all * k / keys + ahead);
        return { ...view, eye, look: [to[0], to[1] - ahead * tilt, to[2]] };
      });
      return { ...list[0], to: list.slice(1), ease: "linear" };
    }
    sketch() {
      const n = 96, S = this.size / n, m = n + 1, high = [], tint = [], h = (i, j) => high[API.clamp(j, 0, n) * m + API.clamp(i, 0, n)];
      for (let j = 0; j < m; j++) for (let i = 0; i < m; i++) high.push(this.height(this.from[0] + i * S, this.from[1] + j * S));
      for (let j = 0; j < m; j++) for (let i = 0; i < m; i++) {
        const rise = long(h(i + 1, j) - h(i - 1, j), h(i, j + 1) - h(i, j - 1)) / (2 * S);
        tint.push(shade(this.ground.color(this.land.point(this.from[0] + i * S, this.from[1] + j * S, h(i, j), rise)), this.who));
      }
      return { name: this.name, size: this.size, sea: this.sea, start: this.start && { eye: this.start.eye, look: this.start.look }, n, high: high.map((y) => Math.round(y * 10)), tint };
    }
    recipe(kind) {
      const at = /^cell (-?\d+) (-?\d+)$/.exec(kind), inner = / inside$/.test(kind) && this.insides[kind.slice(0, -7)];
      if (inner) return inner;
      if (at && this.fill) return () => this.fill(this.area(+at[1], +at[2]));
      const make = this.kinds[kind] ?? this.sites.find((s) => s.make && s.kind === kind)?.make;
      if (make === undefined) throw new Error(this.who + " has no kind " + kind);
      return typeof make === "function" && !K.factoryModel?.(make) ? make : () => K.solo(make);
    }
    area(i, j) {
      const x = this.from[0] + (i + 0.5) * this.cell, z = this.from[1] + (j + 0.5) * this.cell, seed = hash(i, j, this.seed) >>> 1;
      return { i, j, x, z, size: this.cell, seed, rand: (n) => API.rand(seed + n * 7919), height: (u, v) => this.height(x + u, z + v), near: (u, v, name) => this.land.spot(x + u, z + v).near(name) };
    }
  }
  API.world = Object.assign((name, o) => {
    if (typeof name !== "string" || !o || !K.record(o)) throw new Error('world expects a name and a recipe: world("isle", { size: 2048, ground: { height: (x, z) => … } })');
    if (K.worlds.some((w) => w.name === name)) throw new Error("There is already a world named " + name);
    const w = new World(name, o);
    K.worlds.push(w);
    return Object.freeze({ name, size: w.size, height: (x, z) => w.height(x, z), spot: (x, z) => w.land.spot(x, z), tour: (path, more) => w.tour(path, more) });
  }, { noise, fbm, ridge });
  K.worldTools = { hash, chance, long };
})();

"use strict";
(() => {
  const { hash, chance, long } = K.worldTools, asked = () => engine.call("__asked", null).world;
  const COVER = ["kinds", "gap", "where", "slope", "height", "clear", "avoid", "scale", "lean", "sink", "follow", "spin", "seed"];
  const pair = (v, d) => (v === undefined ? d : Array.isArray(v) ? [Math.min(...v), Math.max(...v)] : [v, v]);
  const fine = (v) => Math.round(v * 1024) / 1024;

  const plan = (w) => w.covers ??= Object.entries(w.cover).map(([name, o], n) => {
    const who = w.who + " cover " + name;
    K.known(o, COVER, who);
    const kinds = [].concat(typeof o.kinds === "string" ? [o.kinds] : o.kinds ?? []).map((k) => (Array.isArray(k) ? k : [k, 1]));
    if (!kinds.length) throw new Error(who + ' needs kinds: "pine" or ["pine", ["birch", 0.3]]');
    kinds.forEach(([k]) => w.kindOf(k, who));
    const gap = pair(o.gap, [6, 6]);
    if (!(gap[0] > 0.2) || gap[1] > w.cell / 2) throw new Error(who + " gap is the distance between neighbors in meters, from 0.2 to half a cell");
    const avoid = [].concat(o.avoid ?? []), names = Object.keys(w.cover).slice(0, n), odd = avoid.find((a) => !names.includes(a));
    if (odd) throw new Error(who + " can only avoid covers listed before it" + (names.length ? ": " + names.join(", ") : ""));
    return { name, n, kinds, all: kinds.reduce((s, k) => s + k[1], 0), gap, avoid, where: o.where, slope: pair(o.slope, [0, 40]), height: pair(o.height, [w.sea === undefined ? -Infinity : w.sea + 0.3, Infinity]), clear: o.clear ?? 1, scale: pair(o.scale, [1, 1]), lean: o.lean ?? 0, sink: o.sink ?? 0, follow: o.follow ?? 0, spin: o.spin ?? 360, seed: w.seed * 131 + (o.seed ?? 0) * 17 + n * 1009 };
  });
  const fits = (w, c, p, dice) => !(p.slope < c.slope[0] || p.slope > c.slope[1] || p.y < c.height[0] || p.y > c.height[1] || p.near() < c.clear)
    && !w.sites.some((s) => s.pad && long(s.x - p.x, s.z - p.z) < s.pad + c.clear) && (!c.where || dice < c.where(p));
  const ROUNDS = 3, MELT = 3, FINE = 640;
  const grown = (w, c, i, j) => {
    w.grown ??= new Map();
    const key = c.n + " " + i + " " + j, had = w.grown.get(key);
    if (had) return had;
    const many = w.size / w.cell, out = [];
    if (i < 0 || j < 0 || i >= many || j >= many) return out;
    const b = c.gap[1], x0 = w.from[0] + i * w.cell, z0 = w.from[1] + j * w.cell, edge = ROUNDS * 2, half = w.size / 2;
    const u0 = Math.floor(x0 / b) - edge, v0 = Math.floor(z0 / b) - edge, nu = Math.floor((x0 + w.cell) / b) + edge - u0 + 1, nv = Math.floor((z0 + w.cell) / b) + edge - v0 + 1;
    const block = new Map(), far = (edge + 1) * b;
    for (const name of c.avoid) {
      const o = plan(w).find((x) => x.name === name);
      for (let a = Math.floor((x0 - far - w.from[0]) / w.cell); a <= Math.floor((x0 + w.cell + far - w.from[0]) / w.cell); a++) for (let d = Math.floor((z0 - far - w.from[1]) / w.cell); d <= Math.floor((z0 + w.cell + far - w.from[1]) / w.cell); d++) for (const q of grown(w, o, a, d)) {
        const r = q.r + b / 2;
        for (let e = Math.floor((q.x - r) / b); e <= Math.floor((q.x + r) / b); e++) for (let f = Math.floor((q.z - r) / b); f <= Math.floor((q.z + r) / b); f++) {
          const k = e + "," + f;
          block.has(k) ? block.get(k).push(q) : block.set(k, [q]);
        }
      }
    }
    const grid = new Array(nu * nv), list = [];
    for (let v = 0; v < nv; v++) for (let u = 0; u < nu; u++) {
      const cell = grid[v * nu + u] = [];
      for (let k = 0; k < 2; k++) {
        const r = (m) => chance((u0 + u) * 2 + k, v0 + v, c.seed + m * 7907), x = (u0 + u + r(0)) * b, z = (v0 + v + r(1)) * b;
        if (Math.abs(x) >= half || Math.abs(z) >= half) continue;
        const p = w.land.spot(x, z);
        if (!fits(w, c, p, r(2))) continue;
        const own = (c.gap[0] + (c.gap[1] - c.gap[0]) * r(3)) / 2;
        if (block.get((u0 + u) + "," + (v0 + v))?.some((q) => long(q.x - x, q.z - z) < q.r + own)) continue;
        const q = { x, z, r: own, u, v, first: hash((u0 + u) * 2 + k, v0 + v, c.seed + 31), state: 0, pick: r };
        cell.push(q);
        list.push(q);
      }
    }
    const around = (q, fn) => {
      for (let v = Math.max(0, q.v - 1); v <= Math.min(nv - 1, q.v + 1); v++) for (let u = Math.max(0, q.u - 1); u <= Math.min(nu - 1, q.u + 1); u++) for (const o of grid[v * nu + u]) if (o !== q && long(o.x - q.x, o.z - q.z) < o.r + q.r && fn(o)) return true;
      return false;
    };
    for (let k = 0; k < ROUNDS; k++) {
      const win = list.filter((q) => q.state === 0 && !around(q, (o) => o.state === 0 && (o.first > q.first || o.first === q.first && (o.x - q.x || o.z - q.z) > 0)));
      win.forEach((q) => { q.state = 1; });
      win.forEach((q) => around(q, (o) => { if (o.state === 0) o.state = 2; }));
    }
    for (const q of list) {
      if (q.state !== 1 || q.x < x0 || q.z < z0 || q.x >= x0 + w.cell || q.z >= z0 + w.cell) continue;
      let left = q.pick(4) * c.all;
      const kind = (c.kinds.find((k) => (left -= k[1]) < 0) ?? c.kinds.at(-1))[0];
      out.push({ kind, x: q.x, z: q.z, r: q.r, row: [fine(q.x), fine(q.z), fine(q.pick(5) * c.spin), fine(c.scale[0] + (c.scale[1] - c.scale[0]) * q.pick(6)), fine(c.lean * q.pick(7)), fine(q.pick(8) * 360), c.sink, c.follow, null] });
    }
    w.grown.set(key, out);
    return out;
  };

  const sparse = (w, c, box, l) => {
    const s = 2 ** (l - 2), b = c.gap[1] * s, out = [], half = w.size / 2;
    for (let v = Math.floor(box[1] / b); v <= Math.floor(box[3] / b); v++) for (let u = Math.floor(box[0] / b); u <= Math.floor(box[2] / b); u++) {
      const r = (m) => chance(u * s * 2, v * s, c.seed + m * 7907), x = (u * s + r(0)) * c.gap[1], z = (v * s + r(1)) * c.gap[1];
      if (x < box[0] || z < box[1] || x >= box[2] || z >= box[3] || Math.abs(x) >= half || Math.abs(z) >= half) continue;
      const p = w.land.spot(x, z);
      if (!fits(w, c, p, r(2))) continue;
      let left = r(4) * c.all;
      const kind = (c.kinds.find((k) => (left -= k[1]) < 0) ?? c.kinds.at(-1))[0];
      out.push({ kind, row: [fine(x), fine(z), fine(r(5) * c.spin), fine((c.scale[0] + (c.scale[1] - c.scale[0]) * r(6)) * Math.min(2, s * 0.8)), 0, 0, c.sink, c.follow, null] });
    }
    return out;
  };

  const spans = (line, box, stride) => {
    const out = [], { p, half } = line, far = half + 1, n = p.length;
    const inside = (a, b) => Math.max(a[0], b[0]) + far >= box[0] && Math.min(a[0], b[0]) - far <= box[2] && Math.max(a[2], b[2]) + far >= box[1] && Math.min(a[2], b[2]) - far <= box[3];
    let run = null;
    for (let i = 0; i < n - 1; i += stride) {
      const k = Math.min(n - 1, i + stride);
      if (!inside(p[i], p[k])) {
        run = null;
        continue;
      }
      if (!run) out.push(run = [i]);
      run.push(k);
    }
    return out.map((l) => l.map((i) => [p[i][0], p[i][2], line.y[i], line.right[i][0], line.right[i][1], line.run[i]].map(fine)));
  };
  const posts = (line, box, put) => {
    const all = line.run.at(-1), n = Math.max(1, Math.round(all / line.every)), step = all / n;
    for (let i = 0, k = 0; k < n; k++) {
      const s = (k + 0.5) * step;
      while (i < line.run.length - 2 && line.run[i + 1] < s) i++;
      const t = (s - line.run[i]) / (line.run[i + 1] - line.run[i] || 1), a = line.p[i], b = line.p[i + 1], r = line.right[i];
      for (const side of line.side) {
        const x = a[0] + (b[0] - a[0]) * t + r[0] * side, z = a[2] + (b[2] - a[2]) * t + r[1] * side;
        if (x >= box[0] && x < box[2] && z >= box[1] && z < box[3]) put(line.kind, [fine(x), fine(z), fine(API.atan2d(-r[0], -r[1]) + line.turn + (side < 0 ? 180 : 0)), 1, 0, 0, 0, 0, null]);
      }
    }
  };
  const tile = (w, l, i, j) => {
    const k = 2 ** l, S = w.cell * k, box = [w.from[0] + i * S, w.from[1] + j * S], n = w.quads, land = w.land, h = [], c = [];
    if (l > w.top || l < 0 || i < 0 || j < 0 || i * S >= w.size || j * S >= w.size) throw new Error(w.who + " has no tile " + [l, i, j].join("/"));
    box.push(box[0] + S, box[1] + S);
    const at = (a) => (a) * k, i0 = i * n, j0 = j * n;
    let high = -Infinity;
    for (let b = -1; b <= n + 1; b++) for (let a = -1; a <= n + 1; a++) {
      const y = land.sample(at(i0 + a), at(j0 + b));
      if (a >= 0 && b >= 0 && a <= n && b <= n) high = Math.max(high, y);
      h.push(y);
    }
    const head = { world: w.name, at: [l, i, j], box, step: w.step * k, n, sea: w.sea, mat: w.ground.mat, texture: w.texture };
    if (w.sea !== undefined && high < w.sea - w.deep) return { ...head, empty: true };
    const q = k >> 2;
    for (let b = 0; b <= n; b++) for (let a = 0; a <= n; a++) {
      const x = at(i0 + a), z = at(j0 + b);
      if (!q) c.push(land.tint(x, z));
      else {
        const t = [land.tint(x, z), land.tint(x + q, z + q), land.tint(x - q, z - q), land.tint(x + q, z - q), land.tint(x - q, z + q)];
        c.push([16, 8, 0].reduce((s, d) => s | Math.round(t.reduce((m, v) => m + (v >> d & 255), 0) / 5) << d, 0));
      }
    }
    const puts = {}, put = (kind, row) => {
      (puts[kind] ??= []).push(...row);
      if (!l && w.insides[kind]) (puts[kind + " inside"] ??= []).push(...row);
    };
    const covers = plan(w).filter((o) => o.gap[0] > S / FINE);
    if (l >= MELT) for (const o of covers) for (const t of sparse(w, o, box, l)) put(t.kind, t.row);
    for (let b = j * k; b < (j + 1) * k; b++) for (let a = i * k; a < (i + 1) * k; a++) {
      if (l < MELT) for (const o of covers) for (const t of grown(w, o, a, b)) put(t.kind, t.row);
      if (w.fill) put("cell " + a + " " + b, [w.from[0] + (a + 0.5) * w.cell, w.from[1] + (b + 0.5) * w.cell, 0, 1, 0, 0, 0, 0, 0]);
    }
    for (const s of w.sites) if (s.x >= box[0] && s.x < box[2] && s.z >= box[1] && s.z < box[3]) put(s.kind, [s.x, s.z, s.spin, s.scale, 0, 0, 0, 0, fine(s.y ?? land.height(s.x, s.z))]);
    const ways = [];
    for (const line of land.lines) {
      if (line.kind !== undefined) posts(line, box, put);
      const list = line.mat === undefined ? [] : spans(line, box, Math.max(1, k >> 1));
      if (list.length) ways.push({ water: line.type === "river", half: line.half, mat: line.mat, list });
    }
    return { ...head, h, c, ways, puts };
  };

  const cut = (w, eyes, tau) => {
    const out = [], root = [w.top, 0, 0];
    const go = ([l, i, j]) => {
      const S = w.cell * 2 ** l, x = w.from[0] + i * S, z = w.from[1] + j * S;
      if (l > 0) {
        let lo = Infinity, hi = -Infinity;
        for (let b = 0; b < 5; b++) for (let a = 0; a < 5; a++) {
          const y = w.land.sample((i * 4 + a) * 2 ** l * w.quads / 4, (j * 4 + b) * 2 ** l * w.quads / 4);
          [lo, hi] = [Math.min(lo, y), Math.max(hi, y)];
        }
        const mid = [x + S / 2, (lo + hi) / 2, z + S / 2], r = K.V.len([S, S, hi - lo]) / 2 + 15;
        const need = eyes.some((e) => {
          const d = K.V.len([Math.max(x - e[0], 0, e[0] - x - S), Math.max(lo - 5 - e[1], 0, e[1] - hi - 25), Math.max(z - e[2], 0, e[2] - z - S)]);
          const to = K.V.sub(mid, e), far = K.V.len(to), seen = far <= r || Math.acos(API.clamp(K.V.dot(to, e.slice(4, 7)) / far, -1, 1)) <= e[7] + Math.asin(Math.min(1, r / far));
          return d < w.cell * 2 ** l / FINE * e[3] / tau / (seen ? 1 : 6);
        });
        if (need) {
          for (const [a, b] of [[0, 0], [1, 0], [0, 1], [1, 1]]) go([l - 1, i * 2 + a, j * 2 + b]);
          return;
        }
      }
      out.push([l, i, j]);
    };
    go(root);
    return out;
  };

  const tell = (op, tiles, more) => {
    const args = JSON.parse(JSON.stringify({ op, tiles, ...more }));
    K.ready(null, [...new Set(tiles.flatMap((t) => [t.mat, ...(t.ways ?? []).map((x) => x.mat)]))]);
    return engine.call("__world", args);
  };
  const lay = (w, eyes, { tau = 1, most = 3e6 } = {}) => {
    let got;
    for (let k = 0; k < 12; k++, tau *= 1.35) {
      const tiles = cut(w, eyes, tau).map((t) => tile(w, ...t));
      got = tell("lay", tiles, { world: w.name, eyes, tau, most });
      if (!got.over) break;
    }
    w.laid = { tau, tiles: got.tiles, tris: got.tris };
    return got;
  };
  const usual = (w) => {
    const s = w.start ?? {}, far = w.size * 0.55, at = s.eye ?? [-far * 0.3, Math.max(w.height(0, far * 0.6), w.sea ?? 0) + w.size * 0.12, far * 0.6], to = s.look ?? [0, w.height(0, 0), 0];
    return [...at, 720, ...K.V.norm(K.V.sub(to, at)), 1];
  };
  const home = (w) => lay(w, [usual(w)], { tau: 2.5, most: 1.2e6 });
  const flush = K.flush;
  K.flush = (bare) => {
    flush(bare);
    if (!K.worlds.length || asked() || K.testing) return;
    if (engine.call("__asked", null).web) return void engine.call("__world", { op: "here", worlds: K.worlds.map((w) => (w.drawn ??= w.sketch())) });
    for (const w of K.worlds) {
      if (w.laid) continue;
      w.laid = {};
      home(w);
    }
  };
  const develop = K.develop;
  K.develop = () => {
    develop();
    K.worlds.filter((w) => w.staged).forEach(home);
  };
  K.staged = (cams, size) => {
    for (const w of K.worlds) {
      w.staged = true;
      const eyes = cams.map((c) => K.sight(c, size)), got = lay(w, eyes, { most: 6e6, tau: engine.call("__draft", null) ? 2 : 1 });
      engine.call("__echo", w.name + ": " + got.tiles + " tiles for this camera (" + got.levels.map((n, l) => n + " at level " + l).join(", ") + "), " + (got.tris / 1e6).toFixed(2) + "M triangles stored, " + (got.shown / 1e6).toFixed(1) + "M drawn, about " + got.mb + " MB on the graphics card" + (w.laid.tau > 1.01 ? ", detail reduced " + w.laid.tau.toFixed(1) + "×" : ""));
    }
  };

  const end = K.end;
  const job = ({ world, kind }) => {
    const w = K.worlds.find((x) => x.name === world), names = () => engine.call("stage.list", {}).objects.map((o) => o.id);
    if (!w) throw new Error("No world named " + world);
    K.all.forEach((p) => { p.hidden = true; });
    K.film = K.develop = () => {};
    K.manual = true;
    const was = new Set(names()), had = new Set(K.all), made = K.flat(w.recipe(kind)() ?? []);
    const roots = made.length ? made : K.all.filter((p) => !had.has(p) && !p.parent && !p.hidden), crowds = [...K.crowds].filter((c) => !c.added);
    roots.forEach((p) => {
      let q = p;
      while (q.parent) q = q.parent;
      [q.added, q.hidden] = [true, false];
    });
    crowds.forEach((c) => { c.added = true; });
    const pieces = new Set(K.all.filter((p) => p.kind === "mesh").map((p) => p.spec.id));
    names().filter((id) => !was.has(id) && !pieces.has(id)).forEach((id) => API.scene.add(id));
    K.epoch++;
    end();
  };
  K.end = () => {
    const want = asked();
    if (!want) return end();
    if (want.job) return job(want.job);
    if (!K.worlds.length) throw new Error("This script has no world(…). See livwerk help worlds");
  };
  const boxes = (w) => {
    const out = [];
    for (let l = 0; l <= w.top; l++) for (let j = 0, n = 2 ** (w.top - l); j < n; j++) for (let i = 0; i < n; i++) {
      const S = w.cell * 2 ** l, q = 2 ** l * w.quads / 8;
      let lo = Infinity, hi = -Infinity;
      for (let b = 0; b <= 8; b++) for (let a = 0; a <= 8; a++) {
        const y = w.land.sample((i * 8 + a) * q, (j * 8 + b) * q);
        [lo, hi] = [Math.min(lo, y), Math.max(hi, y)];
      }
      const slack = (hi - lo) * 0.15 + 2;
      if (w.sea !== undefined && hi + slack < w.sea - w.deep) continue;
      out.push([l, i, j, Math.round(lo - slack), Math.round(hi + slack)]);
    }
    return out;
  };
  const nearby = (w) => {
    const [x, , z] = w.start?.eye ?? [0, 0, 0], far = (s) => Math.hypot(s.x - x, s.z - z);
    return [...new Set(w.sites.filter((s) => far(s) < 400).sort((a, b) => (b.pad > 0) - (a.pad > 0) || far(a) - far(b)).map((s) => s.kind))].slice(0, 4);
  };
  K.worldAsk = ({ op, world, tiles, boxes: all }) => {
    const w = world == null ? K.worlds[0] : K.worlds.find((x) => x.name === world);
    if (!w) throw new Error("No world named " + world + ". Available: " + K.worlds.map((x) => x.name).join(", "));
    if (op === "plan") return { name: w.name, size: w.size, cell: w.cell, step: w.step, top: w.top, seed: w.seed, sea: w.sea, start: w.start && { eye: w.start.eye, look: w.start.look }, near: nearby(w), kinds: Object.keys(w.kinds), sites: w.sites.filter((s) => s.make).map((s) => s.kind), fill: !!w.fill, texture: w.texture, sketch: w.sketch(), ...(all && { boxes: boxes(w) }) };
    tell("tiles", tiles.map((t) => tile(w, ...t)), { world: w.name });
    return null;
  };
})();

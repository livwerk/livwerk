"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, X, Y, Z, Piece } = K;
  const waters = [], swims = new Map();
  const FPS = 60, G = 9.81;
  const round = (v) => v.map((x) => Math.round(x * 1e5) / 1e5);
  const known = (o, l, who) => {
    const odd = Object.keys(o).find((k) => !l.includes(k));
    if (odd) throw new Error(who + " 不认识 " + odd + ":有 " + l.join("、"));
  };

  const WET = ["depth", "flow", "rough", "foam", "spray", "color", "clear", "chop", "ripple", "cell", "seed", "warm", "port", "mat", "white", "strand", "thread", "veil", "crumb", "gloom", "wake", "brim", "edge", "lift", "skip", "absorb", "scatter", "swell", "rim"];
  const open = () => engine.call("__trial", null);
  API.water = (name, size, o = {}) => {
    if (!open()) throw new Error("water(流动的水)还没开放:静的水面用 slab(…).look({ color: \"#ffffff\", rough: 0.03, clear: 1, ior: 1.33 })");
    if (typeof name !== "string") return API.water("water", name, size);
    known(o, WET, "water");
    const [w, d] = Array.isArray(size) ? size : [size, size], id = K.fresh("_" + name);
    const p = K.make(name, "mesh", { id }, { mat: undefined });
    Object.assign(p, { own: true, redo: ["mesh.plane", { w, d, cuts: [8, 8] }], scan: true, afloat: true, pool: { ...o, size: [w, d] } });
    const mat = K.unique("水");
    p.opts.mat = { mat };
    p.pool.mat = mat;
    const quiet = K.quiet;
    K.quiet = true;
    for (const [n, ior, thru] of [[mat, 1.33, 1], [mat + "珠", 1.2, 0.78]]) API.forge.call("mat.set", { name: n, color: "#ffffff", set: { "surf.rough": 0.03, "surf.transmit": thru, "surf.ior": ior } });
    K.quiet = quiet;
    waters.push(p);
    return p;
  };

  const SWIM = ["swim", "at", "for", "wave", "beat", "coil", "leap", "bob", "roll", "drift"];
  const LEAP = ["at", "up", "far", "spin", "deep", "air", "stiff", "stand"];
  K.swims = (o) => o.swim !== undefined && open();
  K.launch = (list, o) => {
    known(o, SWIM, "go 的 swim");
    for (const l of [].concat(o.leap ?? [])) known(l, LEAP, "swim 的 leap");
    for (const p of list) {
      p.afloat = true;
      swims.set(p, { o, track: null });
    }
  };
  const ease = (u) => u * u * (3 - 2 * u);
  const herm = (a, va, b, vb, len, t) => {
    const u = t / len, u2 = u * u, u3 = u2 * u;
    return (2 * u3 - 3 * u2 + 1) * a + (u3 - 2 * u2 + u) * len * va + (3 * u2 - 2 * u3) * b + (u3 - u2) * len * vb;
  };
  const jump = (l) => {
    const up = l.up ?? 0.4, g = l.air ? 8 * up / l.air ** 2 : G, v = Math.sqrt(2 * g * up), air = 2 * v / g, deep = l.deep ?? Math.min(0.35, up * 0.6), run = Math.max(0.12, 2 * deep / v), dip = 0.55;
    const keys = [[l.at - run - dip, 0, 0], [l.at - run, -deep, 0], [l.at, 0, v], [l.at + air, 0, -v], [l.at + air + run, -deep, 0], [l.at + air + run + 0.9, 0, 0]];
    return {
      air, from: l.at, to: l.at + air, stiff: l.stiff ?? 0.85,
      y(t) {
        if (t <= keys[0][0] || t >= keys[5][0]) return 0;
        if (t >= l.at && t <= l.at + air) return v * (t - l.at) - g / 2 * (t - l.at) ** 2;
        const i = keys.findIndex((k) => k[0] > t);
        const [a, b] = [keys[i - 1], keys[i]];
        return herm(a[1], a[2], b[1], b[2], b[0] - a[0], t - a[0]);
      },
      go: (t) => (l.far ?? 0) / air * ease(API.clamp((t - l.at + 0.35) / 0.35, 0, 1)) * (1 - ease(API.clamp((t - l.at - air) / 0.45, 0, 1))),
      aim: (t, run) => {
        const w = (l.stiff ?? 0.85) * ease(API.clamp((t - l.at + 0.22) / 0.25, 0, 1)) * (1 - ease(API.clamp((t - l.at - air + 0.05) / 0.3, 0, 1)));
        const rise = API.atan2d(v, Math.max(0.01, run + (l.far ?? 0) / air));
        return [w, API.lerp(rise * (1 - 2 * API.clamp((t - l.at) / air, 0, 1)), Math.max(rise, 84), l.stand ?? 0)];
      },
      roll: (t) => (l.spin ?? 0) * ease(API.clamp((t - l.at + 0.1) / (air + 0.2), 0, 1)),
    };
  };
  const trackOf = (p, total) => {
    const s = swims.get(p);
    if (s.track && s.track.total >= total) return s.track;
    const { o } = s, who = K.say(p), { lo, hi } = K.box(p), mid = V.mul(V.add(lo, hi), 0.5), size = V.sub(hi, lo);
    const spots = Array.isArray(o.swim) ? o.swim.map((x) => K.spot(x, "mid0").find(null).p) : null;
    const way = spots ? null : typeof o.swim === "object" ? K.offset(o.swim, () => 0, who + " 的 swim") : null;
    const line = spots ? K.curve([mid, ...spots]) : null;
    const cut = line ? line.slice(1).map((q, i) => V.len(V.sub(q, line[i]))) : null, all = cut?.reduce((a, b) => a + b, 0);
    const long = size.indexOf(Math.max(...size)), axis = [X, Y, Z][long];
    const head = way && V.len([way[0], 0, way[2]]) > 1e-6 ? V.norm([way[0], 0, way[2]]) : line ? V.norm([line[1][0] - line[0][0], 0, line[1][2] - line[0][2]], axis) : axis;
    const at = o.at ?? 0, len = o.for ?? total - at, leaps = [].concat(o.leap ?? []).map(jump), bob = o.bob ?? 0.012, seed = p.name.length * 7 + K.all.indexOf(p) * 13;
    const n = Math.ceil((total + 1.5) * FPS), lead = Math.ceil(1.2 * FPS);
    const along = (s) => {
      let i = 0;
      while (i < cut.length - 1 && s > cut[i]) s -= cut[i++];
      return V.mix(line[i], line[i + 1], Math.min(1, s / (cut[i] || 1)));
    };
    const speed = (t) => (t < at - 1.2 ? 0 : 1) * (way ? V.len(way) / len : line ? all / len : 0);
    const pos = [], roll = [], aim = [];
    let s0 = 0;
    for (let i = -lead; i < 0; i++) s0 -= speed(i / FPS) / FPS;
    let dist = s0;
    for (let i = -lead; i <= n; i++) {
      const t = i / FPS;
      const flat = line ? along(API.clamp(dist, 0, all)) : V.add(mid, V.mul(head, dist));
      const sway = (k, w) => API.sind(360 * (t * w + API.rand(seed + k)));
      const side = V.cross(Y, head);
      const y = leaps.reduce((a, l) => a + l.y(t), 0), quiet = leaps.some((l) => t > l.from - 0.7 && t < l.to + 0.7) ? 0 : 1;
      pos.push(round(V.add(V.add(flat, V.mul(side, (o.drift ?? 0.02) * sway(1, 0.23))), [0, y + (way ? way[1] * API.clamp((t - at) / len, 0, 1) : 0) + quiet * bob * (sway(2, 0.9) + 0.5 * sway(3, 1.7)), 0])));
      roll.push(Math.round((leaps.reduce((a, l) => a + l.roll(t), 0) + (o.roll ?? 4) * sway(4, 0.55)) * 100) / 100);
      const hold = leaps.map((l) => l.aim(t, speed(t))).reduce((a, b) => (b[0] > a[0] ? b : a), [0, 0]);
      const tall = (q) => leaps.reduce((a, l) => a + l.y(q), 0), rise = API.atan2d(tall(t + 0.14) - tall(t - 0.14), 0.28 * Math.max(0.2, speed(t) + leaps.reduce((a, l) => a + l.go(t), 0))), k = API.clamp(hold[0] / 0.85, 0, 1);
      hold[1] = API.lerp(rise, hold[1], k);
      hold[0] = Math.max(Math.min(0.68, ...leaps.map((l) => l.stiff)), hold[0]);
      aim.push(Math.round(hold[0] * 1e4) / 1e4, Math.round(hold[1] * 100) / 100);
      dist += (speed(t) + leaps.reduce((a, l) => a + l.go(t), 0)) / FPS;
    }
    s.track = { total, pos, roll, aim, lead, head, mid, size };
    return s.track;
  };
  K.swimAt = (p, t) => {
    const k = trackOf(p, Math.max(t, swims.get(p).track?.total ?? 0)), q = API.clamp(t * FPS + k.lead, 0, k.pos.length - 1), i = Math.min(Math.floor(q), k.pos.length - 2);
    return { m: [X, Y, Z], t: V.sub(V.mix(k.pos[i], k.pos[i + 1], q - i), k.mid) };
  };
  K.swimming = (p) => swims.has(p);
  K.flow = (total, draft) => {
    let marks = "";
    const bodies = [];
    for (const [p, { o }] of swims) {
      const k = trackOf(p, total), ids = K.leavesOf(p).flatMap((q) => q.ids ?? []), long = Math.max(...k.size), thin = Math.min(...k.size);
      API.forge.call("sim.swim", { ids, fps: FPS, path: k.pos.slice(k.lead), roll: k.roll.slice(k.lead), aim: k.aim.slice(k.lead * 2), head: k.head, wave: o.wave ?? Math.min(long * 0.05, thin * 0.6), beat: o.beat ?? 1.7, coil: o.coil ?? long * 1.15 });
      bodies.push(...ids);
      marks += JSON.stringify([ids, k.pos, k.roll, k.aim, o]);
    }
    const drop = [];
    for (const p of waters.splice(0)) {
      const { size, flow, mat, skip = [], ...rest } = p.pool, f = p.world(), run = flow === undefined ? [0, 0, 0] : K.offset(flow, () => 0, K.say(p) + " 的 flow");
      const tracks = K.tracks(0, total, 30), moving = tracks.flatMap((x) => x.ids).filter((id) => !skip.includes(id));
      const r = API.forge.call("sim.water", { id: p.ids[0], at: f.t, size, flow: [run[0], run[2]], mat, secs: total, bodies: [...bodies, ...moving], tracks, fine: !draft, ...rest });
      marks += r.hash;
      drop.push(r.spray);
    }
    return { mark: marks ? K.short(marks) : "", drop };
  };
  K.short = (s) => {
    let a = 0x811c9dc5, b = 0x9e3779b9;
    for (let i = 0; i < s.length; i++) {
      a = Math.imul(a ^ s.charCodeAt(i), 0x01000193) >>> 0;
      b = Math.imul(b + s.charCodeAt(i), 0x5bd1e995) >>> 0;
    }
    return a.toString(36) + b.toString(36);
  };
})();

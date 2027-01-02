"use strict";
(() => {
  const V = {
    add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
    sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
    mul: (a, k) => [a[0] * k, a[1] * k, a[2] * k],
    had: (a, b) => [a[0] * b[0], a[1] * b[1], a[2] * b[2]],
    dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
    cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
    len: (a) => Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]),
    norm(a, d = [0, 1, 0]) {
      const l = V.len(a);
      return l > 1e-12 ? V.mul(a, 1 / l) : d;
    },
    turn(v, k, deg) {
      const s = API.sind(deg), c = API.cosd(deg);
      return V.add(V.add(V.mul(v, c), V.mul(V.cross(k, v), s)), V.mul(k, V.dot(k, v) * (1 - c)));
    },
    flat: (v, n) => V.sub(v, V.mul(n, V.dot(v, n))),
    mix: (a, b, t) => [0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t),
  };
  const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1];
  const ID = Object.freeze({ m: [X, Y, Z], t: [0, 0, 0], s: 1, flip: false });
  const app = (m, v) => V.add(V.add(V.mul(m[0], v[0]), V.mul(m[1], v[1])), V.mul(m[2], v[2]));
  const back = (m, v) => [V.dot(m[0], v), V.dot(m[1], v), V.dot(m[2], v)];
  const fx = (v) => [-v[0], v[1], v[2]];
  const flipMat = (m) => [V.mul(fx(m[0]), -1), fx(m[1]), fx(m[2])];
  const Fr = {
    ID, app, back,
    dir: (f, v) => app(f.m, f.flip ? fx(v) : v),
    dirBack: (f, v) => (f.flip ? fx(back(f.m, v)) : back(f.m, v)),
    point: (f, v) => V.add(f.t, V.mul(Fr.dir(f, v), f.s)),
    pointBack: (f, p) => V.mul(Fr.dirBack(f, V.sub(p, f.t)), 1 / f.s),
    then(a, b) {
      const m = a.flip ? flipMat(b.m) : b.m;
      return { m: m.map((c) => app(a.m, c)), t: Fr.point(a, b.t), s: a.s * b.s, flip: a.flip !== b.flip };
    },
    inv(f) {
      const m = [0, 1, 2].map((i) => [f.m[0][i], f.m[1][i], f.m[2][i]]);
      const r = { m: f.flip ? flipMat(m) : m, t: [0, 0, 0], s: 1 / f.s, flip: f.flip };
      r.t = V.mul(Fr.point(r, f.t), -1);
      return r;
    },
    basis(y, z) {
      const yy = V.norm(y);
      let zz = V.flat(z, yy);
      if (V.len(zz) < 1e-6) zz = V.flat(Math.abs(yy[2]) < 0.9 ? Z : X, yy);
      zz = V.norm(zz);
      return [V.cross(yy, zz), yy, zz];
    },
    euler(m) {
      const s = -m[0][2];
      const clean = (d) => (Math.abs(d) < 1e-9 ? 0 : d);
      if (Math.abs(s) > 0.9999999) return [clean(API.atan2d(s > 0 ? m[1][0] : -m[1][0], s > 0 ? m[2][0] : -m[2][0])), s > 0 ? 90 : -90, 0];
      return [clean(API.atan2d(m[1][2], m[2][2])), clean(API.asind(API.clamp(s, -1, 1))), clean(API.atan2d(m[0][1], m[0][0]))];
    },
    placed(f, stretch = [1, 1, 1]) {
      const k = V.mul(stretch, f.s);
      return { at: f.t, rot: Fr.euler(f.m), scale: f.flip ? [-k[0], k[1], k[2]] : k };
    },
  };
  const WORDS = { left: X, right: [-1, 0, 0], up: Y, top: Y, down: [0, -1, 0], bottom: [0, -1, 0], front: Z, back: [0, 0, -1], ownLeft: [-1, 0, 0], ownRight: X };
  const wordsOf = (o, who, skip = []) => Object.entries(o ?? {}).filter(([k, v]) => v !== undefined && !skip.includes(k)).map(([k, v]) => {
    if (!WORDS[k]) throw new Error(who + " does not recognize " + k + K.like(k, Object.keys(WORDS)) + ". Directions: left, right, up, down, front, back (as seen facing the part). Use ownLeft and ownRight for the character's left and right");
    return [k, WORDS[k], v];
  });
  const amount = (v, half, who) => {
    if (typeof v === "number" && Number.isFinite(v)) return v;
    if (typeof v === "string" && v.trim().endsWith("%") && Number.isFinite(parseFloat(v))) return parseFloat(v) / 100 * half;
    throw new Error(who + " distance must be in meters or a percentage like \"80%\" (from center to edge), got " + JSON.stringify(v));
  };
  const tangent = (n) => {
    const v = V.norm(Math.abs(n[1]) > 0.999 ? V.flat(n[1] > 0 ? V.mul(Z, -1) : Z, n) : V.flat(Y, n));
    return [V.cross(n, v), v];
  };
  const offset = (o, sup, who, n) => {
    const { u, v, ...words } = o ?? {}, half = (d) => (sup(d) + sup(V.mul(d, -1))) / 2;
    const base = wordsOf(words, who).reduce((s, [, d, x]) => V.add(s, V.mul(d, amount(x, half(d), who))), [0, 0, 0]);
    if (u === undefined && v === undefined) return base;
    if (!n) throw new Error(who + " has no face here. Replace u and v with directions like left and up");
    return tangent(n).reduce((s, d, i) => ([u, v][i] === undefined ? s : V.add(s, V.mul(d, amount([u, v][i], half(d), who)))), base);
  };
  const record = (x) => {
    const p = Object.getPrototypeOf(x);
    return p !== null && Object.getPrototypeOf(p) === null;
  };
  Object.assign(K, { V, Fr, X, Y, Z, WORDS, wordsOf, amount, offset, tangent, record });
})();

"use strict";
(() => {
  const host = (name, args) => engine.call("__" + name, args);
  const f = new Float64Array(1), u = new Uint32Array(f.buffer);
  const high = (x) => {
    f[0] = x;
    return u[1];
  };
  const TO_INT = 6755399441055744, INV = 6.36619772367581382433e-01, P1 = 1.57079632673412561417e+00, P1T = 6.07710050650619224932e-11, P2 = 6.07710050630396597660e-11, P2T = 2.02226624879595063154e-21, P3 = 2.02226624871116645580e-21, P3T = 8.47842766036889956997e-32;
  let a = 0, b = 0;
  const medium = (x, ix) => {
    const n = x * INV + TO_INT - TO_INT, ex = ix >>> 20;
    let r = x - n * P1, w = n * P1T, y = r - w;
    if (ex - (high(y) >>> 20 & 0x7ff) > 16) {
      let t = r;
      w = n * P2;
      r = t - w;
      w = n * P2T - (t - r - w);
      y = r - w;
      if (ex - (high(y) >>> 20 & 0x7ff) > 49) {
        t = r;
        w = n * P3;
        r = t - w;
        w = n * P3T - (t - r - w);
        y = r - w;
      }
    }
    [a, b] = [y, r - y - w];
    return n | 0;
  };
  const less = (x, k) => {
    const z = x - k * P1, y = z - k * P1T;
    [a, b] = [y, z - y - k * P1T];
    return k;
  };
  const cut = (x, ix) => {
    const s = x < 0 ? -1 : 1;
    if (ix <= 0x400f6a7a) return (ix & 0xfffff) === 0x921fb ? medium(x, ix) : less(x, s * (ix <= 0x4002d97c ? 1 : 2));
    if (ix <= 0x401c463b) return ix === 0x4012d97c || ix === 0x401921fb ? medium(x, ix) : less(x, s * (ix <= 0x4015fdbc ? 3 : 4));
    return medium(x, ix);
  };
  const ks = (x, y, whole) => {
    const z = x * x, w = z * z, r = 8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * 2.75573137070700676789e-06) + z * w * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10), v = z * x;
    return whole ? x + v * (-1.66666666666666324348e-01 + z * r) : x - (z * (0.5 * y - v * r) - y - v * -1.66666666666666324348e-01);
  };
  const kc = (x, y) => {
    const z = x * x, w = z * z, r = z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * 2.48015872894767294178e-05)) + w * w * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11)), hz = 0.5 * z, q = 1 - hz;
    return q + (1 - q - hz + (z * r - x * y));
  };
  const far = (n, x) => {
    const r = host("math", [n, x, 0]);
    return r === null ? NaN : r;
  };
  const sin = (v) => {
    const x = Number(v), ix = high(x) & 0x7fffffff;
    if (ix <= 0x3fe921fb) return ix < 0x3e500000 ? x : ks(x, 0, true);
    if (!(ix < 0x413921fb)) return far(0, x);
    const n = cut(x, ix) & 3;
    return n === 0 ? ks(a, b) : n === 1 ? kc(a, b) : n === 2 ? -ks(a, b) : -kc(a, b);
  };
  const cos = (v) => {
    const x = Number(v), ix = high(x) & 0x7fffffff;
    if (ix <= 0x3fe921fb) return ix < 0x3e46a09e ? 1 : kc(x, 0);
    if (!(ix < 0x413921fb)) return far(1, x);
    const n = cut(x, ix) & 3;
    return n === 0 ? kc(a, b) : n === 1 ? -ks(a, b) : n === 2 ? -kc(a, b) : ks(a, b);
  };
  const Y = Math.imul(0x51ed, 0xd8163841) ^ Math.imul(0x2707, 0xcb1ab31f) ^ Math.imul(0x9e37, 0x9e3779b9);
  const rand = (v) => {
    const i = typeof v === "number" && Number.isFinite(v) ? Math.max(-2147483648, Math.min(2147483647, Math.trunc(v))) : 0;
    let h = Math.imul(i, 0x8da6b343) ^ Y;
    h ^= h >>> 16;
    h = Math.imul(h, 0x7feb352d);
    h ^= h >>> 15;
    h = Math.imul(h, 0x846ca68b);
    h ^= h >>> 16;
    return (h >>> 8) / 16777216;
  };
  globalThis.__fast = { sin, cos, rand };
})();

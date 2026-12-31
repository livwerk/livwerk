(fm) => {
  "use strict";
  for (const n of ["sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "tanh", "cbrt", "atan2", "pow"]) {
    const f = fm[n];
    Math[n] = n === "atan2" || n === "pow" ? (x, y) => f(+x, +y) : (x) => f(+x);
  }
  let loading = false;
  let seed = 1;
  const who = () => {
    const was = Error.stackTraceLimit;
    Error.stackTraceLimit = 60;
    const l = new Error().stack.split("\n").filter((l) => l.includes("node_modules"));
    Error.stackTraceLimit = was;
    const m = l.length && /.*node_modules[\\/]((?:@[^\\/]+[\\/])?[^\\/]+)/.exec(l[0]), f = l.length && /^\s*at (.+) \(/.exec(l[l.length - 1]);
    return (m ? "库 " + m[1] : "有个库") + (f ? " 在 " + f[1].replace(/^Object\./, "") + " 里" : " ");
  };
  Math.random = () => {
    if (!loading) throw new Error(who() + "调了 Math.random,每次结果不一样,所以不能用。改法:它收随机函数的,把 rand 传进去:let n = 0,再传 () => rand(n++);不收的,这个函数用不了,只拿库算点,形状自己建:solid(\"名\", { pos, tris })、tube、plate");
    seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
    return seed / 0x80000000;
  };
  const Real = Date;
  const now = () => {
    if (!loading) throw new Error(who() + "读了当前时间,每次结果不一样,所以不能用:把时间当参数传给它");
    return 0;
  };
  globalThis.Date = new Proxy(Real, {
    construct: (t, a, to) => Reflect.construct(t, a.length ? a : [now()], to),
    apply: () => new Real(now()).toString(),
    get: (t, k) => (k === "now" ? now : t[k]),
  });
  Object.defineProperty(Real.prototype, "constructor", { value: globalThis.Date, writable: true, configurable: true });
  for (const n of ["WebAssembly", "SharedArrayBuffer", "Atomics"]) delete globalThis[n];
  globalThis.global = globalThis;
  globalThis.process = { env: { NODE_ENV: "production" }, versions: {} };
  return (on) => void (loading = on);
}

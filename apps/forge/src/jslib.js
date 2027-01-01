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
    return (m ? "Library " + m[1] : "A library") + (f ? " in " + f[1].replace(/^Object\./, "") + " " : " ");
  };
  Math.random = () => {
    if (!loading) throw new Error(who() + "called Math.random, which is nondeterministic. If it accepts a random function, set let n = 0 and pass () => rand(n++). Otherwise use the library only for points and build geometry with solid(\"name\", { pos, tris }), tube or plate");
    seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
    return seed / 0x80000000;
  };
  const Real = Date;
  const now = () => {
    if (!loading) throw new Error(who() + "read the current time, which is nondeterministic. Pass time as a parameter instead");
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

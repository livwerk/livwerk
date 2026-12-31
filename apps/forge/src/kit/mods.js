"use strict";
(() => {
  const K = globalThis.__kit;
  const { Piece } = K, P = Piece.prototype;
  const OPS = ["bend", "twist", "taper", "quads", "wrap", "fillet", "subdivide"], OPT = { bevel: "round", noise: "noise" };
  K.work.subdivide = { say: "细分", run: (id, s) => engine.call("mesh.subdivide", { id, ...s.how }) };
  P.subdivide = function (levels = 1, o = {}) {
    if (!Number.isInteger(levels) || levels < 1 || levels > 4) throw new Error(K.say(this) + " 的 subdivide 写 1 到 4 遍,每遍面数乘 4");
    if (this.ids) throw new Error(K.say(this) + " 已经造出来了:subdivide 要写在出图、build() 之前");
    K.hold(this);
    this.spec = { ...this.spec, steps: [...this.spec.steps, { op: "subdivide", n: 0, how: { levels, smooth: o.smooth ?? true } }] };
    K.touch(this);
    return this;
  };
  for (const op of OPS) {
    const run = P[op];
    P[op] = function (...args) {
      const done = run.apply(this, args), last = this.spec.steps.at(-1);
      if (last.op === op) this.spec = { ...this.spec, steps: [...this.spec.steps.slice(0, -1), { ...last, args }] };
      return done;
    };
  }
  P.bevel = function (r, where) {
    return this.round(r, where);
  };
  const steps = (p) => (p.kind === "csg" ? p.spec.steps : []);
  const kidsAt = (p, i) => steps(p).slice(0, i).reduce((s, x) => s + x.n, 1);
  const core = (p) => { while (p.spec?.chain || p.shell) p = p.kids[0]; return p; };
  const held = (p) => [...steps(p).map((s, i) => ({ name: s.op, value: s.args ?? s.round ?? s.chamfer, on: true, at: i })), ...(p.benched ?? []).map((b) => ({ name: b.step.op, value: b.step.args, on: false, bench: b }))];
  P.modifiers = function () {
    const c = core(this), l = Object.entries(OPT).filter(([, k]) => c.opts[k] !== undefined || c.rested?.[k] !== undefined).map(([name, k]) => ({ name, value: c.opts[k] ?? c.rested[k], on: c.rested?.[k] === undefined }));
    return [...l, ...held(this).map(({ name, value, on }) => ({ name, value, on }))];
  };
  const cut = (p, i) => {
    const l = steps(p), from = kidsAt(p, i), step = l[i], tools = p.kids.slice(from, from + step.n), rest = { steps: l.slice(i + 1), kids: p.kids.slice(from + step.n) };
    p.spec = { ...p.spec, steps: l.slice(0, i) };
    p.kids = p.kids.slice(0, from);
    return { step, tools, rest };
  };
  const join = (p, { steps: l, kids }) => {
    p.spec = { ...p.spec, steps: [...p.spec.steps, ...l] };
    p.kids.push(...kids);
  };
  const ready = (p) => {
    p.open("改修改器");
    K.touch(p);
  };
  const option = (p, name) => {
    const k = OPT[name], c = core(p), handle = {
      get on() { return c.rested?.[k] === undefined; },
      set(v, ...more) { ready(p); if (c.rested) delete c.rested[k]; p[k](v, ...more); return p; },
      disable() { ready(p); if (handle.on) { c.rested = { ...c.rested, [k]: c.opts[k] }; c.opts[k] = k === "round" ? 0 : undefined; } return p; },
      enable() { ready(p); if (!handle.on) { c.opts[k] = c.rested[k]; delete c.rested[k]; } return p; },
      remove() { ready(p); c.opts[k] = k === "round" ? 0 : undefined; if (c.rested) delete c.rested[k]; return p; },
    };
    return handle;
  };
  P.modifier = function (which) {
    const p = this, all = p.modifiers();
    if (OPT[which]) return option(p, which);
    const find = () => {
      const l = held(p), got = typeof which === "number" ? l.filter((x) => x.at === which) : l.filter((x) => x.name === which);
      if (!got.length) throw new Error(K.say(p) + " 没有叫 " + which + " 的修改器:" + (all.length ? "有 " + all.map((x) => x.name).join("、") : "它还没做过 bevel、bend、twist、taper、noise、subdivide、union、subtract 这些"));
      return got.at(-1);
    };
    find();
    return {
      get on() { return find().on; },
      set(...args) {
        const x = find();
        if (!OPS.includes(x.name)) throw new Error(K.say(p) + " 的 " + x.name + " 是布尔:改刀的尺寸用 .inner(名).set({ … })");
        ready(p);
        if (!x.on) this.enable();
        const was = find().value ?? [], { rest } = cut(p, find().at), [a, ...more] = args, old = was[0];
        const turn = x.name === "bend" && typeof a === "number" && old && typeof old === "object" ? Object.fromEntries(Object.entries(old).map(([k, v]) => [k, v * a / Math.hypot(...Object.values(old))])) : a;
        p[x.name](turn, ...(more.length ? more : was.slice(1)));
        join(p, rest);
        return p;
      },
      disable() {
        const x = find();
        if (!x.on) return p;
        ready(p);
        const { step, tools, rest } = cut(p, x.at);
        join(p, rest);
        p.benched = [...(p.benched ?? []), { step, tools, at: x.at }];
        return p;
      },
      enable() {
        const x = find();
        if (x.on) return p;
        ready(p);
        const { step, tools, at } = x.bench, i = Math.min(at, steps(p).length), from = kidsAt(p, i), later = steps(p).slice(i), kids = p.kids.slice(from);
        p.benched = p.benched.filter((b) => b !== x.bench);
        p.spec = { ...p.spec, steps: steps(p).slice(0, i) };
        p.kids = p.kids.slice(0, from);
        join(p, { steps: [step, ...later], kids: [...tools, ...kids] });
        return p;
      },
      remove() {
        const x = find();
        ready(p);
        if (x.on) join(p, cut(p, x.at).rest);
        else p.benched = p.benched.filter((b) => b !== x.bench);
        return p;
      },
    };
  };
})();

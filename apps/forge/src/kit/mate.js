"use strict";
(() => {
  const API = globalThis.__kit.api;
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot, Point, Line, Corner } = K;
  const SAY = { mate: "贴合", align: "对齐", coaxial: "同轴", distance: "相距", angle: "夹角", tangent: "相切", on: "落在", pin: "钉在", hinge: "绕轴转", rail: "沿轨走", even: "等距", gear: "联动", fix: "固定", fit: "塞进", stair: "楼梯接", roof: "盖住", route: "走管" };
  const MORE = { mate: ["gap"], align: ["gap"], coaxial: ["spin"], distance: ["value"], angle: ["value"], tangent: ["gap", "inside"], on: ["gap"], pin: [], hinge: ["range", "value", "gap", "seat"], rail: ["range", "value"], even: ["between"], gear: ["ratio", "base"], fix: [], fit: ["gap", "range", "value"], stair: ["width", "run", "steps", "side", "turn", "guard", "mat", "make"], roof: ["pitch", "eave", "verge", "thick", "shape", "along", "wall", "gutter", "gable", "mat", "make"], route: ["radius", "bend", "clear", "avoid", "loose", "mat", "make"] };
  const MANY = ["even", "fix", "roof"], slid = (r) => r.kind === "rail" || r.kind === "fit";
  const HOW = "{ mate: [垫片.bottom, 法兰.top] }";
  const plain = (x) => !!x && K.record(x);
  const mm = (v) => +(Math.abs(v) * 1000).toPrecision(3) + " 毫米", deg = (v) => +Math.abs(v).toPrecision(3) + " 度";
  const worded = (d) => Object.entries({ 上下: Y, 左右: X, 前后: Z }).find(([, a]) => Math.abs(V.dot(a, d)) > 0.9999)?.[0] ?? "[" + d.map((x) => +x.toFixed(2)).join(", ") + "]";

  const label = K.labelOf = (x) => {
    if (x instanceof Piece) return x.name;
    if (typeof x === "function") return "做出来的件";
    if (x?.tag) return x.piece.name + "." + x.tag;
    if (x instanceof Line || x instanceof Corner) return x.piece.name + "." + x.label + (x.back ? ".far" : "");
    if (x instanceof Spot) return x.piece.name + "." + (x.end !== undefined ? (x.end === 1 ? "tip" : x.end === 0 ? "root" : "along(" + x.end + ")") : x.sky ? "above" : ["top", "bottom", "left", "right", "front", "back"].find((w) => WORDS[w].every((v, i) => v === x.d[i])) ?? "一处") + (x.turns?.length ? ".turn" : "") + (Object.keys(x.off ?? {}).length ? ".slide" : "");
    return Array.isArray(x) ? "[" + x.join(", ") + "]" : Array.isArray(x?.point) ? "[" + x.point.map((v) => +v.toFixed(3)).join(", ") + "]" : String(x);
  };
  const told = K.toldRule = (r) => SAY[r.say ?? r.kind] + " " + (r.kind === "gear" ? r.ends.join(" → ") : r.ends.map(label).join(r.kind === "roof" ? "、" : " ↔ ")) + (r.value !== undefined ? " " + r.value + (r.kind === "distance" || slid(r) ? " 米" : " 度") : "") + (r.gap > 0 || r.gap < 0 ? " 隔 " + r.gap + " 米" : "");

  const read = (raw, i, who) => {
    if (!plain(raw)) throw new Error(who + " 的第 " + (i + 1) + " 条规则写成 " + HOW);
    const kinds = Object.keys(raw).filter((k) => SAY[k]);
    if (kinds.length !== 1) throw new Error(who + " 的第 " + (i + 1) + " 条规则要正好写一种关系(" + Object.keys(SAY).join("、") + "),写成 " + HOW);
    const kind = kinds[0], { [kind]: ends, name, ...more } = raw, odd = Object.keys(more).find((k) => !MORE[kind].includes(k));
    if (odd) throw new Error(who + " 的 " + kind + " 不认识 " + odd + (MORE[kind].length ? ":有 name、" + MORE[kind].join("、") : ""));
    const list = MANY.includes(kind) ? K.flat(ends) : ends;
    if (MANY.includes(kind) && (!list.length || list.some((p) => !(p instanceof Piece)))) throw new Error(who + " 的 " + kind + " 里要写零件:{ " + kind + ": [" + (kind === "roof" ? "墙体" : "零件, …") + "] }");
    if (!Array.isArray(list) || !MANY.includes(kind) && list.length !== 2) throw new Error(who + " 的 " + kind + " 要写两头:{ " + kind + ": [一头, 另一头] }");
    if (["distance", "angle"].includes(kind) && !Number.isFinite(more.value)) throw new Error(who + " 的 " + kind + " 要写 value(" + (kind === "angle" ? "度" : "米") + ")");
    if (more.range && !(Array.isArray(more.range) && more.range.length === 2 && more.range[0] <= more.range[1])) throw new Error(who + " 的 " + kind + " 的 range 写 [最小, 最大]");
    if (kind === "gear" && !Number.isFinite(more.ratio)) throw new Error(who + " 的 gear 写成 { gear: [\"大轮\", \"小轮\"], ratio: -2.5 }:前一个动 1,后一个动 -2.5");
    return { kind, ends: list, name, ...more };
  };

  const bodyOf = (asm, p) => {
    let q = p;
    while (q && q.parent !== asm) q = q.parent;
    if (!q) throw new Error(K.say(p) + " 不在 " + K.say(asm) + " 里:assemble 的第二个参数要把用到的零件都列上");
    return q;
  };
  const rough = (k) => ({ ...Fr.ID, s: k.size, flip: k.flip });
  const turned = (p, d) => { try { const a = K.axisOf(p); return a.r > 0 && !a.round && Math.abs(V.dot(a.d, d)) < 1e-3 && !(K.core(p).opts?.segs < 12); } catch { return false; } };
  const NEED = { mate: "face", hinge: "line", coaxial: "line", rail: "way", tangent: "round" };
  const port = (asm, r, x) => {
    const need = NEED[r.kind], piece = x instanceof Piece ? x : x instanceof Spot ? x.piece : x?.of?.piece, body = piece ? bodyOf(asm, piece) : null, i = body ? asm.kids.indexOf(body) : undefined;
    const put = (kind, p, d, more) => {
      const f = body ? rough(body) : Fr.ID;
      return { body: i, kind, p: Fr.point(f, p), d: V.norm(Fr.dir(f, d ?? Y)), r: 0, ...more, ...(more?.r ? { r: more.r * f.s } : {}) };
    };
    const line = (l, o) => { const g = l.piece.seen(body), q = l.line(); return put(q.round && o ? "point" : "line", Fr.point(g, q.p), Fr.dir(g, q.d), o ? { r: q.r * g.s } : {}); };
    if (x instanceof Piece) {
      if (need === "line" || need === "round" || r.kind === "align") return line(x.axis, need === "round");
      if (r.kind === "on" || r.kind === "distance" && K.axisOf(x).r) return line(x.axis, r.kind === "on");
      throw new Error(K.say(asm) + " 的 " + told(r) + ":要写哪一面、哪条轴,不能只写 " + x.name + "(" + x.name + ".top、.axis、.hole(\"孔#1\")、.edge、.corner)");
    }
    if (x instanceof Line && (need === "face" || need === "way" || r.kind === "align" && r.ends.some((e) => e !== x && !(e instanceof Line))) && x.line().mouth) { const a = x.find(body); return put("face", a.p, a.n); }
    if (x instanceof Line && r.kind === "pin") { const a = x.find(body); return put("point", a.p, a.n); }
    if (x instanceof Line) return line(x, need === "round");
    if (x instanceof Corner) { const a = x.find(body); return put("point", a.p, a.n); }
    if (x instanceof Spot) {
      const a = x.find(body), flat = !x.turns.length && !x.sky && x.end === undefined && x.at === undefined, g = piece.seen(body), n = V.norm(Fr.dir(g, x.d));
      if (x.end !== undefined && r.kind === "mate" && (x.end <= 0 || x.end >= 1)) return put("face", a.p, a.n);
      if (x.end !== undefined || r.kind === "pin") return put("point", a.p, a.n);
      if (flat && V.dot(a.n, n) > 0.9 && turned(piece, x.d)) a.n = n;
      if (flat && V.dot(a.n, n) > 0.9999) a.p = V.add(a.p, V.mul(n, V.dot(g.t, n) + g.s * piece.sup(x.d) - V.dot(a.p, n)));
      return put(r.kind === "on" && x === r.ends[0] ? "point" : "face", a.p, a.n);
    }
    const a = Array.isArray(x) ? { p: x, n: Y } : Array.isArray(x?.point) && !piece ? { p: x.point, n: x.normal ?? Y } : x === API.ground ? { p: [0, 0, 0], n: Y } : K.spot(x, "above").find(body ?? asm);
    return put(Array.isArray(x) ? "point" : "face", a.p, a.n);
  };
  const fits = (asm, r, a, b) => {
    const bad = (t) => { throw new Error(K.say(asm) + " 的 " + told(r) + ":" + t); };
    if (a.body === b.body) bad("两头在同一件上");
    if (r.kind === "mate" && (a.kind !== "face" || b.kind !== "face")) bad("mate 是面贴面,写 .top .bottom .left .right .front .back");
    if (["coaxial", "hinge"].includes(r.kind) && (a.kind !== "line" || b.kind !== "line")) bad(r.kind + " 要两条轴:零件(用它自己的轴)、.axis、.hole(名)、.edge(两面)");
    if (r.kind === "align" && a.kind !== b.kind) bad("align 要同一类:面对面、轴对轴、角对角");
    if (r.kind === "tangent" && a.kind !== "face" && !a.r || r.kind === "tangent" && b.kind !== "face" && !b.r) bad("tangent 要圆的(cyl、ball、rod、孔)碰一个面或另一个圆的");
    if (r.kind === "rail" && (a.kind === "point" || b.kind === "point")) bad("rail 要两个面或两条轴,沿第二个的方向走");
  };

  const checkPins = (asm, pins, rules, from) => {
    if (pins.length < 2) return;
    const moving = new Set(), pairs = new Map();
    rules.forEach(({ a, b }, i) => {
      if (from[i].joint) {
        moving.add(a.body);
        moving.add(b.body);
      }
    });
    const valid = (e) => e.kind === "point" && Number.isInteger(e.body) && !moving.has(e.body) && e.p.every(Number.isFinite);
    const near = 2e-6, limit = Math.SQRT2 * near;
    const pitch = (d) => +((d * 1000).toPrecision(9)) + " 毫米";
    for (const [one, two] of pins) {
      if (!valid(one) || !valid(two)) continue;
      const [a, b] = one.body < two.body ? [one, two] : [two, one];
      const key = a.body + ":" + b.body, prior = pairs.get(key) ?? [];
      for (const [p, q] of prior) {
        const left = V.len(V.sub(a.p, p)), right = V.len(V.sub(b.p, q)), delta = Math.abs(left - right);
        const scale = Math.max(1, V.len(a.p), V.len(b.p), V.len(p), V.len(q));
        if (delta > limit + 32 * Number.EPSILON * scale) {
          throw new Error(K.say(asm) + " 装不上:双点安装孔距不符," + K.say(asm.kids[a.body]) + " 孔距 " + pitch(left) + "," + K.say(asm.kids[b.body]) + " 孔距 " + pitch(right) + ",相差 " + pitch(delta));
        }
      }
      prior.push([a.p, b.p]);
      pairs.set(key, prior);
    }
  };

  const pack = (asm, w) => {
    const pins = [];
    const rules = [], from = [], gears = [], add = (r, a, b, o) => {
      fits(asm, r, a, b);
      const near = (e) => (e.body === undefined ? null : e.d), ref = K.square(...[a, b].map((e) => near(e) ?? e.d)), own = (e) => ref ?? K.square(e.d, e.d) ?? X;
      for (const e of [a, b]) e.x = V.norm(V.flat(own(e), e.d));
      rules.push({ what: r.kind, a, b, gap: r.gap, range: r.range, spin: r.spin, inside: r.inside, sense: asm.mated.sense?.[rules.length], ...o });
      from.push(r);
    };
    for (const r of asm.mated.rules) {
      if (r.kind === "fix" || K.planned(r)) continue;
      if (r.kind === "fit") {
        const [a, b] = K.fitSeat(asm, r, bodyOf, rough), own = { ...r, gap: 0, say: "fit" };
        add({ ...own, kind: "rail" }, a, b, { value: r.joint ? w.values[r.name] : undefined });
        if (!r.joint) add({ ...own, kind: "align" }, { ...a }, { ...b });
        continue;
      }
      if (r.kind === "gear") {
        const [a, b] = r.ends.map((n) => { const i = from.findIndex((q) => q.name === n && q.joint); if (i < 0) throw new Error(K.say(asm) + " 的 gear 里没有叫 " + n + " 的关节:有 " + from.filter((q) => q.joint).map((q) => q.name).join("、")); return i; });
        gears.push({ a, b, ratio: r.ratio, base: r.base ?? 0 });
        continue;
      }
      if (r.kind === "even") {
        if (!Array.isArray(r.between) || r.between.length !== 2) throw new Error(K.say(asm) + " 的 even 要写 between: [这头的面, 那头的面]");
        const [a, b] = r.between.map((x) => port(asm, { ...r, kind: "mate" }, x));
        if (a.body !== b.body) throw new Error(K.say(asm) + " 的 even:between 的两面要在同一件上");
        const d = V.dot(V.sub(b.p, a.p), a.d) < 0 ? V.mul(a.d, -1) : a.d, room = V.dot(V.sub(b.p, a.p), d), thick = r.ends.map((p) => { const q = rough(bodyOf(asm, p)); return (p.sup(Fr.dirBack(q, d)) + p.sup(Fr.dirBack(q, V.mul(d, -1)))) * q.s; }), gap = (room - thick.reduce((s, x) => s + x, 0)) / (r.ends.length + 1);
        if (gap < 0) throw new Error(K.say(asm) + " 的 even:放不下,一共要 " + mm(thick.reduce((s, x) => s + x, 0)) + ",只有 " + mm(room));
        let at = 0;
        r.ends.forEach((p, i) => {
          const q = rough(p), n = V.mul(d, -1), side = Fr.dirBack(q, n);
          at += gap;
          add({ ...r, kind: "align", gap: at, ends: [p, r.between[0]] }, { body: asm.kids.indexOf(bodyOf(asm, p)), kind: "face", p: Fr.point(q, V.mul(side, p.sup(side))), d, r: 0 }, { ...a, d });
          at += thick[i];
        });
        continue;
      }
      const [a, b] = r.ends.map((x) => port(asm, r, x));
      if (r.kind === "pin" && !r.gap && !r.joint) pins.push([a, b]);
      const kind = r.kind === "align" && a.kind === "point" ? "pin" : r.kind;
      if (r.seat && !(Array.isArray(r.seat) && r.seat.length === 2)) throw new Error(K.say(asm) + " 的 hinge 的 seat 写成 [转的那件的端面, 它坐着的面]");
      add({ ...r, kind }, a, b, { value: r.joint ? w.values[r.name] ?? undefined : r.value, ...(r.seat && { inside: true }) });
      if (r.seat) {
        const l = r.seat.map((x) => port(asm, { ...r, kind: "mate" }, x));
        l.forEach((e, i) => { if (Math.abs(V.dot(e.d, [a, b][i].d)) < 0.98) throw new Error(K.say(asm) + " 的 hinge 的 seat 第 " + (i + 1) + " 面不和轴垂直:斜着的轴,.top 是朝天的那面,端面写 .tip(上端)、.root(下端)"); });
        add({ ...r, kind: "on", joint: false, name: undefined, range: undefined, ends: r.seat }, { ...l[0], kind: "point" }, l[1]);
      }
    }
    if (!w.soft) checkPins(asm, pins, rules, from);
    return { rules, from, gears };
  };

  const guess = (asm, me) => {
    const seen = asm.mated.seen;
    if (seen.has(me)) return seen.get(me);
    seen.set(me, rough(me));
    const free = () => {
      let f = me.first.how ? me.first.how(me, rough(me)) : K.origin.rest(me, rough(me));
      for (const n of me.first.nudges) f = n(f);
      return f;
    };
    let f;
    if (me === asm.kids[0] || asm.mated.fixed.has(me)) f = free();
    else try { f = free(); } catch { f = rough(me); }
    seen.set(me, f);
    return f;
  };
  const sizeOf = (asm) => Math.max(...asm.kids.map((k) => Math.max(...K.guessed(() => k.extent)) * k.size));
  const run = (asm, w, more = {}) => {
    const m = asm.mated, { rules, from, gears } = w.packed ?? pack(asm, w), size = w.size ?? sizeOf(asm);
    if (w.packed) rules.forEach((r, i) => { if (from[i].joint) r.value = w.values[from[i].name]; });
    const out = engine.call("__mate", { bodies: w.from.map((f, i) => ({ m: f.m, t: f.t, still: i === 0 || m.fixed.has(asm.kids[i]) })), rules, gears, size, ...more });
    if (out.clash) {
      if (w.soft) return null;
      const off = (g, r) => (g.turn !== undefined ? "差 " + deg(g.turn) : g.far !== undefined ? (["coaxial", "hinge"].includes(r.kind) ? "两轴差 " : "差 ") + mm(g.far) : "") + (g.is !== undefined && g.is !== null && r.value !== undefined ? "(实际 " + +g.is.toFixed(4) + ",要 " + r.value + ")" : "");
      const l = out.clash.map(({ rule, off: g }) => "  " + told(from[rule]) + (g ? ":别的都照办,它" + off(g, from[rule]) : ""));
      throw new Error(K.say(asm) + " 装不上," + (l.length === 1 ? "这一条做不到" : "这 " + l.length + " 条打架,去掉或改掉其中一条就行") + ":\n" + l.join("\n"));
    }
    return { ...out, from };
  };
  const solve = (asm) => {
    const m = asm.mated;
    if (m.now && m.now.stamp === (asm.stamp ?? 0)) return m.now;
    m.seen = new Map();
    let start;
    try {
      start = K.glance(() => asm.kids.map((k) => guess(asm, k)));
    } finally {
      m.seen = null;
    }
    m.sense ??= run(asm, { from: start, values: m.first }).sense;
    const goal = m.goal, values = goal ? Object.fromEntries(goal.hold.map((n) => [n, m.values[n]])) : m.values, w = { from: start, values };
    const pull = goal && [{ body: asm.kids.indexOf(bodyOf(asm, goal.spot.piece ?? goal.spot)), p: Fr.point(rough(bodyOf(asm, goal.spot.piece ?? goal.spot)), K.spot(goal.spot, "mid0").find(bodyOf(asm, goal.spot.piece ?? goal.spot)).p), to: goal.to }];
    if (goal) w.from = run(asm, { from: start, values: m.values }).bodies.map((b, i) => ({ ...start[i], ...b }));
    const out = run(asm, w, pull ? { pull } : {}), at = new Map(out.from.map((r, i) => [r.name, out.values[i]]).filter(([n, v]) => n !== undefined && v !== null));
    return m.now = { stamp: asm.stamp ?? 0, start: w, frames: asm.kids.map((k, i) => ({ ...rough(k), ...out.bodies[i] })), at, miss: out.pull?.[0] ?? 0 };
  };

  const need = (p, what) => {
    if (!p.mated) throw new Error(K.say(p) + " 不是 assemble 装出来的,没有 " + what);
    return p.mated;
  };
  const jointsOf = (m) => m.rules.filter((r) => r.joint);
  const calm = (fn) => K.glance(fn);
  API.assemble = (name, parts, rules, o = {}) => {
    if (typeof name !== "string" || !Array.isArray(rules)) throw new Error("assemble 写成 assemble(名, [零件, …], [规则, …]):第一件不动,别的照规则装上去;规则像 " + HOW);
    const list = K.flat(parts), asm = K.make(name, "group", {}, o), l = K.flat(rules).map((r, i) => read(r, i, K.say(asm)));
    for (const r of l) if (r.kind === "fit" && typeof r.ends[0] === "function") list.push(r.ends[0] = K.fitMade(asm, r));
    asm.adopt(list, "assemble");
    const used = new Set(), fixed = new Set(l.filter((r) => r.kind === "fix").flatMap((r) => r.ends.map((p) => bodyOf(asm, p)))), values = {};
    for (const r of l) {
      if (!["hinge", "rail"].includes(r.kind) && !(r.kind === "fit" && r.range)) continue;
      r.joint = true;
      const first = r.name ?? label(r.ends[0]).split(".")[0];
      let n = first;
      for (let k = 2; used.has(n); k++) n = first + "#" + k;
      r.name = n;
      used.add(n);
      if (r.value !== undefined || r.kind === "fit") values[n] = r.value ?? API.clamp(0, ...r.range);
      delete r.value;
    }
    Object.assign(asm, { mated: { rules: l, fixed, values, first: { ...values }, made: new Map() }, crew: true });
    for (const r of l) if (r.gap < 0) bodyOf(asm, r.ends[0] instanceof Piece ? r.ends[0] : r.ends[0].piece).through = true;
    for (const r of l) if (r.kind === "fit") r.ends[0].afloat = true;
    for (const k of asm.kids) {
      Object.assign(k, { held: asm, first: { how: k.how, nudges: k.nudges }, nudges: [] });
      k.how = (me) => (asm.mated.seen ? guess(asm, me) : solve(me.parent).frames[me.parent.kids.indexOf(me)]);
    }
    for (const r of l) if (!K.planned(r) && r.ends.every((x) => typeof x !== "string")) { const q = r.ends.map((x) => (x instanceof Piece ? x : x?.piece)).filter(Boolean); if (q.length === 2) K.links.push(q); }
    const shy = l.filter((r) => r.joint && r.range && values[r.name] === undefined && !l.some((g) => g.kind === "gear" && g.ends[1] === r.name));
    if (shy.length) calm(() => {
      const now = solve(asm), packed = pack(asm, now.start), size = sizeOf(asm);
      for (const r of shy) {
        const zero = API.clamp(0, ...r.range);
        if (Math.abs(now.at.get(r.name) - zero) < 1e-6) continue;
        try { if (run(asm, { from: now.frames, values: { ...values, [r.name]: zero }, soft: true, packed, size })) values[r.name] = zero; } catch { continue; }
      }
      Object.assign(asm.mated.first, values);
      K.touch(asm);
    });
    if (l.some(K.planned)) K.plan(asm);
    return asm;
  };
  const move = (asm, fn) => {
    if (asm.ids) throw new Error(K.say(asm) + " 已经造出来了:pose、drag 要写在出图、build() 之前");
    fn(asm.mated);
    K.touch(asm);
    asm.kids.forEach((k) => { k.fixed = null; });
    if (asm.mated.made.size) K.plan(asm, true);
  };
  Object.assign(Piece.prototype, {
    pose(o) {
      const m = need(this, "pose"), l = jointsOf(m);
      for (const [n, v] of Object.entries(o)) {
        const r = l.find((x) => x.name === n);
        if (!r) throw new Error(K.say(this) + " 没有叫 " + n + " 的关节:有 " + l.map((x) => x.name).join("、"));
        if (!Number.isFinite(v) || r.range && (v < r.range[0] - 1e-9 || v > r.range[1] + 1e-9)) throw new Error(K.say(this) + " 的 " + n + " 只能 " + (r.range ?? ["任意"]).join(" … ") + (slid(r) ? " 米" : " 度") + ",给的是 " + v);
      }
      move(this, () => { Object.assign(m.values, o); m.goal = null; });
      return this;
    },
    drag(spot, to, { hold = [] } = {}) {
      const m = need(this, "drag"), p = K.glance(() => Fr.pointBack(this.world(), K.spot(to, "mid0").find(null).p));
      if (!(spot instanceof Spot || spot instanceof Piece)) throw new Error(K.say(this) + " 的 drag 写成 .drag(灯头.front, [x, y, z]):拖零件的哪一处,拖到哪");
      move(this, () => { m.goal = { spot, to: p, hold: [].concat(hold) }; });
      const now = calm(() => solve(this));
      return { reached: now.miss < 1e-4, miss: now.miss, joints: this.joints() };
    },
    joints() {
      const m = need(this, "joints"), now = calm(() => solve(this));
      return Object.fromEntries(jointsOf(m).map((r) => [r.name, +now.at.get(r.name).toFixed(4)]));
    },
    free() {
      const m = need(this, "free"), now = calm(() => solve(this)), out = calm(() => run(this, now.start, { free: true })).free;
      const say = (e) => (!e ? null : e.turn ? "绕" + worded(e.turn) + "的轴转" : e.slide ? "沿" + worded(e.slide) + "走" : [e.turns && (e.axis ? "绕" + worded(e.axis) + "的轴转" : "转 " + e.turns + " 个方向"), e.slides && "走 " + e.slides + " 个方向"].filter(Boolean).join("、"));
      const by = new Map();
      this.kids.forEach((k, i) => { const s = say(out.each[i]); if (s) by.set(s + "|" + k.name, [...(by.get(s + "|" + k.name) ?? []), k]); });
      return { count: out.count, loose: out.loose, parts: [...by].map(([s, l]) => ({ part: l[0].name + (l.length > 1 ? "×" + l.length : ""), can: s.split("|")[0] })) };
    },
  });

  K.mateTree = (asm) => {
    const m = asm.mated, now = calm(() => solve(asm)), f = asm.free(), out = [asm.name + "  " + asm.kids.length + " 件," + m.rules.length + " 条规则,剩 " + f.count + " 个自由度" + (f.count > f.loose ? "(关节 " + (f.count - f.loose) + " 个" + (f.loose ? ",没管住的 " + f.loose + " 个)" : ")") : "") + (m.goal && now.miss >= 1e-4 ? ",还差 " + mm(now.miss) + "够不着" : "")];
    const pack2 = (l) => [...l.reduce((s, t) => s.set(t, (s.get(t) ?? 0) + 1), new Map())].map(([t, n]) => t + (n > 1 ? "  ×" + n : ""));
    const bare = (t) => t.replace(/#[^.\s]+/g, "");
    const rows = [...jointsOf(m).map((r) => told({ ...r, value: undefined }) + "  " + r.name + " = " + (+now.at.get(r.name).toFixed(slid(r) ? 4 : 2) || 0) + (slid(r) ? " 米" : " 度") + (r.range ? "(" + r.range.join(" … ") + ")" : "")), ...pack2(m.rules.filter((r) => !r.joint).map((r) => bare(told(r)) + (r.note ? "  " + m.made.get(r).name + ":" + r.note : ""))), ...f.parts.map((p) => "还能动 " + p.part + ":" + p.can)];
    rows.forEach((t, i) => out.push((i === rows.length - 1 ? "└ " : "├ ") + t));
    return out.join("\n");
  };

  K.hinged = (p) => !!p.mated?.rules.some((r) => r.joint);
  K.jointed = (asm) => {
    const m = asm.mated, now = solve(asm), up = asm.kids.map((_, i) => i), root = (i) => (up[i] === i ? i : up[i] = root(up[i]));
    const { rules, from } = calm(() => pack(asm, now.start)), { tied } = calm(() => run(asm, { ...now.start, from: now.frames }, { free: true })).free, crew = (i) => asm.kids.filter((_, k) => root(k) === root(i));
    rules.forEach(({ a, b }, i) => { if (tied[i] && !from[i].joint && a.body !== undefined && b.body !== undefined) up[root(a.body)] = root(b.body); });
    const pair = ({ a, b }) => [a, b].map((e) => (e.body === undefined ? -1 : root(e.body))).sort().join(), have = new Set(rules.filter((_, i) => from[i].joint).map(pair));
    return from.flatMap((r, i) => {
      const { a, b } = rules[i], shut = !r.joint && r.kind === "coaxial" && !tied[i] && !have.has(pair(rules[i]));
      if (shut) have.add(pair(rules[i]));
      if (!r.joint && !shut) return [];
      const f = b.body === undefined ? Fr.ID : now.frames[b.body], at = V.add(f.t, Fr.app(f.m, b.p)), axis = Fr.app(f.m, b.d), v = shut ? 0 : now.at.get(r.name), [lo, hi] = r.range ?? (r.kind === "rail" ? [-1, 1] : [-180, 180]);
      return [{ name: r.name ?? label(r.ends[0]), at, axis, range: [lo - v, hi - v], slide: r.kind === "rail" || undefined, led: !r.range || m.rules.some((g) => g.kind === "gear" && g.ends[1] === r.name) || undefined, mine: crew(a.body), base: b.body === undefined ? [] : crew(b.body) }];
    });
  };
  K.poser = (asm) => {
    const m = asm.mated, now = solve(asm), was = asm.world(), home = Fr.inv(was), back = now.frames.map(Fr.inv), set = m.goal ? {} : m.values, packed = calm(() => pack(asm, now.start)), size = sizeOf(asm);
    const go = (values, from) => { try { return run(asm, { from, values, soft: true, packed, size }); } catch { return null; } };
    return {
      pieces: asm.kids, frames: now.frames, lines: [...m.made].filter(([r]) => r.tied?.length).map(([r, k]) => ({ piece: k, ends: r.tied.map((e) => asm.kids.indexOf(e)) })), value: (n) => now.at.get(n), range: (n) => { const r = jointsOf(m).find((x) => x.name === n); return r.range ?? (slid(r) ? [-1, 1] : [-180, 180]); },
      at(values, from) { const out = go({ ...set, ...values }, from) ?? go(values, from); return out && now.frames.map((f, i) => ({ ...f, ...out.bodies[i] })); },
      move: (frames) => frames.map((f, i) => Fr.then(Fr.then(was, Fr.then(f, back[i])), home)),
    };
  };
})();

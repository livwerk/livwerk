"use strict";
(() => {
  const { V, Fr, Piece } = K;
  const EPS = 1e-7;
  const same = (a, b) => a.every((x, i) => Math.abs(x - b[i]) < EPS);
  K.extractCode = (who) => {
    const top = API.scene.get(who), out = [], mats = new Map(), parts = new Set(), warn = [];
    const say = (...l) => l.forEach((x) => out.push(x));
    const val = (v) => {
      if (typeof v === "number") return say({ n: +v.toFixed(6) });
      if (typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v)) return say({ c: v });
      if (v === null || ["string", "boolean"].includes(typeof v)) return say(JSON.stringify(v));
      if (Array.isArray(v)) {
        say("[");
        v.forEach((x, i) => { if (i) say(", "); val(x); });
        return say("]");
      }
      if (typeof v === "function" || v instanceof Piece) throw new Error("Cannot extract: depends on " + (typeof v === "function" ? "a custom function" : "another part: " + v.name));
      say("{ ");
      Object.entries(v).filter(([, x]) => x !== undefined).forEach(([k, x], i) => { if (i) say(", "); say((/^[a-z_$][\w$]*$/i.test(k) ? k : JSON.stringify(k)) + ": "); val(x); });
      say(" }");
    };
    const skin = (p) => {
      const c = p.stock;
      if (c) {
        const cut = c.stock ? c : c.cut(), { kind, spec } = cut.stock;
        say(kind + "(");
        val(spec);
        say(").cut(");
        if (Object.keys(cut.how).length) val(cut.how);
        say(")");
        for (const [k, v] of Object.entries(cut.finish)) { say("." + k + "("); val(v); say(")"); }
        return true;
      }
      const m = p.opts.mat;
      if (m == null) return false;
      const id = K.paint(m), spec = K.specOf(id);
      if (!spec) {
        warn.push(p.name + " uses a photographic asset; material omitted");
        return false;
      }
      if (!mats.has(id)) {
        const word = String(spec.name ?? "").replace(/[^a-z0-9]/gi, "") || "look", used = new Set([...mats.values()].map((x) => x.name));
        let name = word[0].toLowerCase() + word.slice(1), n = 2;
        if (/^\d/.test(name)) name = "look" + name;
        for (const base = name; used.has(name) || API[name] !== undefined; ) name = base + n++;
        mats.set(id, { name, spec: Object.fromEntries(Object.entries(spec).filter(([, x]) => x !== undefined)) });
      }
      say({ m: mats.get(id).name });
      return true;
    };
    const extra = (p, more = {}) => {
      const o = { ...more };
      if (p.key !== undefined) o.key = p.key;
      if (p.tagged?.length) o.tags = p.tagged;
      if (p.afloat) o.float = true;
      if (p.through) o.through = true;
      return o;
    };
    const options = (p, o, first) => {
      const l = Object.entries(o).filter(([, v]) => v !== undefined), wears = p.stock || p.opts.mat != null;
      if (!l.length && !wears) return false;
      if (!first) say(", ");
      say("{ ");
      l.forEach(([k, v], i) => { if (i) say(", "); say(k + ": "); val(v); });
      if (wears) {
        const at = out.length;
        say((l.length ? ", " : "") + "mat: ");
        if (!skin(p)) out.splice(at);
      }
      say(" }");
      return true;
    };
    const placed = (f) => {
      const at = f.t.map((x) => +x.toFixed(6)), still = same(f.t, [0, 0, 0]), flat = same(f.m[1], [0, 1, 0]) && same(f.m[2], [0, 0, 1]);
      if (f.flip) say(".mirror()");
      if (Math.abs(f.s - 1) > EPS) { say(".grow("); val(f.s); say(")"); }
      say(".frame({");
      const l = [...(still ? [] : [["at", at]]), ...(flat ? [] : [["up", f.m[1]], ["front", f.m[2]]])];
      l.forEach(([k, v], i) => { say((i ? ", " : " ") + k + ": "); val(v); });
      say(l.length ? " })" : "})");
    };
    const shape = (p) => {
      const b = p.born;
      if (!b) throw new Error("Cannot extract: " + K.say(p) + " was not made by a shape function (scan or mesh built directly with livwerk.*)");
      const main = K.first[b.title], o = { ...(main ? { [main]: b.args[0], ...b.args[1] } : b.args[0]) };
      for (const k of ["mat", "key", "tags", "float", "through"]) delete o[k];
      if (main === "path" && p.path) {
        if (p.opts.over) Object.assign(o, { path: p.path(), curve: false, over: undefined, lift: undefined });
        else o.path = (p.raw ?? o.path).map((x) => (Array.isArray(x) ? x : K.spot(x, "mid0").find(p.parent).p));
      }
      for (const k of ["round", "noise"]) if (p.opts[k] !== undefined && !p.opts.edge) o[k] = p.opts[k];
      say(b.title + "(" + JSON.stringify(p.name) + ", ");
      options(p, extra(p, o), true) || say("{}");
      say(")");
      if (p.opts.edge) {
        const words = p.opts.edge.face.map((d) => Object.keys(K.WORDS).find((w) => !w.startsWith("own") && same(K.WORDS[w], d)));
        say(".round(");
        val(p.opts.round);
        say(", " + JSON.stringify([...words, ...(p.opts.edge.along.length ? ["upright"] : [])]) + ")");
      }
      if (p.stretch.some((k) => k !== 1)) { say(".grow("); val(p.stretch); say(")"); }
    };
    const step = (p, s, tools) => {
      if (["union", "subtract", "intersect"].includes(s.op)) {
        say("." + s.op + "(");
        tools.forEach((t, i) => { if (i) say(", "); whole(t, t.local()); });
        const o = Object.fromEntries(["round", "chamfer", "blend", "cell", "relax", "crease"].filter((k) => s[k] !== undefined).map((k) => [k, s[k]]));
        if (Object.keys(o).length) { say(", "); val(o); }
        return say(")");
      }
      if (s.op === "wrap") return warn.push(K.say(p) + ": attachment to another part omitted");
      say("." + s.op + "(");
      const l = s.op === "fillet" ? [s.how.r, s.how.at] : s.args ?? [];
      l.filter((x) => x !== undefined).forEach((x, i) => { if (i) say(", "); val(x); });
      say(")");
    };
    const body = (p) => {
      if (p.unit && K.modelOf(p.unit) && p !== top) {
        parts.add(p.unit.id);
        say({ part: p.unit.id }, "(");
        val(p.unit.params);
        return say(")");
      }
      if (p.kind === "group") {
        say("group(" + JSON.stringify(p.name) + ", [\n");
        p.kids.filter((k) => !k.hidden).forEach((k) => { say("  "); whole(k, k.local()); say(",\n"); });
        say("]");
        options(p, extra(p));
        return say(")");
      }
      if (p.kind !== "csg") return shape(p);
      const steps = p.spec.steps;
      let at = 1;
      if (p.spec.chain) {
        body(p.kids[0]);
        say(".frame({})");
        for (const s of steps) { step(p, s, p.kids.slice(at, at + s.n)); at += s.n; }
        if (p.opts.mat != null) { say(".look("); if (!skin(p)) say("{}"); say(")"); }
        return;
      }
      const [first, ...rest] = steps, l = p.kids.slice(0, 1 + first.n);
      say(first.op + "(" + JSON.stringify(p.name));
      l.forEach((k) => { say(", "); whole(k, k.local()); });
      options(p, extra(p, Object.fromEntries(["round", "chamfer", "blend", "cell", "relax", "crease"].filter((k) => first[k] !== undefined).map((k) => [k, first[k]]))));
      say(")");
      at = 1 + first.n;
      for (const s of rest) { step(p, s, p.kids.slice(at, at + s.n)); at += s.n; }
    };
    const whole = (p, f) => {
      if (p.shell) return whole(p.kids[0], Fr.then(f, p.kids[0].local()));
      body(p);
      placed(f);
    };
    return K.glance(() => {
      body(top);
      const spots = Object.entries(top.spots ?? {}).map(([k, s]) => [k, s.find(top).p]), low = top.foot([0, 1, 0]);
      for (const [k, at] of [...spots, ...(spots.some(([n]) => n === "bottom") ? [] : [["bottom", low]])]) { say(".anchor(" + JSON.stringify(k) + ", "); val(at); say(")"); }
      return { out, mats: [...mats.values()], parts: [...parts], warn, name: top.name, width: top.extent[0], tags: top.tagged ?? [], count: V.len(top.extent) > 0 ? 1 : 0 };
    });
  };
})();

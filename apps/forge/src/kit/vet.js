"use strict";
(() => {
  const { Piece } = K, defs = K.defs;
  const plain = (x) => x !== null && typeof x === "object" && !Array.isArray(x) && !(x instanceof Piece) && K.record(x);
  const FIRST = { ball: "radius", box: "size", lathe: "profile", plate: "outline", slab: "outline", limb: "path", tube: "path", ribbon: "path", loft: "sections", sheet: "lines", fill: "edges", words: "text", cloth: "size", panel: "base", dent: "base", press: "outline", fruit: "outline" };
  K.first = FIRST;
  const fits = (t, v) => {
    if (t === "*" || v === undefined || K.ghost && (v === K.ghost || Number.isNaN(v))) return true;
    if (t === "n") return typeof v === "number" && Number.isFinite(v);
    if (t === "s") return typeof v === "string";
    if (t === "b") return typeof v === "boolean";
    if (t === "fn") return typeof v === "function";
    if (t === "%") return typeof v === "string";
    if ("l" in t) return v === t.l;
    if (t.o) return t.o.some((x) => fits(x, v));
    if (t.a) return Array.isArray(v) && v.every((x) => fits(t.a, x));
    if (t.t) return Array.isArray(v) && v.length === t.t.length && t.t.every((x, i) => fits(x, v[i]));
    if (t.m) return v !== null && typeof v === "object" && !Array.isArray(v) && Object.entries(t.m).every(([k, [must, x]]) => (v[k] === undefined ? !must : fits(x, v[k])));
    return true;
  };
  const spoken = (t, deep = 0) => {
    if (typeof t === "string") return { n: "a number", s: "a string", b: "true / false", fn: "a function", "%": "\"80%\"" }[t] ?? "…";
    if ("l" in t) return JSON.stringify(t.l);
    if (t.o) return [...new Set(t.o.map((x) => spoken(x, deep)))].slice(0, 8).join(" | ");
    if (t.a) return "[" + spoken(t.a, deep + 1) + ", …]";
    if (t.t) return "[" + t.t.map((x) => spoken(x, deep + 1)).join(", ") + "]";
    return deep > 1 ? "{…}" : "{ " + Object.entries(t.m).slice(0, 6).map(([k, [must, x]]) => k + (must ? ": " : "?: ") + spoken(x, deep + 1)).join(", ") + " }";
  };
  const astray = (t, v, at) => {
    const list = Array.isArray(v) && (t.o ?? [t]).find((x) => x.a), i = list ? v.findIndex((x) => !fits(list.a, x)) : -1;
    return i < 0 ? at + " requires " + spoken(t) + ", got " + shown(v) : astray(list.a, v[i], at + "[" + i + "]");
  };
  const shown = (v) => {
    const s = typeof v === "function" ? "a function" : v instanceof Piece ? K.say(v) : JSON.stringify(v) ?? String(v);
    return s.length > 48 ? s.slice(0, 47) + "…" : s;
  };
  const apart = (a, b) => {
    let row = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) row = row.reduce((l, up, j) => [...l, j ? Math.min(l[j - 1] + 1, up + 1, row[j - 1] + (a[i - 1] !== b[j - 1])) : i], []);
    return row[b.length];
  };
  const near = K.nearWord = (w, list) => {
    const sorted = (s) => [...s.toLowerCase()].sort().join(""), [best] = list.map((x) => [sorted(w) === sorted(x) && [...w].filter((c, i) => c.toLowerCase() !== x[i].toLowerCase()).length < 3 ? 1 : apart(w.toLowerCase(), x.toLowerCase()), x]).sort((a, b) => a[0] - b[0]);
    return best && best[0] <= Math.max(1, Math.floor(w.length / 3)) ? best[1] : list.find((x) => x.length > 2 && (w.startsWith(x) || x.startsWith(w)));
  };
  K.like = (w, list) => { const l = near(w, list); return l && l !== w ? " (did you mean " + l + "?)" : ""; };
  K.known = (o, list, who, options = "Options: " + list.join(", ")) => {
    const odd = Object.keys(o ?? {}).filter((k) => !list.includes(k));
    if (odd.length) throw new Error(who + " does not recognize " + odd.map((k) => k + K.like(k, list)).join(", ") + ". " + options);
  };
  const NOTE = { r: "radius", h: "height", w: "width", t: "thick", color: "mat: { color }", colour: "mat: { color }", rough: "mat: { rough }", metal: "mat: { metal }", glow: "mat: { glow }", sheen: "mat: { sheen }", alpha: "mat: { alpha }", glass: "of: \"glass\"", material: "mat", position: "use .at([x, y, z]) for placement", at: "use .at([x, y, z]) for placement", rotation: "use spin or lean when placing", segments: "segs", bevel: "round", points: "path or outline", thickness: "thick or depth", closed: "loop", smooth: "curve: true" };
  K.vet = (title, name, o, skip = []) => {
    const def = defs[title];
    if (!def) return;
    const who = title + (name ? " “" + name + "”" : ""), all = Object.keys(def.keys);
    const odd = def.keys["*"] ? [] : Object.keys(o).filter((k) => !def.keys[k] && !skip.includes(k)), hint = odd.map((k) => NOTE[k] ?? (typeof Piece.prototype[k] === "function" ? "a method, chain it as ." + k + "(…)" : near(k, all))), told = odd.map((k, i) => "has no option " + k + (hint[i] ? " (did you mean " + hint[i] + "?)" : ""));
    if (odd.length) told.push("Options: " + all.filter((k) => !def.keys.mat || def.own.includes(k) || !defs.box.keys[k]).join(", ") + (def.keys.mat ? "; common options: of mat round segs key tags float" : "") + ". See help " + title);
    const lost = def.own.filter((k) => def.keys[k][0] && o[k] === undefined && !hint.includes(k)).map((k) => "is missing " + k + "; expected " + spoken(def.keys[k][1]));
    const wrong = Object.entries(o).filter(([k, v]) => def.keys[k] && !fits(def.keys[k][1], v)).map(([k, v]) => astray(def.keys[k][1], v, k));
    if (odd.length + lost.length + wrong.length) throw new Error(who + " " + [...wrong, ...lost, ...told].join(". "));
  };
  const RAW = ["pos", "tris", "uv", "color", "nrm"];
  const known = (title, name, p, args) => {
    if (p instanceof Piece && !K.sealed(p)) K.core(p).born ??= { title, name, args, own: defs[title].own };
    return p;
  };
  const adapt = (title, make) => {
    const main = FIRST[title];
    return (...args) => {
      const name = typeof args[0] === "string" && (title !== "solid" || args.length > 1 && typeof args[1] !== "string" && args[1] !== undefined) ? args.shift() : null, head = name === null ? [] : [name], [x, o] = args;
      if (title === "solid") {
        if (!plain(x) || !x.pos) return make(...head, ...args);
        const all = { ...x, ...o };
        K.vet(title, name, all);
        return known(title, name, make(...head, Object.fromEntries(RAW.filter((k) => all[k] !== undefined).map((k) => [k, all[k]])), Object.fromEntries(Object.entries(all).filter(([k]) => !RAW.includes(k)))), [all]);
      }
      if (!main) {
        if (plain(x)) K.vet(title, name, x);
        return known(title, name, make(...head, ...args), [plain(x) ? x : {}]);
      }
      const whole = plain(x) && (main in x || o === undefined);
      const all = whole ? { ...x, ...o } : { [main]: x, ...o };
      if (whole || title !== "tube" && title !== "ribbon" && title !== "limb") K.vet(title, name, all);
      const { [main]: size, ...rest } = all;
      return known(title, name, make(name ?? title, size, rest), [size, rest]);
    };
  };
  K.adaptAll = () => {
    for (const [title, def] of Object.entries(defs)) {
      const make = API[title];
      if (typeof make !== "function") continue;
      if (def.shape) API[title] = adapt(title, make);
      else API[title] = (...args) => {
        const o = args[def.at];
        if (plain(o)) K.vet(title, null, o);
        return make(...args);
      };
    }
  };
})();

"use strict";
(() => {
  const INNER = { weave: "For fabric use part.material = fabric({ thread: 1.6 }).cut()", fiber: "Use wood({ … }).cut(), bark({ … }).cut() or metal({ … }).cut().brush() for brushed metal. For other streaks use noise: [width, length]", grain: "Use hide({ grain: 1.4 }).cut() for leather or rock({ grain: 2 }).cut() for stone. For other spots use noise", crack: "Use bark({ … }).cut() for bark or rock({ … }).cut() for stone", hide: "Use hide({ grain: 1.4 }).cut() or mat.leather() for leather", cement: "Use mat.concrete() for concrete", ripple: "Use mat.water({ ripple: 0.5 }) for water" }, OPEN = ["noise", "grid"], TILE = [...OPEN, ...Object.keys(INNER)], SHAPES = [...OPEN, "drip"], PLACE = ["top", "foot", "hollow", "edge"];
  const WHOLE = { metal: "surf.metal", rough: "surf.rough", coat: "surf.coat", coat_rough: "surf.coat_rough", clear: "surf.transmit", ior: "surf.ior", soft: "surf.trans", aniso: "surf.aniso", coat_even: "surf.coat_even" }, TINT = { sheen: "surf.sheen", soft_color: "surf.trans_color" };
  const SPEC = ["name", "color", ...Object.keys(WHOLE), ...Object.keys(TINT), "alpha", "glow", "strand", "two_sided", "image", "on", "tile", "seed", "size", "each", "one", "game", "kind"], ONLY = { aniso: "For elongated highlights use metal({ … }).cut().brush() or fabric({ … }).cut().polish(0.9)", coat_even: "For an even clear coat use fabric({ … }).cut().coat()", twill: "Use fabric({ twill: 2 }) for twill" }, LAYER = ["color", "mix", "bump", "rough", "metal", "amount", "gap", "shift", "twill", "vary", "turn", "seed"];
  const PLAIN = { name: "默认", color: "#b9bab6", rough: 0.55 };
  const HOW = "look({ color: \"#c9a56a\", rough: 0.6 }); add on: [{ noise: 40, color: \"#8a6a3c\", mix: 0.5 }] for texture (mm). Use stock for wood, stone, fabric, leather or metal (help kit stock). For realism, import m from \"asset:name\" then use .look(m)";
  const plain = (x) => x && K.record(x);
  const made = new Map(), known = new Map();
  K.worn = new Map();

  const color = (c, who) => {
    if (typeof c === "string" && /^#[0-9a-f]{3}$/i.test(c)) return "#" + [...c.slice(1)].map((x) => x + x).join("");
    if (typeof c === "string" && /^#[0-9a-f]{6}$/i.test(c) || Array.isArray(c) && c.length === 3 && c.every(Number.isFinite)) return c;
    throw new Error(who + " color must be \"#c9a56a\" or [r, g, b] (0 … 1), got " + JSON.stringify(c));
  };
  const open = (l, i) => {
    const was = plain(l) && Object.keys(INNER).find((k) => l[k] !== undefined);
    if (was) throw new Error("on layer " + (i + 1) + " does not support " + was + ": " + INNER[was]);
    if (l?.twill !== undefined) throw new Error("on layer " + (i + 1) + " does not support twill: " + ONLY.twill);
  };
  const layer = (l, i) => {
    const who = "on layer " + (i + 1);
    if (!plain(l)) throw new Error(who + " expects { shape: millimeters, color, mix, bump, … }. Shapes: " + SHAPES.join(", "));
    const shape = [...SHAPES, ...Object.keys(INNER)].filter((s) => l[s] !== undefined), spots = PLACE.filter((s) => l[s] !== undefined), odd = Object.keys(l).find((k) => ![...SHAPES, ...Object.keys(INNER), ...PLACE, ...LAYER, "from", "off"].includes(k));
    if (odd) throw new Error(who + " does not recognize " + odd + ". Shapes: " + SHAPES.join(", ") + "; placement: " + PLACE.join(", ") + "; other options: " + LAYER.join(", ") + ", from, off");
    if (shape.length > 1 || !shape.length && !spots.length) throw new Error(who + " requires one shape (" + SHAPES.join(", ") + ") or a placement: top (angle from up in degrees), foot (mm from base), hollow (recess width) or edge (edge width)");
    const size = shape.length ? l[shape[0]] : undefined, nums = [].concat(size ?? 1);
    if (nums.length > 2 || !nums.every((x, i) => x > 0 || i && x === 0 && shape[0] === "grid")) throw new Error(who + " " + shape[0] + " expects millimeters or [width, length]");
    for (const k of spots) if (!(Number.isFinite(l[k]) && l[k] > 0)) throw new Error(who + " " + k + " requires a positive number (" + (k === "top" ? "degrees" : "mm") + ")");
    if (l.from !== undefined && shape[0] !== "drip") throw new Error(who + ": from is for drip. Specify the parts whose edges the water drips from");
    const out = { shape: shape[0], size: nums };
    for (const k of [...PLACE, ...LAYER]) if (l[k] !== undefined) out[k] = l[k];
    if (l.color !== undefined) out.color = Array.isArray(l.color) && !l.color.every(Number.isFinite) ? l.color.map((c) => color(c, who)) : color(l.color, who);
    if (l.from !== undefined) out.from = [].concat(l.from).map(String);
    return out;
  };
  const placed = (l) => PLACE.some((k) => l[k] !== undefined), tiled = (l) => TILE.includes(l.shape) && !placed(l);
  const lin = (c) => (typeof c === "string" ? [1, 3, 5].map((i) => (parseInt(c.slice(i, i + 2), 16) / 255) ** 2.2) : c);
  K.linear = (c, who) => lin(color(c, who));
  const shine = (glow, own = "#ffffff") => {
    if (Array.isArray(glow) && glow.length === 2) throw new Error("glow now takes named arguments. Use glow: " + K.lit({ color: glow[0], power: glow[1] }));
    const { temperature, color: c = temperature ? K.kelvin(temperature) : own, power = 3 } = plain(glow) ? glow : { color: glow };
    return lin(color(c, "glow")).map((x) => x * power);
  };
  const hush = (fn) => {
    const quiet = K.quiet;
    K.quiet = true;
    try {
      return fn();
    } finally {
      K.quiet = quiet;
    }
  };
  const call = (n, a) => API.forge.call(n, Object.fromEntries(Object.entries(a).filter(([, v]) => v !== undefined)));
  const shared = new Map();
  const sharing = ({ name, color, ...spec }, over) => {
    const on = [].concat(spec.on ?? []);
    return !over && on.length && on.every((l) => l.color === undefined && TILE.some((s) => l[s] !== undefined) && !placed(l)) ? "_" + K.short(JSON.stringify(spec)) : undefined;
  };
  const pic = (path) => {
    const id = "图 " + path;
    if (!pics.has(id)) pics.add(id) && call("tex.load", { id, path, max: 2048 });
    return id;
  };
  const pics = new Set();
  const paint = (id, over, spec, reach) => {
    const on = [].concat(spec.on ?? []).map(layer), cloud = (l) => l.shape === "noise" && l.bump === undefined && !Array.isArray(l.color), solid = !over && on.some((l) => !tiled(l)) && on.filter(tiled).every(cloud);
    const flat = solid ? [] : on.filter(tiled), extra = on.filter((l) => !flat.includes(l));
    const seed = spec.seed ?? parseInt(K.short(id).slice(0, 5), 36) % 10007, draft = engine.call("__draft", null);
    const set = Object.fromEntries(Object.entries(WHOLE).filter(([k]) => spec[k] !== undefined).map(([k, to]) => [to, spec[k]]));
    for (const [k, to] of Object.entries(TINT)) if (spec[k] !== undefined) set[to] = k === "sheen" && typeof spec[k] === "number" ? [spec[k], spec[k], spec[k]] : lin(color(spec[k], k));
    if (spec.aniso && flat.some((l) => ["weave", "fiber"].includes(l.shape))) set["surf.aniso_map"] = 1;
    if (spec.glow !== undefined) {
      set["surf.emit_rgb"] = shine(spec.glow, spec.color);
    }
    for (const k of Object.keys(spec)) if (k.includes(".")) set[k] = spec[k];
    const px = spec.size ?? (K.near ? Math.min(2048, K.side ?? 2048) : undefined);
    const build = (name, layers, plain) => {
      const r = call("tex.surface", { id: name, over, bricks: extra.some((l) => l.edge !== undefined) || undefined, color: plain ? undefined : spec.color, plain, rough: spec.rough ?? (over ? undefined : PLAIN.rough), metal: spec.metal, tile: spec.tile, reach, seed: plain ? spec.seed ?? 1 : seed, near: K.near, size: draft ? 512 : px, layers: layers.map((l) => Object.fromEntries(Object.entries(l).filter(([k]) => !PLACE.includes(k)))) });
      for (const f of draft || spec.kind ? [] : r?.faint ?? []) engine.call("__warn", "“" + id + "” layer " + f.shape + " will fade. Each tile spans " + r.tile.map((x) => +x.toFixed(3)).join(" × ") + " m; features below " + +f.finest_mm.toFixed(2) + " mm are not visible. Use tile: " + +f.tile_m.toFixed(3) + (f.because === f.layer ? "" : " or reduce the " + f.because_shape + " layer"));
      return r;
    };
    const { "surf.rough": rough, "surf.metal": metal, ...rest } = set, both = { kind: spec.strand ? "hair" : undefined, two_sided: spec.two_sided ?? (spec.strand || undefined), game: spec.game };
    if (flat.length) {
      const same = sharing(spec, over);
      if (same && !shared.has(same)) shared.set(same, build(same, flat, true)?.lift);
      if (same) call("mat.tint", { name: id, from: same, color: spec.color, lift: shared.get(same) });
      else build(id, flat);
      if (Object.keys(rest).length || both.kind || both.two_sided || both.game) call("mat.set", { name: id, set: rest, ...both });
    } else if (over) build(id, []);
    else call("mat.set", { name: id, color: spec.color ?? (spec.image ? "#ffffff" : PLAIN.color), tex: spec.image && pic(spec.image), ...both, set: { "surf.rough": PLAIN.rough, ...(spec.strand ? { "surf.metal": 0.3 } : {}), ...set } });
    if (spec.alpha !== undefined) call("mat.tint", { name: id, from: id, alpha: spec.alpha });
    if (extra.length) {
      const layers = extra.map((l, i) => {
        const mat = TILE.includes(l.shape) && (l.shape !== "noise" || l.bump !== undefined || Array.isArray(l.color?.[0]) || typeof l.color === "object" && typeof l.color[0] === "string") ? id + "·" + (i + 1) : undefined;
        if (mat) build(mat, [...flat, l]);
        return { ...l, mat, seed: l.seed ?? seed + i * 101, seams: l.hollow !== undefined && flat.some((q) => ["grid", "weave", "crack"].includes(q.shape)) || undefined };
      });
      K.worn.set(id, { layers, size: draft ? 512 : spec.size && Math.min(spec.size, 4096) });
    }
  };
  const textured = (spec, over) => over !== undefined || [].concat(spec.on ?? []).map(layer).some(tiled);
  const waiting = new Map();
  K.ready = (roots, args) => {
    if (!waiting.size && roots) {
      const prime = (p) => {
        if (K.sealed(p)) K.fixed(p);
        else if (p.kind === "group") p.kids.forEach(prime);
      };
      roots.forEach(prime);
    }
    if (!waiting.size) return;
    const far = {}, seek = (p) => {
      if (K.fixed(p)) {
        for (const [m, x] of Object.entries(K.sizes(p))) if (waiting.has(m)) far[m] = Math.max(far[m] ?? 0, x * p.world().s);
        return;
      }
      if (p.kids.length && p.kind === "group") return p.kids.forEach(seek);
      for (const mat of K.matsOf(p)) if (waiting.has(mat)) far[mat] = Math.max(far[mat] ?? 0, Math.max(...p.extent) * p.world().s);
    };
    roots?.forEach(seek);
    const said = roots ? null : JSON.stringify(args) ?? "", most = {};
    for (const [id, { from }] of waiting) if (from) far[from] = Math.max(far[from] ?? 0, far[id] ?? 0);
    for (const [id, { same }] of waiting) if (same) most[same] = Math.max(most[same] ?? 0, far[id] ?? 0);
    const fire = (id) => {
      const { same, go } = waiting.get(id);
      waiting.delete(id);
      hush(() => go(same ? most[same] : far[id]));
    };
    for (const [id, { from }] of [...waiting]) {
      if (!waiting.has(id)) continue;
      if (said !== null && !said.includes(JSON.stringify(id))) continue;
      if (waiting.has(from)) fire(from);
      fire(id);
    }
  };
  const EACH = 8, turns = new WeakMap();
  const shifted = (id, from, { each, ...spec }) => {
    const r = [1, 2, 3].map((k) => parseInt(K.short(id + k).slice(0, 5), 36) % 1000 / 500 - 1), c = each.color ?? 0, top = textured(spec) ? 1 + c * 1.35 : 1;
    call("mat.tint", { name: id, from, times: [1, 0, -1].map((w) => Math.max(0, (1 + c * r[0] + c * 0.35 * w * r[1]) / top)), rough: (each.rough ?? 0) * r[2] });
    if (K.worn.has(from)) K.worn.set(id, K.worn.get(from));
  };
  const which = (p) => {
    while (p.parent && (p.parent.kind === "csg" || p.parent.husk)) p = p.parent;
    const had = turns.get(p);
    if (had?.parent === p.parent) return had.k;
    let s = "";
    for (let q = p; q; q = q.unit ? null : q.parent) s += q.name + "," + (q.parent ? q.parent.kids : K.all.filter((x) => !x.parent && x.name === q.name)).indexOf(q) + ";";
    const k = parseInt(K.short(s).slice(0, 5), 36) % EACH;
    turns.set(p, { parent: p.parent, k });
    return k;
  };
  const off = String((engine.call("__vars", null) ?? {}).off ?? "").split(",").filter(Boolean), offs = K.offs = new Set();
  const seen = (id, spec) => {
    if (!spec.on) return spec;
    const on = [].concat(spec.on).filter((l, i) => !l?.off && !off.some((o) => [id, id + "." + (i + 1)].includes(o) && offs.add(o)));
    return { ...spec, on };
  };
  const nameOf = (spec, over) => spec.name ?? [over, spec.kind, spec.image, typeof spec.color === "string" ? spec.color : "", ...(spec.kind ? [] : [].concat(spec.on ?? [])).map((l) => SHAPES.find((s) => l?.[s] !== undefined) ?? "")].filter(Boolean).join(" ");
  K.surface = (spec, over) => {
    if (spec.stock && spec.how) throw new Error("A ready material cannot be spread with ...; give it options instead: mat.linen({ color: \"#ead9b8\" })");
    K.known(spec, [...SPEC, ...Object.keys(spec).filter((k) => k.includes("."))], "mat", "Options: " + SPEC.filter((k) => !["one", "kind", ...Object.keys(ONLY)].includes(k)).join(", "));
    if (spec.kind === undefined) {
      const no = Object.keys(ONLY).find((k) => spec[k] !== undefined);
      if (no) throw new Error("look does not support " + no + ": " + ONLY[no]);
      [].concat(spec.on ?? []).forEach((l, i) => { open(l, i); layer(l, i); });
    }
    if (spec.color !== undefined) spec = { ...spec, color: color(spec.color, "mat") };
    if (spec.glow === true || typeof spec.glow === "number") spec = { ...spec, glow: { color: spec.color ?? "#ffffff", power: spec.glow === true ? 3 : spec.glow } };
    if (spec.glow !== undefined) shine(spec.glow, spec.color);
    if (spec.each !== undefined && !(plain(spec.each) && Object.entries(spec.each).every(([k, v]) => ["color", "rough"].includes(k) && v >= 0 && v < 1))) throw new Error("Use look each: { color: 0.1, rough: 0.1 } for per-part shade and roughness variation");
    const all = [].concat(spec.on ?? []);
    if (spec.game !== undefined && !(plain(spec.game) && Object.values(spec.game).every((v) => [v].flat().every(Number.isFinite)))) throw new Error("Use look game: { \"weave.size\": 0.0012 } with game shader parameter names and numeric values or arrays");
    if (spec.image !== undefined && (typeof spec.image !== "string" || textured(spec, over))) throw new Error("look image expects a path: look({ image: \"image.png\", rough: 0.6 }). One image covers the front face; cannot combine with " + OPEN.join(", "));
    const key = JSON.stringify([spec, over]);
    if (!made.has(key) && spec.one !== undefined) {
      const { one, ...base } = spec, from = K.surface(base, over).mat, id = K.unique(from + "~" + one);
      known.set(id, { ...known.get(from), self: [spec, over] });
      waiting.set(id, { from, go: () => shifted(id, from, base) });
      made.set(key, id);
    }
    if (!made.has(key)) {
      const id = K.unique(nameOf(spec, over) || "料");
      const now = seen(id, spec), on = [].concat(now.on ?? []);
      known.set(id, { made: [spec, over], spot: on.some((l) => l.grain !== undefined || l.crack !== undefined || l.cement !== undefined) && !on.some((l) => ["fiber", "weave", "grid"].some((s) => l[s] !== undefined)), pic: spec.image !== undefined, tex: textured(now, over), fit: true, run: over ? undefined : on.some((l) => l.fiber !== undefined) && !on.some((l) => l.weave !== undefined || l.grid !== undefined), foot: on.some((l) => l.foot !== undefined), grid: over ? undefined : on.map(layer).find((l) => l.shape === "grid" && l.size[1] !== 0 && tiled(l) && l.turn === undefined), own: spec.each && [spec, over] });
      waiting.set(id, { same: sharing(now, over), go: (reach) => paint(id, over, now, reach) });
      made.set(key, id);
    }
    const mat = made.get(key);
    for (const w of K.watching) w.mats.has(mat) || w.mats.set(mat, [spec, over]);
    return { mat, spec, with: (o) => K.surface({ ...spec, ...o, name: o?.name }, over) };
  };
  K.sawn = (mat) => {
    const [spec, over] = known.get(mat)?.made ?? [], woven = !over && [].concat(spec?.on ?? []).some((l) => l?.weave !== undefined || l?.fiber !== undefined);
    if (!woven) return mat;
    const { on, aniso, coat, coat_even, coat_rough, sheen, each, image, name, kind, ...more } = spec;
    return K.surface({ ...more, metal: 0, rough: 0.75, name: name && name + "断面" }).mat;
  };
  K.cutOf = (p, mat) => { const c = p.redo?.[1].cut; return c === undefined ? undefined : c ? c.mat : K.sawn(mat); };
  K.skin = (v) => plain(v) && Object.keys(v).length > 0 && Object.keys(v).every((k) => SPEC.includes(k) || k.includes("."));
  K.grained = (mat) => known.get(mat)?.tex === true;
  K.pictured = (mat) => known.get(mat)?.pic === true;
  K.speckled = (mat) => known.get(mat)?.spot === true;
  K.fitted = (mat) => known.get(mat)?.fit === true;
  K.runs = (mat) => known.get(mat)?.run;
  K.know = (name) => known.set(name, { tex: true });
  const named = (m) => {
    if (!known.has(m) && (engine.call("stage.list", {}).materials ?? []).includes(m)) K.know(m);
    return known.has(m);
  };
  const words = (m) => {
    throw new Error("Material cannot be a string (“" + m + "”). Use numeric settings: " + HOW.replace("#c9a56a", /#[0-9a-f]{6}/i.exec(m)?.[0] ?? "#c9a56a"));
  };
  K.paint = (m) => {
    if (m === undefined || m === null) return K.surface(PLAIN).mat;
    if (K.stockOf(m)) return K.clad(null, m).mat;
    if (typeof m === "function" && m.asMat) return m.asMat().mat;
    if (typeof m?.mat === "string") return m.mat;
    if (plain(m) && "color" in m && m.color === undefined) throw new Error("mat color is undefined. Picking from a list? It may be shorter than the index: colors[i % colors.length]");
    if (plain(m)) return K.surface(m).mat;
    if (typeof m !== "string") throw new Error("Specify material as an object: " + HOW);
    if (!named(m)) words(m);
    return m;
  };
  K.worned = (p, mat) => (K.stockOf(mat) ? K.clad(p, mat) : { mat: K.paint(mat) });
  K.layOf = (p) => K.wornBy(p)?.lay;
  K.wear = (p, mat) => {
    p.opts.mat = mat != null ? K.worned(p, mat) : mat;
  };
  const cutBy = (q) => (q.parent?.kind === "csg" && q.parent.kids[0] !== q ? q.parent : null), first = (p) => (p.kids.length ? first(p.kids[0]) : p);
  K.wornBy = (p, top) => {
    const up = [];
    for (let q = p; q && q !== top?.parent; q = q.parent) up.push(q);
    for (const q of up) {
      const n = cutBy(q), s = n && K.stepOf(n, q);
      if (s?.skin && s.op !== "union") return s.skin;
    }
    for (const q of up) {
      if (q === p ? q.opts.mat != null : q.opts.mat !== undefined) return q.opts.mat;
      const n = cutBy(q);
      if (n && n.opts.mat === undefined && (n.spec.chain || K.stepOf(n, q).op !== "union")) return K.wornBy(first(n.kids[0]), top);
    }
  };
  K.matOf = (p) => {
    const mat = K.paint(K.wornBy(p)), own = known.get(mat)?.own;
    return own ? K.surface({ ...own[0], one: which(p) }, own[1]).mat : mat;
  };
  const flown = (p) => K.warped(p) || p.kind === "csg" && p.kids.some(flown);
  const sheer = (p) => !flown(p) && (p.kind === "csg" ? K.ends(p).every((q) => ["box", "extrude"].includes(q.kind)) : ["box", "extrude"].includes(p.kind)) && p.world().m.some((a) => Math.abs(a[1]) > 0.9995);
  K.courses = (l) => {
    if (![...known.values()].some((k) => k.grid)) return;
    const ids = [...new Set(l.filter(sheer).flatMap((p) => p.ids ?? []))];
    const mats = [...known].filter(([, k]) => k.grid).map(([mat, { grid: { size: [w, h = w], shift, gap } }]) => ({ mat, w, h, shift, gap: gap ?? API.clamp(Math.min(w, h) * 0.02, 0.6, 12) }));
    if (mats.length && ids.length) engine.call("uv.course", { ids, mats });
  };
  K.selfOf = (mat) => known.get(mat)?.self ?? known.get(mat)?.made;
  K.specOf = (mat) => (known.get(mat)?.made ?? known.get(mat)?.self)?.[0];
  K.footAt = (mat) => known.get(mat)?.foot;
  K.footed = (p) => K.matsOf(p).some((m) => known.get(m)?.foot);
  K.spotted = (p, id) => {
    if (!K.footed(p)) return;
    let q = p;
    const own = K.wornBy(p);
    while (own && q.parent && q !== K.home?.top && q.opts.mat !== own) q = q.parent;
    const f = q.world(), low = f.t[1] - f.s * K.guessed(() => q.sup(K.Fr.dirBack(f, [0, -1, 0]))), c = K.Fr.point(f, q.mid);
    engine.call("stage.spot", { id, from: [c[0], low, c[2]] });
  };
  API.look = (m) => {
    if (typeof m === "string") words(m);
    if (typeof m === "function" && m.asMat) return m();
    if (K.stockOf(m)) throw new Error("Do not wrap stock in look. Use part.look(" + (m.stock ?? m).kind + "({ … }).cut()) or specify it in mat");
    if (typeof m?.mat === "string") return m;
    return K.surface({ ...m });
  };
})();

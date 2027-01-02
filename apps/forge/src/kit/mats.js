"use strict";
(() => {
  const { Piece } = K;
  const hex = (l) => "#" + l.map((x) => API.clamp(Math.round(x), 0, 255).toString(16).padStart(2, "0")).join("");
  const read = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
  const blend = (a, b, k) => hex(read(a).map((x, i) => API.lerp(x, read(b)[i], k)));
  K.kelvin = (t) => {
    if (!(t >= 1000 && t <= 20000)) throw new Error("Color temperature must be 1000 to 20000 K: candlelight 1900, warm lamp 2700, daylight 5500, overcast 7500");
    const k = t / 100, r = k <= 66 ? 255 : 329.7 * (k - 60) ** -0.1332, g = k <= 66 ? 99.47 * Math.log(k) - 161.12 : 288.12 * (k - 60) ** -0.0755, b = k >= 66 ? 255 : k <= 19 ? 0 : 138.52 * Math.log(k - 10) - 305.04;
    return hex([r, g, b]);
  };
  const METALS = { gold: "#f5bd4f", silver: "#dcdcda", brass: "#c79a45", copper: "#c4754f", steel: "#b3b6b9", chrome: "#d5d9dd" };
  const metallic = (name) => ({ color = METALS[name], finish = name === "steel" ? "satin" : "polished", rough } = {}) => {
    if (finish === "brushed") return API.metal({ color }).cut().polish(0.55).brush(0.75);
    if (finish === "aged") return API.metal({ color }).cut().polish(0.35).tarnish(0.55);
    if (finish !== "polished" && finish !== "satin") throw new Error("mat." + name + " finish must be polished, satin, brushed or aged");
    return { name, color, metal: 1, rough: rough ?? (finish === "satin" ? 0.36 : name === "chrome" ? 0.05 : 0.16), coat: finish === "satin" ? 0 : 0.15 };
  };
  const cloth = (kind, rough, metal, usual) => ({ color = usual } = {}) => ({ kind, name: kind + " " + color, color, metal, rough, aniso: 0.9, sheen: 0.04 });
  const KINDS = {
    ...Object.fromEntries(Object.keys(METALS).map((k) => [k, metallic(k)])),
    satin: cloth("satin", 0.33, 0.55, "#d8c3a0"),
    silk: cloth("silk", 0.42, 0.4, "#e4d6c6"),
    velvet: ({ color = "#7a1428", deep = 0.72 } = {}) => ({ name: "velvet " + color, color: blend(color, "#000000", deep), rough: 1, sheen: blend(color, "#ffffff", 0.12) }),
    glass: ({ color = "#f4fbff", rough = 0.02 } = {}) => ({ name: "glass", color, clear: 1, ior: 1.5, rough }),
    frostedGlass: ({ color = "#eef5f7", rough = 0.42 } = {}) => ({ name: "frostedGlass", color, clear: 0.94, ior: 1.47, rough }),
    ceramic: ({ color = "#f1ece2", glaze = 0.8 } = {}) => ({ name: "ceramic", color, rough: +API.lerp(0.78, 0.3, glaze).toFixed(3), coat: +(glaze * 0.95).toFixed(3), coat_rough: +API.lerp(0.3, 0.04, glaze).toFixed(3) }),
    pearl: ({ color = "#efe8ea", rough = 0.3 } = {}) => ({ name: "pearl", color, metal: 0.45, rough, coat: 1, coat_rough: 0.04, sheen: blend("#8fa4e8", color, 0.35) }),
    gem: ({ color = "#eef6ff" } = {}) => ({ name: "gem", color, clear: 1, ior: 2.35, rough: 0 }),
    emissive: ({ temperature = 2700, power = 4, color } = {}) => { const c = color ?? K.kelvin(temperature); return { name: "emissive", color: blend(c, "#ffffff", 0.5), rough: 0.4, glow: { color: c, power } }; },
    plastic: ({ color = "#d94b3a", rough = 0.36 } = {}) => ({ name: "plastic", color, rough, coat: 0.12 }),
    rubber: ({ color = "#232426", rough = 0.88 } = {}) => ({ name: "rubber", color, rough, sheen: 0.06 }),
  };
  const HOW = ["color", "finish", "glaze", "rough", "temperature", "power", "weave", "alpha", "deep"];
  API.mat = Object.freeze(Object.fromEntries(Object.entries(KINDS).map(([k, make]) => [k, (o = {}) => {
    const odd = !K.isPlain(o) ? "this argument format" : Object.keys(o).find((x) => !HOW.includes(x));
    if (odd) throw new Error("mat." + k + " does not recognize " + odd + ". Use mat." + k + "({ color: \"#c9a56a\" }). Other options: " + HOW.slice(1).join(", "));
    const made = make(o);
    return o.alpha === undefined || K.stockOf(made) ? made : { ...made, alpha: o.alpha };
  }]).concat(Object.entries(K.matter))));

  const sway = (seed, id, k) => API.rand(seed * 7919 + (typeof id === "number" ? id : parseInt(K.short(id).slice(0, 5), 36) % 99991) * 31.7 + k * 911) * 2 - 1;
  API.variation = ({ seed = 1, scale = 0, rotation = 0, position = 0, color = 0, roughness = 0 } = {}) => {
    if (![scale, rotation, position, color, roughness].every((x) => Number.isFinite(x) && x >= 0) || color >= 1 || roughness >= 1 || scale >= 1) throw new Error("variation scale, color and roughness must be between 0 and 1; rotation is in degrees and position in meters");
    return (list) => {
      K.flat(list).forEach((p, i) => {
        if (!(p instanceof Piece)) throw new Error("Pass a list of parts after variation({ … }): variation({ scale: 0.04 })(balls)");
        const id = p.key ?? i, r = (k) => sway(seed, id, k);
        if (scale) p.grow(1 + scale * r(1));
        if (rotation || position) {
          p.open("apply variation");
          K.touch(p.parent);
          p.nudges.push((f) => {
            const c = K.Fr.point(f, p.mid), turned = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].reduce((m, a, j) => m.map((v) => K.V.turn(v, a, rotation * r(2 + j) * (j === 1 ? 1 : 0.5))), f.m), g = { ...f, m: turned };
            return { ...g, t: K.V.add(K.V.add(f.t, K.V.sub(c, K.Fr.point(g, p.mid))), [5, 6, 7].map((k) => position * r(k))) };
          });
        }
        if ((color || roughness) && K.specOf(K.wornBy(p)?.mat)) p.adjust({ each: { ...(color && { color }), ...(roughness && { rough: roughness }) } });
      });
      return list;
    };
  };
  const over = (p, layer) => {
    const leaves = p.kind === "group" ? K.leavesOf(p).filter((q) => !q.hidden) : [p];
    for (const q of leaves) {
      const spec = K.wornBy(q) == null ? {} : K.specOf(K.wornBy(q).mat);
      if (!spec) throw new Error(K.say(q) + " uses stock. Apply weathering as a finish: .cut().wear(), .tarnish() or .rain() (help kit stock)");
      q.adjust({ on: [...[].concat(spec.on ?? []), layer] });
    }
    return p;
  };
  const part = (v, who) => { if (!(v >= 0 && v <= 1)) throw new Error(who + " amount must be between 0 and 1"); return v; };
  const AGE = {
    wear({ amount = 0.3, color = "#d9d2c4", width = 4 } = {}) { return { edge: width, amount: part(amount, "wear"), color, mix: 0.75, rough: 0.55 }; },
    dust({ amount = 0.35, color = "#b8ae9c", slope = 42 } = {}) { return { top: slope, noise: 60, color, mix: part(amount, "dust"), rough: 0.96 }; },
    fade({ direction = "top", color = "#efe6d6", reach = 0.3, amount = 0.45 } = {}) { return direction === "bottom" ? { foot: reach * 1000, color, mix: part(amount, "fade") } : { top: 80, color, mix: part(amount, "fade") }; },
  };
  for (const [k, make] of Object.entries(AGE)) {
    Piece.prototype[k] = function (o) { return over(this, make(o)); };
    API[k] = (list, o) => { K.flat(list).forEach((p) => p[k](o)); return list; };
  }

  API.theme = (themes, pick) => {
    if (!K.isPlain(themes) || !Object.keys(themes).length) throw new Error("Use theme({ classic: { primary: \"#086755\", accent: \"#ffc468\" }, nordic: { … } }) to return the selected theme. Compare with livwerk vary <script> theme=classic,nordic");
    const sets = Object.values(themes).every(K.isPlain) && !Object.values(themes).some((v) => K.skin(v)), names = Object.keys(themes);
    if (!sets) return { name: "theme", ...API.params(Object.fromEntries(Object.entries(themes).map(([k, value]) => [k, { value }]))) };
    const all = new Set(names.flatMap((n) => Object.keys(themes[n])));
    for (const n of names) for (const k of all) if (themes[n][k] === undefined) throw new Error("theme " + n + " is missing " + k + ". All themes need the same keys");
    const { theme: name } = API.params({ theme: { value: pick ?? names[0], of: names, note: "配色方案" } });
    return { name, ...themes[name] };
  };
})();

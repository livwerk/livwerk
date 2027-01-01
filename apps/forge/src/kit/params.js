"use strict";
(() => {
  const cli = engine.call("__vars", null) ?? {};
  const asked = new Set(), known = new Set(), numeric = new Map();
  K.readInput = () => { for (const w of K.watching) w.bad = true; };
  const UNIT = /[((]\s*(米|m|厘米|cm|毫米|mm|度|°|秒|s|%|成|倍|个|根|层|块|条|片|圈|颗|只|级|帧)\s*[))]\s*$/;
  const OWN = Symbol("tune");
  const num = (v) => typeof v === "number" && Number.isFinite(v);
  const text = (v) => (typeof v === "function" ? "a function" : JSON.stringify(v) ?? String(v));
  const plain = (v) => v && typeof v === "object" && K.record(v);
  const FIELDS = ["value", "min", "max", "step", "unit", "of", "note", "role"];

  const read = (raw, who) => {
    const d = {};
    if (plain(raw) && "value" in raw) Object.assign(d, raw);
    else if (Array.isArray(raw)) {
      const nums = raw.slice(1).filter(num), o = { value: raw[0], min: nums[0], max: nums[1], step: nums[2], of: raw.slice(1).find(Array.isArray), note: raw.slice(1).find((x) => typeof x === "string"), ...raw.slice(1).find(plain) };
      throw new Error(who + " now uses named arguments. Use: " + who.split(" ").pop() + ": " + K.lit(o));
    } else d.value = raw;
    const odd = Object.keys(d).find((k) => !FIELDS.includes(k));
    if (odd) throw new Error(who + " definition has unknown key " + odd + ". Options: " + FIELDS.join(", "));
    d.unit ??= UNIT.exec(d.note ?? "")?.[1];
    if (d.unit) d.note = (d.note ?? "").replace(UNIT, "").trim();
    const v = d.value;
    d.type = d.of ? "enum" : typeof v === "number" ? (d.step >= 1 && [v, d.min ?? 0, d.max ?? 0, d.step].every(Number.isInteger) ? "int" : "number") : typeof v === "boolean" ? "bool" : typeof v === "string" ? (/^#[0-9a-f]{6}$/i.test(v) ? "color" : "text") : K.skin(v) ? "look" : "any";
    if (Object.hasOwn(d, "role")) {
      if (typeof d.role !== "string" || !d.role || d.role.trim() !== d.role || d.role.length > 64) throw new Error(who + ".role must be a nonempty string of at most 64 characters with no leading or trailing whitespace");
      if (d.type !== "look" && d.type !== "color") throw new Error(who + ".role is only valid for look or color parameters");
    }
    if (d.min !== undefined && d.max !== undefined && !(d.min < d.max)) throw new Error(who + " minimum " + d.min + " must be below maximum " + d.max);
    if (d.of !== undefined || d.min !== undefined || d.max !== undefined) check(d, v, who + " default value");
    return d;
  };
  const span = (d) => (d.min === undefined ? (d.max === undefined ? "" : "at most " + d.max) : d.max === undefined ? "at least " + d.min : d.min + " … " + d.max);
  const wants = (d) => ({
    enum: () => "expects one of " + d.of.map(text).join(", "),
    int: () => "expects an integer" + (span(d) ? " " + span(d) : "") + (d.step > 1 ? ", step " + d.step : ""),
    number: () => "expects" + (span(d) ? " " + span(d) + (d.unit ? " " + d.unit : "") : " a number" + (d.unit ? "(" + d.unit + ")" : "")),
    bool: () => "expects true or false",
    color: () => "expects a color like \"#rrggbb\"",
    text: () => "expects a string",
    look: () => "expects a look { color: \"#8a5a30\", rough: 0.6 } or color \"#8a5a30\"",
  })[d.type]();
  const fits = (d, v) => {
    if (d.type === "enum") return d.of.includes(v);
    if (d.type === "number" || d.type === "int") return num(v) && !(v < d.min || v > d.max) && (d.type === "number" || Math.abs((v - (d.min ?? 0)) / d.step - Math.round((v - (d.min ?? 0)) / d.step)) < 1e-6);
    if (d.type === "bool") return typeof v === "boolean";
    if (d.type === "color") return typeof v === "string" && (/^#[0-9a-f]{6}$/i.test(v));
    if (d.type === "look") return K.skin(v) || typeof v === "function" || typeof v?.mat === "string";
    if (d.type === "text") return typeof v === "string";
    return true;
  };
  function check(d, v, who) {
    if (fits(d, v)) return v;
    throw new Error(who + (d.note ? "(" + d.note + ")" : "") + " " + wants(d) + ", got " + text(v));
  }
  const tint = (d, v) => (d.type === "look" && typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? { ...d.value, color: v, ...(d.value.name ? { name: undefined } : {}) } : v);
  const parse = (d, v) => {
    if (d.type === "look") return typeof v === "string" && v.trim().startsWith("{") ? JSON.parse(v) : tint(d, v);
    if (d.type === "bool") return { true: true, 1: true, false: false, 0: false }[String(v)] ?? v;
    if (d.type === "enum") return d.of.find((x) => String(x) === String(v)) ?? v;
    return d.type === "text" || d.type === "color" ? String(v) : v;
  };
  const tuned = (name, d, v) => (num(v) && d.min !== undefined && d.max !== undefined ? engine.call("__tune", { name, value: v, lo: d.min, hi: d.max, step: d.step }) : v);
  const given = (name, d) => {
    K.readInput();
    const now = settled(name, d);
    if (num(now)) numeric.set(name, now);
    engine.call("__param", { name, ...d, now });
    return now;
  };
  const settled = (name, d) => {
    known.add(name);
    if (!Object.hasOwn(cli, name)) return tuned(name, d, d.value);
    asked.add(name);
    return tuned(name, d, check(d, parse(d, cli[name]), "--var " + name));
  };

  K.asked = asked;
  K.schema = (defs, who) => Object.fromEntries(Object.entries(defs ?? {}).map(([k, v]) => [k, read(v, who + ": " + k)]));
  API.params = (defs) => {
    if (!plain(defs)) throw new Error("Use params({ h: { value: 0.7, min: 0.4, max: 1.2, note: \"height (m)\" }, style: { value: \"round\", of: [\"round\", \"square\"] } }) to return { h, style }");
    return Object.fromEntries(Object.entries(K.schema(defs, "params")).map(([k, d]) => [k, given(k, d)]));
  };
  API.tune = (name, o, lo, hi, step) => {
    if (typeof name !== "string") {
      if (name !== undefined && !num(name)) throw new Error("For part parameters use h: tune or h: tune(0.7); otherwise use tune(\"name\", { value: 0.7, min: 0.4, max: 1.2 })");
      return { [OWN]: true, value: name };
    }
    if (num(o)) K.renamed("tune", name, { value: o, min: lo, max: hi, step });
    if (!plain(o) || ![o.value, o.min, o.max].every(num) || o.min >= o.max) throw new Error("tune(\"" + name + "\", { value, min, max }): supply three numbers with min below max");
    return given(name, { type: "number", value: o.value, min: o.min, max: o.max, step: o.step });
  };
  API.forge.tune = API.tune;
  const models = new WeakMap();
  const factories = new WeakMap();
  const hashes = new WeakMap();
  K.bindingHash = (unit) => hashes.get(unit);
  const fingerprint = (unit, replacements) => {
    let remaining = 1024, chars = 16384, providers = 32;
    const active = new Set();
    const string = (v) => {
      if (typeof v !== "string" || (chars -= v.length) < 0) throw null;
      return v;
    };
    const keys = (v) => {
      const names = Reflect.ownKeys(v);
      if (names.length > 128) throw null;
      return names.map(string).sort();
    };
    const field = (v, k) => {
      const d = Object.getOwnPropertyDescriptor(v, k);
      if (!d?.enumerable || !("value" in d)) throw null;
      return d.value;
    };
    const value = (v, depth = 0) => {
      if (--remaining < 0 || depth > 10 || active.has(v)) throw null;
      if (v === null || num(v) || typeof v === "boolean") return v;
      if (typeof v === "string") return string(v);
      active.add(v);
      let result;
      if (Array.isArray(v)) {
        if (v.length > 128 || Reflect.ownKeys(v).length !== v.length + 1) throw null;
        result = Array.from({ length: v.length }, (_, i) => value(field(v, i), depth + 1));
      } else {
        if (!v || typeof v !== "object" || ![null, Object.prototype].includes(Object.getPrototypeOf(v))) throw null;
        result = Object.fromEntries(keys(v).map((k) => [k, value(field(v, k), depth + 1)]));
      }
      active.delete(v);
      return result;
    };
    const slots = (bound, depth) => !bound ? [] : keys(bound).map((name) => {
      const fn = bound[name], info = factories.get(fn);
      if (!info || active.has(fn) || depth > 8 || --providers < 0) throw null;
      const { id, src, defaults, own, presets, schema } = info;
      if (!string(id).trim() || !/^[a-f0-9]{1,16}$/.test(string(src)) || src === "0") throw null;
      active.add(fn);
      const preset = defaults.preset;
      const set = preset === undefined ? null : field(presets, string(preset));
      if (preset !== undefined && !plain(set)) throw null;
      const params = Object.create(null);
      for (const k of keys(own)) {
        let v = set && Object.hasOwn(set, k) ? field(set, k) : own[k];
        if (k !== "preset" && Object.hasOwn(defaults, k)) {
          v = defaults[k];
          if (schema[k].type === "look" && typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v))
            v = tint({ type: "look", value: value(own[k]) }, v);
        }
        params[k] = value(v);
      }
      if (keys(defaults).some((k) => k !== "preset" && !Object.hasOwn(own, k)) || set && keys(set).some((k) => !Object.hasOwn(own, k))) throw null;
      const nested = slots(info.bound, depth + 1);
      active.delete(fn);
      return [name, id, src, params, nested];
    });
    try {
      const entries = slots(replacements, 1);
      if (entries.length) hashes.set(unit, K.short(JSON.stringify(["bindings.v1", entries])));
    } catch {
      return;
    }
  };
  const contract = (type, who) => {
    if (typeof type !== "string" || !type.trim() || type.trim() !== type) throw new Error(who + ' requires an interface name string, e.g. "furniture.handle"');
    return type;
  };
  const showMatch = (v) => v !== null && ["object", "function"].includes(typeof v) ? "[" + typeof v + "]" : typeof v === "string" ? text(v) : String(v);
  const declarations = (defs = {}, who) => {
    if (!plain(defs)) throw new Error(who + ' expects slots: { handle: { type: "furniture.handle" } }');
    const slots = new Map(Object.entries(defs).map(([name, d]) => {
      const at = who + " slots." + name;
      if (!name.trim() || !plain(d)) throw new Error(at + ' expects handle: { type: "furniture.handle", note: "handle" }');
      if (d.note !== undefined && typeof d.note !== "string") throw new Error(at + ".note must be a string");
      const slot = { type: contract(d.type, at + ".type"), note: d.note };
      const fallback = d.fallback;
      if (fallback !== undefined) {
        if (typeof fallback !== "string" || !fallback.trim()) throw new Error(at + ".fallback must name a slot");
        slot.fallback = fallback;
      }
      const required = d.match;
      if (required !== undefined) {
        if (!plain(required)) throw new Error(at + ".match requires dimensions, e.g. { span: 0.128 }");
        const entries = Object.keys(required).map((key) => [key, Object.getOwnPropertyDescriptor(required, key)?.value]);
        for (const [key, v] of entries) {
          if (!key.trim() || key === "preset" || !num(v)) throw new Error(at + ".match." + key + " requires a public parameter name and a finite number, got " + showMatch(v));
        }
        if (entries.length) slot.match = Object.freeze(Object.fromEntries(entries));
      }
      return [name, slot];
    }));
    const checked = new Set();
    for (const [name, d] of slots) {
      if (!d.fallback) continue;
      const at = who + " slots." + name + ".fallback", target = slots.get(d.fallback);
      if (!target) throw new Error(at + " references undeclared slot " + d.fallback);
      if (target.type !== d.type) throw new Error(at + " and " + d.fallback + " have different types");
      const keys = Object.keys(d.match ?? {});
      if (keys.length !== Object.keys(target.match ?? {}).length || keys.some(k => !Object.hasOwn(target.match, k) || target.match[k] !== d.match[k]))
        throw new Error(at + " and " + d.fallback + " have different match constraints");
      const path = new Set();
      for (let key = name; key !== undefined && !checked.has(key); key = slots.get(key)?.fallback) {
        if (path.has(key)) throw new Error(at + " circular reference: " + [...path, key].join(" → "));
        path.add(key);
      }
      for (const key of path) checked.add(key);
    }
    return slots;
  };
  K.factoryModel = (fn) => factories.get(fn)?.describe();
  K.modelOf = (unit) => models.get(unit);
  K.part = (id, part, make, src, origin = null) => {
    if (factories.has(make)) return make;
    const context = [...new Set([...asked, ...known])].map((k) => [k, Object.hasOwn(cli, k), cli[k], numeric.get(k)]);
    if (!part || typeof part !== "object") throw new Error("Part " + id + " must export const part = {...}");
    const who = "Part " + id, s = K.schema(part.params, who), own = Object.fromEntries(Object.entries(s).map(([k, d]) => [k, d.value]));
    const { presets = {}, provide, provides } = part;
    if (provide !== undefined && provides !== undefined && provide !== provides) throw new Error(who + " can provide only one interface. Use provide alone");
    const type = provide === undefined ? provides : provide;
    if (type !== undefined) contract(type, who + " provide");
    const slots = declarations(part.slots, who), legacy = Object.hasOwn(s, "slots");
    if (legacy && slots.size) throw new Error(who + " params.slots conflicts with public slots. Rename the existing parameter first");
    for (const [n, set] of Object.entries(presets)) for (const [k, v] of Object.entries(set)) {
      if (!s[k]) throw new Error(who + " preset “" + n + "” has no parameter " + k + ". Options: " + Object.keys(s).join(", "));
      check(s[k], v, who + " preset “" + n + "” parameter " + k);
    }
    const resolve = (bound, name) => {
      while (name !== undefined && !bound?.[name]) name = slots.get(name).fallback;
      return name;
    };
    const bindings = (replacements) => Array.from(slots, ([name, d]) => {
      if (d.fallback && !replacements?.[name]) {
        const inheritedFrom = resolve(replacements, d.fallback);
        if (inheritedFrom !== undefined) return [name, { ...d, inheritedFrom }];
      }
      const replacement = factories.get(replacements?.[name]);
      return [name, { ...d, ...(replacement && { replacement: replacement.id, derived: replacement.derived }) }];
    });
    const build = ({ preset, ...o }, replacements, derived) => {
      if (preset !== undefined && !presets[preset]) throw new Error(who + " has no preset “" + preset + "”. " + (Object.keys(presets).length ? "Available: " + Object.keys(presets).join(", ") : "No presets declared"));
      const mine = { ...own, ...presets[preset] };
      for (const [k, v] of Object.entries(o)) {
        const d = s[k];
        if (!d) throw new Error(who + " has no parameter " + k + ". Options: " + Object.keys(s).join(", "));
        if (v === API.tune || v?.[OWN]) {
          if (d.min === undefined || d.max === undefined) throw new Error(who + ": " + k + " has no tuning range. Use " + k + ": { value, min, max }");
          mine[k] = given(id + "." + k, { ...d, value: check(d, v.value ?? d.value, who + ": " + k) });
        } else mine[k] = v === undefined ? v : check(d, tint(d, v), who + ": " + k);
      }
      const unit = { id, params: mine, game: part.game, error: part.error, src, context };
      if (Object.keys(replacements).length) fingerprint(unit, replacements);
      const entries = bindings(replacements);
      models.set(unit, { schema: s, origin, part, presets, preset, bindings: entries, provide: type });
      const piece = K.seal(unit, () => {
        const was = K.loose;
        K.loose = part.error ? part.error / 1000 : undefined;
        try {
          if (!slots.size) return make(mine);
          let effective = replacements;
          for (const [name, d] of entries) if (d.inheritedFrom !== undefined) {
            if (effective === replacements) effective = Object.assign(Object.create(null), replacements);
            effective[name] = replacements[d.inheritedFrom];
          }
          return make(mine, effective);
        } finally {
          K.loose = was;
        }
      }, derived || Object.keys(replacements).length > 0);
      if (piece instanceof K.Piece && piece.seal && piece.unit === unit) K.rememberShape(piece);
      return piece;
    };
    const factory = (defaults, bound, derived, locks) => {
      const match = (required, at) => {
        const next = new Map(locks);
        for (const [key, v] of Object.entries(required)) {
          const label = at + ".match." + key, target = label + " = " + v + "," + who;
          if (!Object.hasOwn(s, key)) throw new Error(target + " has no public parameter " + key + ". Options: " + Object.keys(s).join(", "));
          const d = s[key], prior = next.get(key);
          if (prior && prior.value !== v) throw new Error(target + " is constrained by " + prior.label + " to " + prior.value);
          if (!["number", "int", "enum"].includes(d.type)) throw new Error(target + ": " + key + " is " + d.type + "; a numeric parameter or numeric enum is required");
          if (d.type === "enum" && !fits(d, v)) throw new Error(target + " must be " + d.of.map(showMatch).join(", "));
          if (v < d.min || v > d.max || (d.type === "int" && (!Number.isInteger(v) || (v - (d.min ?? 0)) % d.step !== 0)))
            throw new Error(target + ": " + key + (d.type === "enum" ? " requires " + span(d) : " " + wants(d)));
          next.set(key, { label, value: v });
        }
        return factory({ ...defaults, ...required }, bound, true, next);
      };
      const merge = (options, derive) => {
        if (derive && !plain(options)) throw new Error(who + ".derive expects default parameters, e.g. .derive({ width: 1 })");
        const o = { ...defaults, ...options }, replacements = Object.assign(Object.create(null), bound);
        if (locks) for (const [key, lock] of locks) {
          if (o[key] !== lock.value) throw new Error(lock.label + " constrains " + who + ": " + key + " must be " + lock.value + ", got " + showMatch(o[key]));
        }
        if (!legacy && Object.hasOwn(o, "slots")) {
          const given = o.slots;
          delete o.slots;
          if (!plain(given)) throw new Error(who + " slots must map names to factories, e.g. slots: { handle: brass }");
          for (const [name, fn] of Object.entries(given)) {
            const d = slots.get(name), at = who + " slots." + name;
            if (!d) throw new Error(at + " is undeclared: " + (slots.size ? "replaceable slots: " + [...slots.keys()].join(", ") : "declare the slot in part.slots first"));
            const info = factories.get(fn);
            if (!info) throw new Error(at + " requires an imported " + d.type + " factory. Pass brass or brass.derive({...}), not brass(), a string or an ordinary function");
            if (info.type !== d.type) throw new Error(at + " requires " + d.type + ", " + info.id + (info.type ? " provides " + info.type : " does not declare an interface") + "; use a factory declaring part.provide: " + text(d.type) + " instead");
            replacements[name] = d.match ? info.match(d.match, at) : fn;
          }
        }
        return derive ? factory(o, replacements, true, locks) : build(o, replacements, derived);
      };
      const fn = (options = {}) => merge(options, false);
      const describe = () => {
        const { preset, ...overrides } = defaults;
        const set = typeof preset === "string" ? Object.getOwnPropertyDescriptor(presets, preset)?.value : undefined;
        if (preset !== undefined && !set) throw new Error(who + " preset must name a declared preset");
        const current = (k, selected = set) => {
          if (!Object.hasOwn(overrides, k)) return selected && Object.hasOwn(selected, k) ? Object.getOwnPropertyDescriptor(selected, k).value : own[k];
          const v = overrides[k];
          if (v === API.tune) return own[k];
          return v && Object.getOwnPropertyDescriptor(v, OWN)?.value ? v.value ?? own[k] : v;
        };
        const boundModel = (name) => {
          const source = resolve(bound, name);
          return source === undefined ? undefined : K.factoryModel(bound[source]);
        };
        return { id, derived, schema: s, part, presets, preset, current, bindings: bindings(bound), provide: type,
          boundModel, locked: (key) => locks?.has(key) === true };
      };
      factories.set(fn, { id, type, derived, describe, match, src, defaults, bound, own, presets, schema: s });
      const inSlot = (method, target, apply) => {
        const name = plain(target) && Object.hasOwn(target, "slot") && target.slot;
        if (typeof name !== "string" || !name.trim()) throw new Error(who + method + ' expects a second argument like { slot: "handle" }');
        const at = who + method + " slots." + name;
        if (!slots.has(name)) throw new Error(at + " is undeclared: " + (slots.size ? "Choose " + [...slots.keys()].join(", ") : "declare the slot in part.slots first"));
        const source = resolve(bound, name), child = source === undefined ? undefined : bound[source];
        if (!child) throw new Error(at + " has no explicit factory binding. Cannot read defaults inside a function body. First use .derive({ slots: { " + text(name) + ": Brass } })");
        return merge({ slots: { [name]: apply(child) } }, true);
      };
      const derive = (options, target = undefined) => target === undefined
        ? merge(options, true)
        : inSlot(".derive", target, child => child.derive(options));
      const theme = (roles, target = undefined) => {
        if (!plain(roles)) throw new Error(who + '.theme expects a material role map, e.g. .theme({ accent: "#884422" })');
        if (target !== undefined) return inSlot(".theme", target, child => child.theme(roles));
        const options = Object.create(null);
        for (const [k, d] of Object.entries(s)) {
          if (Object.hasOwn(d, "role") && Object.hasOwn(roles, d.role))
            options[k] = check(d, tint(d, roles[d.role]), who + ".theme key " + d.role + " maps to parameter " + k);
        }
        return merge({ ...options }, true);
      };
      return Object.defineProperties(fn, { derive: { value: derive }, theme: { value: theme } });
    };
    return factory({}, null, false);
  };
  K.meta = (meta, own) => {
    Object.defineProperty(meta, "make", { get: () => {
      if (!own.part) return own.default;
      const { id, src } = engine.call("__own", meta.path);
      return K.part(id, own.part, own.default, src);
    } });
  };
  K.solo = (make, part = {}) => {
    const model = K.factoryModel(make), o = {};
    const schema = model?.schema ?? K.schema(part.params, "part"), presets = model?.presets ?? part.presets ?? {};
    const names = Object.keys(presets);
    const preset = names.length ? given("preset", { type: "enum", value: model?.preset ?? "", of: ["", ...names], note: "Preset" }) : "";
    if (preset || model?.preset) o.preset = preset || undefined;
    const set = preset ? presets[preset] : null;
    for (const [k, d] of Object.entries(schema)) {
      const value = model ? model.current(k, set) : set && Object.hasOwn(set, k) ? set[k] : d.value;
      const base = typeof value === "function" ? showMatch(value) : value;
      const now = given(k, { ...d, value: base });
      if (asked.has(k) || now !== base) o[k] = now;
    }
    return make(o);
  };
  K.leftover = () => {
    if (K.allVars) return;
    const odd = Object.keys(cli).filter((k) => k !== "$edits" && !asked.has(k) && !(k === "off" && K.offs.size));
    if (odd.length) engine.call("__warn", "--var " + odd.join(", ") + " unused: " + (known.size ? "available script parameters: " + [...known].join(", ") : "no params(…), tune(…) or livwerk.var(…) declaration in the script"));
  };
})();

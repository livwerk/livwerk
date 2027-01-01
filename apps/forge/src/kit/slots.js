"use strict";
(() => {
  const num = (v) => typeof v === "number" && Number.isFinite(v);
  const text = (v) => (typeof v === "function" ? "a function" : JSON.stringify(v) ?? String(v));
  const plain = (v) => v && typeof v === "object" && K.record(v);
  const factories = K.factories = new WeakMap();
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
            v = { ...value(own[k]), color: v, ...(value(own[k]).name ? { name: undefined } : {}) };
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
  Object.assign(K, { fingerprint, showMatch, slotTable: declarations, interfaceName: contract });
})();

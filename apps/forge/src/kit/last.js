"use strict";
(() => {
  const { Piece } = K;
  K.adaptAll();
  for (const install of K.constructors) install();
  const SAME = { sphere: "ball", cylinder: "cyl", extrude: "plate", revolve: "lathe", pipe: "tube", mesh: "solid", text: null };
  for (const [name, own] of Object.entries(SAME)) if (own && API[name] === undefined) {
    const make = API[own];
    Object.defineProperty(API, name, { value: (...a) => make(...a), enumerable: false, writable: true, configurable: true });
  }
  API.boolean = Object.freeze({ union: API.union, subtract: API.subtract, intersect: API.intersect });
  const names = Object.getOwnPropertyNames(API);
  API.f = Object.freeze(Object.fromEntries(names.map((n) => [n, API[n]])));

  const flat = (x, out = []) => {
    if (x instanceof Piece) out.push(x);
    else if (Array.isArray(x)) x.forEach((y) => flat(y, out));
    else if (x?.each && x.left) flat([x.left, x.right], out);
    else if (K.crowds?.has(x)) out.push(x);
    else return null;
    return out;
  };
  K.entry = (x) => {
    if (typeof x === "function") {
      if (K.factoryModel(x)) x = K.solo(x);
      else if (!K.roots().length) x = x({});
      else return;
    }
    if (x === undefined || x === null) return;
    const list = flat(x);
    if (!list?.length) throw new Error("export default must return a scene: a part, an array of parts or group(…). Got " + (typeof x === "object" ? "another object" : typeof x));
    if (K.manual) return;
    K.manual = true;
    for (let p of list) {
      while (p.parent) p = p.parent;
      p.added = true;
      p.hidden = false;
    }
    K.epoch++;
  };
})();

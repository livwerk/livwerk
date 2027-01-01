"use strict";
(() => {
  const { designRule } = K;
  const items = new WeakMap();
  K.layoutBounds = new WeakMap();
  const node = (spec) => {
    const token = Object.freeze({});
    items.set(token, spec);
    return token;
  };
  for (const [name, along] of Object.entries({ across: "right", down: "down", layers: "front", stack: "up" })) {
    API[name] = (...children) => {
      if (!children.length) throw new Error(name + " requires at least one section");
      return node({ along, children });
    };
  }
  API.space = (name, track = "1fr", content) => node({ name, track, content });
  API.repeat = (name, o) => {
    K.options(o, ["along", "count", "between", "content"], "repeat");
    K.patternCount(o.count);
    return node({ name, ...o });
  };
  API.layout = (name, o, tree) => {
    const { size, mat, ...opts } = o, parts = [], regions = Object.create(null);
    const root = API.region("inside", { size });
    const remember = (s, r) => {
      if (typeof s !== "string" || !s.trim() || Object.hasOwn(regions, s)) throw new Error("Missing or duplicate space name: " + s);
      regions[s] = K.regionData(r);
    };
    const read = (x) => items.get(x) ?? { board: K.panelSpec(x, "board") };
    const render = (spec, r, prefix) => {
      if (spec.board) {
        const { size, meta } = K.regionData(r);
        if (meta.axis === undefined) throw new Error("Place a board inside a directional section");
        parts.push(r.fit(K.makeBoard(spec.board, size, meta.axis)));
        return;
      }
      if (spec.children) {
        const children = spec.children.map(read), tracks = children.map((item) => item.board?.thick ?? item.track ?? "1fr");
        const cells = r.split({ along: spec.along, tracks });
        cells.forEach((cell, i) => render(children[i], cell, prefix));
        return;
      }
      const label = prefix + spec.name;
      if (spec.count) {
        const cells = r.split({ along: spec.along, count: spec.count, divider: spec.between });
        parts.push(...cells.dividers);
        cells.forEach((cell, i) => render({ name: spec.name + "#" + (i + 1), content: spec.content }, cell, prefix));
        return;
      }
      remember(label, r);
      if (spec.content) render(read(spec.content), r.named(label), label + ".");
    };
    remember("inside", root);
    render(read(tree), root, "");
    const host = API.group(name, parts, { ...opts, mat });
    K.layoutBounds.set(host, { mid: root.center, size: root.size });
    K.attachRooms(host, () => regions);
    return designRule(host, "layout", { size, regions: Object.keys(regions) });
  };
})();

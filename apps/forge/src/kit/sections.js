"use strict";
(() => {
  const { relate } = K;
  const items = new WeakMap();
  const node = (spec) => {
    const token = Object.freeze({});
    items.set(token, spec);
    return token;
  };
  K.sectionOf = (x) => items.get(x);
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
  K.law("layout", {
    plain: true,
    fields: ["size"],
    solve({ size }, { spaces }, { of }) {
      const root = of(spaces.inside);
      return { size, mid: root.f.t, spaces: Object.fromEntries(Object.entries(spaces).map(([name, r]) => [name, of(r)])) };
    },
    spread: (op, { size }) => (size ? [[op.refs.spaces.inside, { size }]] : []),
    envelope: (p) => { const [{ value: { mid, size } }] = K.relations(p).filter((op) => op.kind === "layout"); return { mid, size }; },
    tell: ({ size, spaces }) => ({ size, regions: Object.keys(spaces) }),
  });
  API.layout = (name, o, tree) => {
    const { size, mat, ...opts } = o, parts = [], spaces = Object.create(null), root = API.region("inside", { size });
    const remember = (s, r) => {
      if (typeof s !== "string" || !s.trim() || Object.hasOwn(spaces, s)) throw new Error("Missing or duplicate space name: " + s);
      spaces[s] = K.cellOf(r);
    };
    const read = (x) => items.get(x) ?? { board: K.panelSpec(x, "board") };
    const render = (spec, r, prefix) => {
      if (spec.board) {
        if (K.regionData(r).meta.axis === undefined) throw new Error("Place a board inside a directional section");
        const { name: label, thick, ...style } = spec.board;
        parts.push(r.fit(API.board(label, { thick, ...style })));
        return;
      }
      if (spec.children) {
        const children = spec.children.map(read), cells = r.split({ along: spec.along, tracks: children.map((item) => item.board?.thick ?? item.track ?? "1fr") });
        cells.forEach((cell, i) => render(children[i], cell, prefix));
        return;
      }
      const label = prefix + spec.name;
      if (spec.count) {
        const cells = r.split({ along: spec.along, count: spec.count, ...(spec.between !== undefined && { divider: spec.between }) });
        parts.push(...cells.dividers);
        cells.forEach((cell, i) => render({ name: spec.name + "#" + (i + 1), content: spec.content }, cell, prefix));
        return;
      }
      remember(label, r);
      if (spec.content === undefined) return;
      const inner = items.get(spec.content);
      if (!inner && (K.recipeOf(spec.content)?.title !== "board" && K.recipeOf(spec.content) || typeof spec.content === "function" && !K.recipeOf(spec.content))) parts.push(r.fit(spec.content));
      else render(read(spec.content), r.named(label), label + ".");
    };
    remember("inside", root);
    render(read(tree), root, "");
    if (!parts.length) throw new Error("layout(\"" + name + "\") contains no boards or parts");
    const host = API.group(name, parts, { ...opts, mat }), op = relate(host, "layout", { size: [...size] }, { spaces }, { owner: host });
    return K.openSpaces(host, op);
  };
})();

"use strict";
(() => {
  const { Piece } = K;
  const MOST = 400, SHOWN = ["name", "kind", "range", "unit"];
  const six = (x) => +x.toFixed(6);
  const facing = (s) => K.glance(() => s.find(s.piece).n.map((x) => +x.toFixed(4) + 0));
  const paths = (top) => K.glance(() => {
    const out = [];
    const walk = (p, head) => {
      if (p.kind !== "group") return;
      for (const [q, n] of K.named(p.kids)) {
        if (out.length <= MOST && !/[\\/]/.test(head + n)) out.push(head + n);
        walk(q, head + n + ".");
      }
    };
    walk(top, "");
    return out;
  });
  const sockets = (p) => Object.fromEntries(K.socketsOf(p).map(({ name, size, turn, depth, holes, spacing, bore }) => [name, { facing: facing(p.socket(name)), ...(size && { size }), ...(turn && { turn }), ...(depth && { depth }), ...(holes && { holes }), ...(spacing && { spacing: spacing.map(six) }), ...(bore && { bore: six(bore) }) }]));
  const inner = (p) => {
    const out = {};
    const walk = (q, head) => {
      Object.entries(sockets(q)).forEach(([k, v]) => { out[[head, k].filter(Boolean).join(":")] = v; });
      if (q.kind === "group") for (const [k, n] of K.named(q.kids)) walk(k, [head, n].filter(Boolean).join("."));
    };
    walk(p, "");
    return out;
  };
  K.contractOf = (x) => {
    const model = x instanceof Piece ? K.factoryModel(K.instanceOf(x)?.factory) : K.factoryModel(x);
    if (!model) throw new Error("contract expects an imported part or a piece made by one");
    const from = K.all.length, links = K.links.length, p = x instanceof Piece ? x : x();
    try {
      const parts = paths(p), anchors = Object.keys(p.spots ?? {}).filter((k) => !(p.spots[k] instanceof K.Socket));
      const out = { version: 1, sockets: Object.fromEntries(Object.entries(inner(p)).filter(([k]) => !/[\\/]/.test(k))), joints: Object.fromEntries(K.jointsIn(p).filter((j) => !/[\\/]/.test(j.name)).map((j) => [j.name, Object.fromEntries(SHOWN.slice(1).map((k) => [k, j[k]]))])), parts: parts.slice(0, MOST) };
      if (parts.length > MOST) out.partCount = parts.length;
      if (anchors.length) out.anchors = anchors;
      if (model.goals) out.goals = Object.fromEntries(Object.entries(model.goals).map(([k, g]) => [k, { ...g, value: p.measure(k) }]));
      if (model.physics) out.physics = { ...model.physics };
      return out;
    } finally {
      if (!(x instanceof Piece)) {
        K.all.length = Math.min(from, K.all.length);
        K.links.length = Math.min(links, K.links.length);
      }
    }
  };
  K.constructors.push(() => {
    const { describe } = API.scene;
    API.scene = Object.freeze({ ...API.scene, describe: (x, filter) => {
      if (!filter?.contract) {
        const out = describe(x, filter), model = K.factoryModel(x);
        if (model?.goals && !filter?.param && !filter?.slot) out.goals = model.goals;
        return out;
      }
      const { contract, ...rest } = filter, slim = Object.keys(rest).length ? rest : undefined;
      return { ...describe(x, slim), contract: K.contractOf(x) };
    } });
  });
})();

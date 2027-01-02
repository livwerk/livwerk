"use strict";
(() => {
  const f = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  const plank = (x, mat) => API.board(typeof x === "number" ? { thick: x, mat } : { mat, ...x });
  f.pull = (...args) => {
    const [name, o] = named(args, "pull"), { length, section, reach, mat } = dims(o, { length: mm(96), section: mm([10, 10]), reach: mm(28) });
    const grip = API.box("grip", { size: [length, section[1], section[0]], round: mm(2) }).center([0, 0, reach - section[0] / 2]);
    const posts = [-1, 1].map((s) => API.box("post", { size: [section[0], section[1], reach - section[0] + mm(0.2)] }).center([s * (length / 2 - section[0]), 0, (reach - section[0]) / 2]));
    return API.group(name, [grip, posts], { mat });
  };
  f.knob = (...args) => {
    const [name, o] = named(args, "knob"), { radius, height, mat } = dims(o, { radius: mm(14), height: mm(24) });
    return API.lathe(name, { mat, profile: [{ radius: radius * 0.45, height: 0 }, { radius: radius * 0.4, height: height * 0.45 }, { radius, height: height * 0.7, round: radius * 0.25 }, { radius: radius * 0.85, height, round: radius * 0.3 }, { radius: 0, height }] }).lay("front");
  };
  const fitted = (handle, mat) => (handle === false ? null : typeof handle === "function" ? handle() : handle === "knob" ? f.knob({ mat }) : f.pull({ mat }));
  f.drawer = (...args) => {
    const [name, o] = named(args, "drawer"), { wall, bottom, front, mat, handle, metal, travel, open, play } = dims(o, { wall: mm(12), bottom: mm(6), front: mm(18), play: mm(2), open: 0 });
    return API.recipe(({ width, height, depth }) => {
      const box = API.tray("box", { size: [width - 2 * play, height - 2 * play, depth - play], wall: plank(wall, mat), bottom: plank(bottom, mat), front: plank(front, mat) }), grip = fitted(handle, metal), run = travel ?? depth * 0.85;
      const parts = grip ? [box, grip.against(box.wall("front").front)] : [box];
      return API.group(name, parts, { slots: { body: box }, float: true }).rail("front", [0, run], { value: open * run });
    });
  };
  f.door = (...args) => {
    const [name, o] = named(args, "door"), { thick, side, mat, panel, handle, metal, open, limit, play } = dims(o, { thick: mm(18), side: "left", open: 0, limit: 110, play: mm(2) });
    if (!["left", "right"].includes(side)) throw new Error("furniture.door side must be left or right");
    return API.recipe(({ width, height, depth }) => {
      if (thick > depth) throw new Error("This space is shallower than the door. Fit the door into space.face(\"front\", thickness)");
      const size = [width - 2 * play, height - 2 * play, thick], leaf = panel ? f.panelled("leaf", { size, mat, ...(panel === true ? {} : panel) }) : API.box("leaf", { size, mat }), grip = fitted(handle, metal), far = side === "left" ? "right" : "left";
      const parts = grip ? [leaf, grip.against(leaf.front, { [far]: size[0] / 2 - mm(40), spin: handle === "knob" ? 0 : 90 })] : [leaf];
      return API.group(name, parts, { slots: { body: leaf }, float: true }).hinge(side, [0, limit], { value: open * limit });
    });
  };
  f.panelled = (...args) => {
    const [name, o] = named(args, "panelled"), { size, rail, inset, mat, glass } = dims(o, { rail: mm(60), inset: mm(6) }), slab = API.box("frame", { size, mat });
    const cut = slab.front.cutout("panel", { size: [size[0] - 2 * rail, size[1] - 2 * rail] });
    const fill = cut.face("front", size[2] - inset).fit(API.board("panel", mm(6), { mat: glass ?? mat }));
    return API.group(name, [slab, fill]);
  };
  f.shelves = (room, o) => {
    const { count, thick, mat } = dims(o, { count: 2, thick: mm(18) });
    return room.split({ along: "up", count: count + 1, divider: plank(thick, mat) });
  };
  f.cabinet = (...args) => {
    const [name, o] = named(args, "cabinet"), { size, panel, back, plinth, overhang, columns, rows, mat, fill } = dims(o, { panel: mm(18), back: mm(6), plinth: 0, overhang: 0 });
    const side = plank(panel, mat), body = API.frame("case", { size, left: side, right: side, top: side.derive({ overhang }), bottom: side.derive({ up: plinth }), back: plank(back, mat) });
    const split = (room, along, t) => (t === undefined ? [room] : room.split({ along, ...(Array.isArray(t) ? { tracks: t } : { count: t }), divider: side }));
    const parts = [];
    split(body.inside, "right", columns).forEach((column, c) => split(column, "down", typeof rows === "function" ? rows(c) : rows).forEach((cell, r) => {
      const made = fill?.(cell, c, r);
      if (made) parts.push(API.kindOf(made) === "recipe" ? cell.fit(made) : made);
    }));
    return API.group(name, [body, ...parts], { slots: { case: body } });
  };
  f.table = (...args) => {
    const [name, o] = named(args, "table"), { size, thick, leg, inset, splay, apron, round, mat } = dims(o, { thick: mm(30), leg: mm([48, 48]), inset: mm(60), splay: 0, apron: mm([22, 90]), round: mm(4) }), [w, h, d] = size;
    const top = API.board("top", { size: [w, d], thick, mat, round }).pin([0, h, 0], { by: "top" }), at = API.corners(top.bottom, { inset }), legs = at.map((p) => (typeof leg === "number" ? API.rod("leg", { radius: leg / 2, top: leg / 2, mat }) : API.post("leg", { section: leg, mat })).support(p, { to: API.ground, splay }));
    const across = typeof leg === "number" ? leg / 2 : leg[0] / 2, rails = apron ? at.edges((a, b) => API.beam("apron", { section: apron, mat }).between(a, b, { below: top, trim: across })) : [];
    return API.group(name, [top, legs, rails], { slots: { top } });
  };
  f.stool = (...args) => {
    const [name, o] = named(args, "stool"), { height, radius, thick, legs: count, splay, rung, mat } = dims(o, { height: 0.46, radius: 0.17, thick: mm(34), legs: 3, splay: 9, rung: 0.36 });
    const seat = API.cyl("seat", { radius, height: thick, round: thick / 3, mat }).pin([0, height, 0], { by: "top" }), legs = API.ring(seat.bottom, { count, radius: "66%" }).map((at) => API.rod("leg", { radius: mm(13), top: mm(18), mat }).support(at, { to: API.ground, splay, sink: mm(4) }));
    return API.group(name, [seat, legs, rung ? legs.loop({ along: rung }, (a, b) => API.tube("rung", { path: [a, b], radius: mm(8.5), mat })) : []]);
  };
  API.furniture = Object.freeze(f);
})();

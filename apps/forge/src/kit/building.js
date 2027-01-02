"use strict";
(() => {
  const b = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  b.wall = (...args) => {
    const [name, o] = named(args, "wall"), { length, height, thick, mat, openings } = dims(o, { height: 2.7, thick: 0.2, openings: {} }), wall = API.box(name, { size: [length, height, thick], mat, round: 0 });
    for (const [label, { size: [w, h], sill = 0, at = 0, ...more }] of Object.entries(openings)) {
      if (sill + h > height) throw new Error("building.wall opening " + label + " is taller than the wall");
      wall.front.cutout(label, { size: [w, h], at: [at, sill + h / 2 - height / 2], free: sill === 0, ...more });
    }
    return wall;
  };
  b.window = (...args) => {
    const [name, o] = named(args, "window"), { frame, depth, rows, columns, bar, glass, mat, pane, sill } = dims(o, { frame: mm(50), depth: mm(70), rows: 1, columns: 1, bar: mm(28), glass: mm(6) });
    return API.recipe((size) => {
      const deep = Math.min(depth, size.depth), space = API.region("opening", { size: [size.width, size.height, deep], center: [0, 0, 0] }), side = API.board({ thick: frame, mat }), rail = API.board({ thick: bar, mat });
      const body = API.frame("frame", { size: [size.width, size.height, deep], left: side, right: side, top: side, bottom: side }).center(space.center), inner = body.inside.split({ along: "down", count: rows, divider: rail });
      const cells = inner.flatMap((row) => [...row.split({ along: "right", count: columns, divider: rail })]), panes = cells.map((cell) => cell.face("front", deep / 2 + glass / 2).face("back", glass).fit(API.board("pane", glass, { mat: pane ?? API.mat.glass(), round: 0 })));
      const ledge = sill ? [API.box("sill", { size: [size.width, mm(30), deep + sill], mat }).center([0, -size.height / 2 + mm(15), sill / 2])] : [];
      return API.group(name, [body, ...panes, ...ledge], { slots: { body } });
    });
  };
  b.door = (...args) => {
    const [name, o] = named(args, "door"), { frame, depth, thick, side, open, limit, mat, leaf, handle, metal, play } = dims(o, { frame: mm(45), depth: mm(100), thick: mm(40), side: "left", open: 0, limit: 95, play: mm(3) });
    return API.recipe((size) => {
      const deep = Math.min(depth, size.depth), jamb = API.board({ thick: frame, mat }), body = API.frame("frame", { size: [size.width, size.height, deep], left: jamb, right: jamb, top: jamb }).center([0, 0, 0]);
      const gap = { left: play, right: play, top: play, bottom: play * 2 }, far = side === "left" ? "right" : "left", swing = body.inside.face("front", thick).fit(({ width, height, depth: d }) => {
        const panel = API.box("leaf", { size: [width, height, d], mat: leaf ?? mat });
        const grip = handle === false ? [] : [handle?.() ?? API.furniture.knob({ mat: metal ?? API.mat.steel() })].map((p) => p.against(panel.front, { [far]: width / 2 - mm(60), down: height / 2 - 1 }));
        return API.group("swing", [panel, ...grip], { slots: { body: panel }, float: true });
      }, { gap });
      return API.group(name, [body, swing.hinge(side, [0, limit], { value: open * limit })], { slots: { body } });
    });
  };
  b.room = (...args) => {
    const [name, o] = named(args, "room"), { size, thick, floor, mat, floorMat, openings } = dims(o, { thick: 0.2, floor: 0.15, openings: {} }), [w, h, d] = size;
    const wall = (side, length) => b.wall(side, { length, height: h, thick, mat, openings: openings[side] });
    const walls = { front: wall("front", w).at([0, 0, (d - thick) / 2]), back: wall("back", w).at([0, 0, -(d - thick) / 2], { spin: 180 }), left: wall("left", d - 2 * thick).at([(w - thick) / 2, 0, 0], { spin: 90 }), right: wall("right", d - 2 * thick).at([-(w - thick) / 2, 0, 0], { spin: -90 }) };
    const slab = API.box("floor", { size: [w, floor, d], mat: floorMat ?? mat, round: 0 }).at([0, -floor, 0]);
    return API.group(name, [slab, ...Object.values(walls)], { slots: { floor: slab, ...walls } });
  };
  b.fill = (wall, recipes) => Object.entries(recipes).map(([label, recipe]) => wall.opening(label).fit(recipe));
  b.railing = (...args) => {
    const [name, along, o] = typeof args[0] === "string" ? args : ["railing", ...args], { height, spacing, post, rail, lines, mat } = dims(o, { height: 1, spacing: 0.9, post: mm(18), rail: mm(22), lines: 2 }), base = API.path(along);
    const top = base.offset(0, height), posts = base.anchors({ spacing }).map((at) => API.rod("post", { radius: post, height, mat }).pin(at, { by: "root" }));
    const wires = Array.from({ length: lines }, (_, i) => API.tube("line", { path: base.offset(0, height * (i + 1) / (lines + 1)), radius: mm(4), mat, through: true }));
    return API.group(name, [posts, API.tube("handrail", { path: top, radius: rail, mat, through: true }), wires]);
  };
  b.truss = (...args) => {
    const [name, lower, upper, o] = typeof args[0] === "string" ? args : ["truss", ...args], { bays, chord, web, mat } = dims(o, { bays: 6, chord: mm(40), web: mm(22) }), [a, c] = [API.path(lower), API.path(upper)];
    const low = a.sample({ count: bays + 1 }), high = c.sample({ count: bays + 1 }), rod = (label, p, q) => API.rod(label, { radius: web, mat, through: true }).between(p, q);
    return API.group(name, [API.tube("lower chord", { path: a, radius: chord, mat, through: true }), API.tube("upper chord", { path: c, radius: chord, mat, through: true }), low.map((p, i) => rod("post", p, high[i])), low.slice(1).map((p, i) => (i < bays / 2 ? rod("diagonal", low[i + 1], high[i]) : rod("diagonal", low[i], high[i + 1])))]);
  };
  API.building = Object.freeze(b);
})();

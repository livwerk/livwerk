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
    const [name, o] = named(args, "door"), { frame, depth, mat, leaf, ...door } = dims(o, { frame: mm(45), depth: mm(100), thick: mm(40), limit: 95, play: mm(3), handle: "knob" });
    return API.recipe((size) => {
      const jamb = API.board({ thick: frame, mat }), body = API.frame("frame", { size: [size.width, size.height, Math.min(depth, size.depth)], left: jamb, right: jamb, top: jamb }).center([0, 0, 0]);
      return API.group(name, [body, body.inside.face("front", door.thick).fit(API.furniture.door("swing", { mat: leaf ?? mat, ...door }))], { slots: { body } });
    });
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

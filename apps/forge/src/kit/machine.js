"use strict";
(() => {
  const m = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" && !/^M\d/.test(args[0]) ? args : [name, ...args]);
  const METRIC = { M2: [2, 4, 1.4, 1.6, 3.8, 2], "M2.5": [2.5, 5, 1.7, 2, 4.5, 2.5], M3: [3, 5.5, 2, 2.4, 5.5, 3], M4: [4, 7, 2.8, 3.2, 7, 4], M5: [5, 8, 3.5, 4.7, 8.5, 5], M6: [6, 10, 4, 5.2, 10, 6], M8: [8, 13, 5.3, 6.8, 13, 8], M10: [10, 16, 6.4, 8.4, 16, 10], M12: [12, 18, 7.5, 10.8, 18, 12], M16: [16, 24, 10, 14.8, 24, 16], M20: [20, 30, 12.5, 18, 30, 20] };
  m.metric = (size) => {
    const row = METRIC[size];
    if (!row) throw new Error("Unknown thread " + size + ". Options: " + Object.keys(METRIC).join(", "));
    const [d, flats, head, nut, cap, capHeight] = row;
    return { radius: mm(d / 2), clearance: mm(d / 2 + Math.max(0.2, d * 0.05)), tapped: mm(d * 0.425), flats: mm(flats), head: mm(head), nut: mm(nut), cap: mm(cap / 2), capHeight: mm(capHeight) };
  };
  const hex = (flats) => Array.from({ length: 6 }, (_, i) => [flats / Math.sqrt(3) * API.cosd(i * 60), flats / Math.sqrt(3) * API.sind(i * 60)]);
  const steel = () => API.mat.steel();
  m.bolt = (...args) => {
    const [name, size, o] = named(args, "bolt"), { length, head, mat } = dims(o, { length: mm(20), head: "hex" }), g = m.metric(size);
    const top = head === "hex" ? API.slab("head", { outline: hex(g.flats), depth: g.head, round: g.head * 0.08 }).at([0, 0, 0]) : API.cyl("head", { radius: g.cap, height: g.capHeight, round: mm(0.4) }).at([0, 0, 0]);
    if (head === "socket") top.subtract(API.slab("key", { outline: hex(g.radius * 1.6), depth: g.capHeight }).at([0, g.capHeight * 0.45, 0]));
    const shank = API.cyl("shank", { radius: g.radius, height: length, round: g.radius * 0.2 }).at([0, -length, 0]);
    return API.group(name, [top, shank], { mat: mat ?? steel(), through: true, spots: { seat: [0, 0, 0], tip: [0, -length, 0], axis: shank.axis } }).port("seat", { axis: shank.axis, seat: shank.top, type: "plug", size: g.radius * 2, play: (g.clearance - g.radius) * 2 });
  };
  m.nut = (...args) => {
    const [name, size, o] = named(args, "nut"), { mat } = dims(o, {}), g = m.metric(size);
    return API.slab(name, { outline: hex(g.flats), depth: g.nut, round: g.nut * 0.08, holes: [Array.from({ length: 28 }, (_, i) => [g.radius * API.cosd(i * 360 / 28), g.radius * API.sind(i * 360 / 28)])], mat: mat ?? steel(), through: true });
  };
  m.washer = (...args) => {
    const [name, size, o] = named(args, "washer"), { mat } = dims(o, {}), g = m.metric(size), r = g.clearance, out = g.flats * 0.62, h = g.radius * 0.35;
    return API.lathe(name, { mat: mat ?? steel(), through: true, profile: [{ radius: r, height: 0 }, { radius: out, height: 0 }, { radius: out, height: h }, { radius: r, height: h }, { radius: r, height: 0 }] });
  };
  m.fasten = (face, at, size, o) => {
    const { length, head, washer, mat, hole, depth } = dims(o, { length: mm(20), head: "hex", washer: true, hole: "hole" }), g = m.metric(size), list = Array.isArray(at) && typeof at[0] !== "number" ? at : [at];
    const holes = face.drill(list, { name: hole, radius: g.clearance, depth });
    return holes.map(({ mouth }) => {
      const ring = washer ? [m.washer(size, { mat }).on(mouth, { follow: true, by: "origin" })] : [], bolt = m.bolt(size, { length, head, mat }).on(mouth, { follow: true, by: "origin", gap: washer ? g.radius * 0.35 : 0 });
      return API.group("fastener", [bolt, ...ring], { through: true });
    });
  };
  m.standoff = (...args) => {
    const [name, size, o] = named(args, "standoff"), { height, mat, radius } = dims(o, { height: mm(8) }), g = m.metric(size);
    const post = API.cyl(name, { radius: radius ?? g.radius * 2.1, height, mat, round: mm(0.3) });
    post.top.drill([0, 0], { radius: g.tapped, depth: height * 0.85 });
    return post;
  };
  m.bearing = (...args) => {
    const [name, o] = named(args, "bearing"), { bore, outer, width, balls, mat } = dims(o, { bore: mm(8), outer: mm(22), width: mm(7), balls: 8 }), a = bore / 2, d = outer / 2, wall = (d - a) * 0.28, mid = (a + d) / 2, r = (d - a) / 2 - wall * 0.55;
    const ring = (label, from, to) => API.lathe(label, { profile: [{ radius: from, height: -width / 2 }, { radius: to, height: -width / 2, round: wall * 0.2 }, { radius: to, height: width / 2, round: wall * 0.2 }, { radius: from, height: width / 2 }, { radius: from, height: -width / 2 }] });
    const inner = ring("inner", a, a + wall), outerRing = ring("outer", d - wall, d), set = Array.from({ length: balls }, (_, i) => API.ball("ball", { radius: r, through: true }).center([mid * API.sind(i * 360 / balls), 0, mid * API.cosd(i * 360 / balls)]));
    return API.group(name, [inner, outerRing, set], { mat: mat ?? steel(), spots: { axis: inner.axis } }).port("bore", { axis: inner.axis, seat: inner.top, type: "plug", size: bore, play: mm(0.05) }).port("seat", { axis: outerRing.axis, seat: outerRing.bottom, type: "plug", size: outer, play: mm(0.05) });
  };
  m.shaft = (...args) => {
    const [name, o] = named(args, "shaft"), { radius, length, chamfer, mat } = dims(o, { chamfer: mm(0.5) }), rod = API.cyl(name, { radius, height: length, mat: mat ?? steel(), round: 0 });
    if (chamfer) rod.edge("top").chamfer(chamfer).edge("bottom").chamfer(chamfer);
    return rod.port("end", { axis: rod.axis, seat: rod.top, type: "plug", size: radius * 2, play: mm(0.05) });
  };
  m.flange = (...args) => {
    const [name, o] = named(args, "flange"), { radius, thick, bore, bolts, size, hub, mat } = dims(o, { thick: mm(8), bore: 0, bolts: 4, size: "M6" }), g = m.metric(size), disc = API.cyl(name, { radius, height: thick, mat: mat ?? steel(), round: mm(0.5) });
    if (hub) disc.top.boss("hub", { radius: hub.radius, height: hub.height });
    if (bore) disc.top.cutout("bore", { radius: bore });
    const inner = hub?.radius ?? bore;
    disc.top.drill(API.ring(disc.top, { count: bolts, radius: (radius + inner) / 2 }), { name: "bolt", radius: g.clearance });
    return disc;
  };
  m.bracket = (...args) => {
    const [name, o] = named(args, "bracket"), { size, thick, holes, thread, gusset, mat } = dims(o, { thick: mm(4), holes: 2, thread: "M4" }), [w, h, d] = size, g = m.metric(thread);
    const foot = API.box("foot", { size: [w, thick, d] }).at([0, 0, 0]), back = API.box("back", { size: [w, h, thick] }).at([0, 0, (thick - d) / 2]);
    for (const face of [foot.top, back.front]) face.drill(API.line(face, { along: "right", count: holes, inset: w * 0.18 }), { radius: g.clearance });
    const ribs = gusset ? [-1, 1].map((s) => API.gusset("gusset", foot.top, back.front, { size: Math.min(h, d) * 0.45, thick, at: s * (w / 2 - thick / 2) })) : [];
    return API.union(name, foot, back, ...ribs, { mat: mat ?? steel() });
  };
  API.machine = Object.freeze(m);
})();

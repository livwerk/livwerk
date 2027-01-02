"use strict";
(() => {
  const c = {};
  const { mm } = API, dims = (o, d) => ({ ...d, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v !== undefined)) });
  const named = (args, name) => (typeof args[0] === "string" ? args : [name, ...args]);
  c.standoffs = (floor, at, o) => {
    const { height, radius, thread, name } = dims(o, { height: mm(6), thread: "M3", name: "standoff" }), g = API.machine.metric(thread), list = [...at];
    const posts = list.map((x, i) => floor.boss(name + (i + 1), { radius: radius ?? g.radius * 2, height, at: x }));
    return posts;
  };
  c.enclosure = (...args) => {
    const [name, o] = named(args, "enclosure"), { size, wall, lid, lip, round, mat, lidMat, play, screws, vents, feet, board } = dims(o, { wall: mm(2), lid: mm(6), lip: mm(2), round: mm(2), play: mm(0.2) }), [w, h, d] = size, body = h - lid;
    const base = API.box("base", { size: [w, body, d], mat, round: 0 }).round(round, ["upright", "bottom"]).at([0, 0, 0]).shell({ wall, open: "top" });
    const cover = API.box("lid", { size: [w, lid, d], mat: lidMat ?? mat, round: 0 }).round(round, ["upright", "top"]).at([0, body, 0]).shell({ wall, open: "bottom" });
    const inner = base.inside, parts = [base, cover];
    if (lip) parts.push(API.region("lip", { size: [w - 2 * wall - 2 * play, lip * 2, d - 2 * wall - 2 * play], center: [0, body, 0] }).fit(({ width, height, depth }) => API.shell("lip", { size: [width, height, depth], wall: wall * 0.6, open: ["top", "bottom"], mat: lidMat ?? mat, through: true })));
    if (screws) {
      const { thread = "M3", inset = mm(7) } = screws, g = API.machine.metric(thread), marks = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, z]) => [x * (w / 2 - inset), z * (d / 2 - inset)]);
      const posts = marks.map(([x, z]) => API.cyl("post", { radius: g.radius * 2, height: body - wall, mat, round: 0, through: true }).at([x, wall, z]));
      posts.forEach((p) => p.top.drill([0, 0], { radius: g.tapped, depth: mm(10) }));
      parts.push(posts);
      cover.top.drill(marks, { name: "screw", radius: g.clearance, counterbore: { radius: g.cap + mm(0.3), depth: Math.min(wall * 0.6, g.capHeight) } });
    }
    if (vents) { const { side = "back", count = 8, size: slot = mm([2, 24]), gap = mm(3) } = vents; base[side].vents({ count, gap, size: slot, round: slot[0] * 0.45, depth: wall * 1.5 }); }
    if (feet) parts.push(base.bottom.feet({ inset: mm(12), radius: mm(6), height: mm(3), mat: API.mat.rubber(), ...(feet === true ? {} : feet) }));
    if (board) {
      const { size: [bw, bd], rise = mm(5), thick = mm(1.6), mat: green } = board;
      parts.push(API.box("board", { size: [bw, thick, bd], mat: green ?? { color: "#1f6b45", rough: 0.5 } }).at([0, wall + rise, 0]), [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([x, z]) => API.cyl("spacer", { radius: mm(2.5), height: rise, mat, round: 0 }).at([x * (bw / 2 - mm(4)), wall, z * (bd / 2 - mm(4))])));
    }
    const host = API.group(name, parts, { slots: { base, lid: cover } });
    return Object.defineProperty(host, "space", { configurable: true, value: inner });
  };
  API.casing = Object.freeze(c);
})();

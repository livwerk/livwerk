"use strict";
(() => {
  const { V, Fr, WORDS, Piece, Spot, dim, relate } = K;
  const ready = (p, what) => {
    if (p.ids) throw new Error(K.say(p) + " is already built. Call " + what + " before rendering or build()");
    return p;
  };
  const push = (p, step) => {
    K.hold(p);
    p.spec = { ...p.spec, steps: [...p.spec.steps, { n: 0, ...step }] };
    K.touch(p);
    return p.spec.steps.length - 1;
  };
  const swap = (p, at, how) => {
    p.spec = { ...p.spec, steps: p.spec.steps.map((s, i) => (i === at ? { ...s, how: { ...s.how, ...how } } : s)) };
    K.touch(p);
  };
  const facing = (dirs) => ({ any: dirs.map((dir) => ({ facing: { dir, deg: 10 } })) });
  K.work.shell = { say: "shell", run: (id, { how: { wall, open } }) => engine.call("mesh.shell", { id, thickness: wall, ...(open.length && { sel: facing(open) }) }) };
  K.law("shell", {
    fields: ["wall"],
    solve({ wall, open }, { body }, { unit }) {
      const k = K.scaleOf(body) / unit, full = body.stood ?? body, lo = V.mul([0, 1, 2].map((i) => full.sup(V.mul(Fr.ID.m[i], -1))), -k), hi = V.mul([0, 1, 2].map((i) => full.sup(Fr.ID.m[i])), k);
      for (const side of K.facesOfBox) if (!open.includes(side)) { const i = K.axisOfFace(side); if (WORDS[side][i] > 0) hi[i] -= wall; else lo[i] += wall; }
      const size = V.sub(hi, lo).map((x) => dim(x, "space inside the shell"));
      return { spaces: { inside: { size, f: { ...Fr.ID, t: V.mul(V.mix(lo, hi, 0.5), 1 / k) } } }, wall: wall / k };
    },
    apply: (p, op) => { if (op.step !== undefined) swap(p, op.step, { wall: op.value.wall }); },
    tell: ({ spaces }) => ({ inside: spaces.inside.size }),
    measure(p, { data: { wall, open }, value: { spaces: { inside: { size, f } } } }) {
      const s = p.size;
      return K.facesOfBox.filter((side) => !open.includes(side)).map((side) => {
        const d = WORDS[side], i = K.axisOfFace(side), [u, v] = [0, 1, 2].filter((k) => k !== i), far = p.stood.sup(d);
        const from = [[0, 0], [0.31, 0.27], [-0.29, 0.33], [0.33, -0.3], [-0.27, -0.31]].map(([a, b]) => { const q = [...f.t]; q[u] += a * size[u] / s; q[v] += b * size[v] / s; return [...q, ...d]; });
        const walls = K.castOn(p, from).filter(Boolean).map((h) => (far - V.dot(h.p, d)) * s), actual = walls.reduce((a, b) => (Math.abs(b - wall) < Math.abs(a - wall) ? b : a), walls[0] ?? 0);
        return { what: "wall " + side, expected: wall, actual, error: Math.abs(actual - wall), tolerance: wall * 0.02, unit: "m" };
      });
    },
  });
  Piece.prototype.shell = function (o) {
    K.options(o, ["wall", "open"], "shell");
    const wall = dim(o.wall, "shell wall"), open = o.open === false ? [] : [].concat(o.open ?? "top"), p = ready(this, "shell");
    open.forEach(K.axisOfFace);
    if (K.relations(p).some((op) => op.kind === "shell")) throw new Error(K.say(p) + " is already hollow");
    if (2 * wall >= Math.min(...K.glance(() => p.extent)) * K.scaleOf(p)) throw new Error(K.say(p) + " is too thin for a " + wall * 1000 + " mm wall");
    const step = push(p, { op: "shell", how: { wall: wall / K.scaleOf(p), open: open.map((side) => WORDS[side]) } }), op = relate(p, "shell", { wall, open }, { body: p }, { owner: p });
    op.step = step;
    return K.openSpaces(p, op);
  };

  const keepSharp = (p, pairs) => {
    const c = K.core(p);
    if (["box", "cylinder", "extrude"].includes(c.kind)) c.opts = { ...c.opts, keep: [...(c.opts.keep ?? []), ...pairs] };
  };
  K.work.edge = { say: "shape edges", run: (id, { how: { width, segments, pair, around } }) => engine.call("mesh.bevel", { id, width, segments, ...(around ? { face: [around] } : { sel: facing(pair) }) }) };
  const SIDES = ["left", "top", "front", "right", "bottom", "back"];
  const around = (p, d) => (K.core(p).kind === "cylinder" ? [[...d, ...d]] : SIDES.map((w) => WORDS[w]).filter((w) => !V.dot(w, d)).map((w) => [...d, ...w]));
  const trim = (p, dirs, width, segments) => {
    dim(width, segments > 1 ? "edge radius" : "chamfer width");
    ready(p, "edge shaping");
    const w = width / K.scaleOf(p);
    if (dirs.length > 1) keepSharp(p, [[...dirs[0], ...dirs[1]]]);
    else keepSharp(p, around(p, dirs[0]));
    push(p, { op: "edge", how: { width: w, segments, ...(dirs.length > 1 ? { pair: dirs } : { around: dirs[0] }) } });
    K.relate(p, segments > 1 ? "rounding" : "chamfer", { width, sides: dirs.map(K.sideWord) }, {}).step = p.spec.steps.length - 1;
    return p;
  };
  const shapedEdge = { plain: true, fields: ["width"], apply: (p, op) => { if (op.step !== undefined) swap(p, op.step, { width: op.data.width / K.scaleOf(p) }); } };
  K.law("chamfer", shapedEdge);
  K.law("rounding", shapedEdge);
  K.Line.prototype.chamfer = function (width) { return trim(this.piece, pair(this), width, 1); };
  K.Line.prototype.round = function (radius) { return trim(this.piece, pair(this), radius, 6); };
  const pair = (line) => {
    if (!line.sides || line.sides.length !== 2) throw new Error("Choose the edge where two faces meet: part.edge(\"top\", \"front\")");
    return line.sides;
  };
  K.Line.prototype.ends = function () {
    const [a, b] = pair(this), along = V.norm(V.cross(a, b)), words = (d) => SIDES.find((w) => V.dot(WORDS[w], d) > 1 - 1e-9);
    return [-1, 1].map((s) => this.piece.corner(words(a), words(b), words(V.mul(along, s))));
  };
  const one = (edge) => {
    if (!edge.face) throw new Error("Choose a whole face edge like part.edge(\"top\"), or two faces like part.edge(\"top\", \"front\")");
    return [edge.face];
  };
  K.Edge.prototype.chamfer = function (width) { return trim(this.owner, one(this), width, 1); };
  K.Edge.prototype.round = function (radius) { return trim(this.owner, one(this), radius, 6); };

  K.law("gusset", {
    fields: ["size", "thick", "at", "hollow"],
    tied: ["outline", "depth"],
    solve({ size: [w, h], at }, { a, b }, { space }) {
      const unit = K.scaleOf(space), [A, B] = [a, b].map((x) => { const it = K.faceOf(x), f = it.piece ? it.piece.seen(space) : Fr.ID; return { p: Fr.point(f, it.t), n: V.norm(Fr.dir(f, K.faceNormal(it))), it, f }; }), way = V.cross(B.n, A.n);
      if (Math.abs(V.dot(A.n, B.n)) > 1e-6) throw new Error("gusset needs two faces that meet at a right angle");
      const c = V.add(V.add(V.mul(A.n, V.dot(A.p, A.n)), V.mul(B.n, V.dot(B.p, B.n))), V.mul(way, V.dot(A.p, way) + (at ?? 0)));
      return { outline: [[0, 0], [w, 0], [0, h]], f: { m: [B.n, A.n, way], t: c, s: 1, flip: false }, unit };
    },
    apply(p, op) {
      const { size: [w, h], thick, hollow = 0 } = op.data, arc = Array.from({ length: 11 }, (_, i) => { const t = i / 10, k = 4 * t * (1 - t) * hollow / 2; return [w * (1 - t) * (1 - k), h * t * (1 - k)]; });
      K.reshape(p, { outline: hollow ? [[0, 0], ...arc] : op.value.outline, depth: thick });
    },
    pose: (me, rough, { value: { f } }) => ({ ...rough, m: f.m, t: f.t }),
    measure: (p, { value: { f } }) => { const e = V.len(V.sub(p.local().t, f.t)); return [{ what: "corner", expected: 0, actual: e, error: e, unit: "m" }]; },
  });
  API.gusset = (...args) => {
    const [name, a, b, o] = K.specArgs(args, "gusset"), { size, thick, at, hollow, ...style } = o ?? {};
    if (!(a instanceof Spot) || !(b instanceof Spot)) throw new Error("gusset(name, floor.top, wall.front, { size, thick }) needs two faces");
    const p = API.plate(name, { round: 0, ...style, outline: [[0, 0], [1, 0], [0, 1]], depth: dim(thick, "gusset thickness") });
    relate(p, "gusset", { size: typeof size === "number" ? [size, size] : K.dims(size, 2, "gusset size"), thick, at, hollow }, { a, b });
    return p;
  };

  const PLAY = { press: 0, snug: 0.0001, sliding: 0.0003, loose: 0.0006 };
  K.playOf = (x = "snug") => {
    if (typeof x === "number") return dim(x, "play", true);
    if (!(x in PLAY)) throw new Error("play must be meters per side or one of " + Object.keys(PLAY).join(", "));
    return PLAY[x];
  };
  API.mortise = (end, into, o = {}) => {
    K.options(o, ["size", "radius", "round", "depth", "play", "room", "name", "at"], "mortise");
    if (!(end instanceof Spot) || !(into instanceof Spot)) throw new Error("mortise(rail.tip, leg.front, { depth }) needs the end that enters, then the face it enters");
    const { name = "tenon", depth, play, room = 0, at = [0, 0], ...shape } = o, it = K.faceOf(end), full = K.glance(() => K.faceFrame(it).size), other = K.faceOf(into);
    if (!shape.size && shape.radius === undefined) {
      if (it.disc) shape.radius = it.disc * K.scaleOf(it.piece);
      else shape.size = full;
    }
    const facing = K.glance(() => V.dot(end.find(null).n, into.find(null).n));
    if (facing > -0.999) throw new Error("mortise needs the end to face straight into the part");
    const tenon = K.shapeFace(end, name, { ...shape, height: dim(depth, "tenon depth"), at }, "add"), op = K.relations(it.piece).at(-1);
    const turned = shape.size && K.glance(() => {
      const u = (f, q) => Fr.dir(q.seen(null), f.m[K.faceAxes(f)[0]]);
      return Math.abs(V.dot(u(it, it.piece), u(other, other.piece))) < 0.5;
    });
    const mark = new K.Anchor(new K.Cell("foot-of", {}, { face: end, room: tenon }, { owner: it.piece }));
    return { tenon, mortise: K.shapeFace(into, name + " in " + it.piece.name, { at: mark }, "cut", undefined, { op, play: K.playOf(play), room: dim(room, "mortise room", true), turned }) };
  };
  K.law("foot-of", { solve: (_, { face, room }, { of }) => {
    const it = K.faceOf(face), n = K.faceNormal(it), c = of(room).f.t;
    return { items: [{ p: V.sub(c, V.mul(n, V.dot(V.sub(c, it.t), n))), n }] };
  } });
})();

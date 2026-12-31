"use strict";
(() => {
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1), AXES = [Z, Y, X];
  const lift = (f, l) => ({ ...l, p: Fr.point(f, l.p), d: V.norm(Fr.dir(f, l.d)), r: (l.r ?? 0) * f.s });

  const axisOf = (p) => {
    const s = p.spec, big = (l) => Math.max(...l.map((q) => q[0]));
    if (p.spots?.axis) {
      const a = p.spots.axis, at = a.find(p);
      return { p: at.p, d: at.n, r: a.line?.().r ?? 0 };
    }
    if (p.spec.chain || p.shell) return lift(p.kids[0].local(), axisOf(p.kids[0]));
    if (p.kids.length) {
      const [a, ...l] = K.grown(p).map((k) => lift(k.local(), axisOf(k)));
      if (l.some((b) => V.len(V.cross(a.d, b.d)) > 1e-4 || V.len(V.cross(V.sub(a.p, b.p), a.d)) > 1e-5)) throw new Error(K.say(p) + " has multiple part axes. Specify the child part (" + p.name + ".inner(\"" + K.grown(p)[0].name + "\").axis) or define { spots: { axis: child.axis } } when grouping");
      return a;
    }
    if (p.kind === "cylinder") return { p: [0, 0, 0], d: Y, r: Math.max(s.r, s.r_top) };
    if (p.kind === "ball") return { p: [0, 0, 0], d: Y, r: Math.max(...s.r), round: true };
    if (p.kind === "lathe") return { p: [0, p.mid[1], 0], d: Y, r: big(s.profile) };
    if (p.kind === "torus") return { p: [0, 0, 0], d: Y, r: s.r };
    if (p.kind === "extrude") return { p: p.mid, d: Z, r: 0 };
    if (p.path) {
      const l = p.path(), a = l[0], b = l.at(-1);
      return { p: V.mix(a, b, 0.5), d: V.norm(V.sub(b, a)), r: [].concat(s.r)[0] };
    }
    return { p: p.mid, d: Y, r: 0 };
  };

  class Line extends Spot {
    constructor(piece, label, read, off = [0, 0, 0]) {
      super(piece, Y, {});
      Object.assign(this, { label, read, off });
    }
    line() {
      if (this.kept?.stamp !== (this.piece.stamp ?? 0) || !this.kept) this.kept = { stamp: this.piece.stamp ?? 0, l: this.read() };
      const l = this.kept.l;
      return { ...l, p: V.add(l.p, this.off), mouth: l.mouth && V.add(this.back ? l.other : l.mouth, this.off), out: l.out && (this.back && l.through ? neg(l.out) : l.out) };
    }
    find(space) {
      const f = this.piece.seen(space), l = this.line();
      return { p: Fr.point(f, l.mouth ?? l.p), n: V.norm(Fr.dir(f, l.out ?? l.d)), m: [X, Y, Z].map((a) => Fr.dir(f, a)), who: null };
    }
    slide(o) {
      return Object.assign(new Line(this.piece, this.label, this.read, V.add(this.off, K.offset(o, (a) => this.piece.sup(a), K.say(this.piece)))), { sides: this.sides });
    }
    turn() {
      throw new Error(K.say(this.piece) + " " + this.label + " is an axis or edge and does not support turn");
    }
    get far() {
      if (!this.line().mouth) throw new Error(K.say(this.piece) + " " + this.label + " is not a hole and has no far end");
      return Object.assign(new Line(this.piece, this.label, this.read, this.off), { back: !this.back });
    }
    get radius() {
      return this.line().r;
    }
    get size() {
      return this.line().size;
    }
    get depth() {
      return this.line().depth;
    }
    get through() {
      return this.line().through;
    }
  }

  class Corner extends Spot {
    constructor(piece, label, dirs) {
      super(piece, V.norm(dirs.reduce(V.add)), {});
      Object.assign(this, { label, dirs });
    }
    find(space) {
      const f = this.piece.seen(space);
      return { p: Fr.point(f, meet(this.piece, this.dirs)), n: V.norm(Fr.dir(f, this.d)), m: [X, Y, Z].map((a) => Fr.dir(f, a)), who: null };
    }
  }
  const meet = (p, dirs) => dirs.reduce((q, d) => V.add(q, V.mul(d, p.sup(d) - V.dot(q, d))), p.mid);
  const sides = (p, l, n, what) => {
    const dirs = l.map((w) => WORDS[w]);
    if (l.length !== n || dirs.some((d) => !d) || dirs.some((d, i) => dirs.some((e, k) => k > i && V.dot(d, e)))) throw new Error(K.say(p) + " " + what);
    return dirs;
  };

  const cutsOf = (p) => {
    const names = p.kind === "csg" ? new Map(K.insides(p)) : null, out = [], n = new Map();
    const walk = (q) => {
      if (q.kind === "csg") q.kids.forEach((k, i) => (i && K.stepOf(q, i).op === "subtract" ? K.ends(k).forEach((t) => out.push([t, q])) : i && K.stepOf(q, i).op !== "union" ? 0 : walk(k)));
      else if (q.kind === "group") q.kids.forEach(walk);
    };
    walk(p);
    out.forEach(([t]) => n.set(t.name, (n.get(t.name) ?? 0) + 1));
    const seen = new Map();
    return out.map(([tool, host]) => {
      seen.set(tool.name, (seen.get(tool.name) ?? 0) + 1);
      return { tool, host, name: names?.get(tool) ?? tool.name + (n.get(tool.name) > 1 ? "#" + seen.get(tool.name) : "") };
    });
  };
  const bore = (root, { tool, host }) => {
    const f = tool.seen(host), half = V.mul(tool.extent, 0.5 * f.s), at = Fr.point(f, tool.mid), step = K.stepOf(host, host.kids.find((k) => K.ends(k).includes(tool)));
    const round = tool.kind === "cylinder", r = round ? tool.spec.r * f.s : 0, ways = [X, Y, Z].map((a) => V.norm(Fr.dir(f, a))), rim = (step.round ?? step.chamfer ?? 0) * 1.5 + 5e-4, id = K.bare(host);
    const along = (k) => {
      const d = ways[k], [u, w] = [0, 1, 2].filter((i) => i !== k), wide = round ? [r, r] : [half[u], half[w]];
      const [a, b] = [1, -1].map((way) => {
        const dir = V.mul(d, way), rays = [1.02, 1.3].flatMap((g) => Array.from({ length: 8 }, (_, i) => {
          const [c, q] = [API.cosd(i * 45), API.sind(i * 45)], m = round ? 1 : 1 / Math.max(Math.abs(c), Math.abs(q));
          return [...V.add(V.add(at, V.mul(dir, half[k] + 1e-4)), V.add(V.mul(ways[u], (wide[0] * g + rim) * c * m), V.mul(ways[w], (wide[1] * g + rim) * q * m))), ...neg(dir)];
        }));
        const far = K.feel({ ids: [id], rays, raw: true }).filter((h) => h && V.dot(h.slice(3), dir) > 0.5).map((h) => V.dot(V.sub(h.slice(0, 3), at), dir)).filter((x) => x > -half[k]);
        const most = far.map((x) => far.filter((y) => Math.abs(x - y) < 1e-5).length), top = Math.max(...most);
        return { open: far.length > 0, at: !far.length ? half[k] : top * 3 >= far.length ? far[most.indexOf(top)] : Math.max(...far) };
      });
      return { d, wide, a, b, depth: a.at + b.at, sides: [u, w] };
    };
    const hug = ({ d, wide, a, b, sides }) => {
      const mid = V.add(at, V.mul(d, (a.at - b.at) / 2)), rays = [0, 1].flatMap((i) => [1, -1].flatMap((s) => [-0.6, 0, 0.6].map((t) => [...V.add(mid, V.mul(ways[sides[1 - i]], wide[1 - i] * t)), ...V.mul(ways[sides[i]], s)])));
      return K.feel({ ids: [id], rays, raw: true }).filter((h, k) => h && Math.abs(V.len(V.sub(h.slice(0, 3), rays[k].slice(0, 3))) - wide[k < 6 ? 0 : 1]) < wide[k < 6 ? 0 : 1] * 0.03 + 1e-4).length;
    };
    const { d, wide, a, b, depth } = round ? along(1) : [0, 1, 2].map(along).map((x) => ({ ...x, hug: x.a.open || x.b.open ? hug(x) : -1 })).sort((x, y) => y.hug - x.hug || x.depth - y.depth)[0];
    const g = host === root ? Fr.ID : host.seen(root), up = (a.open === b.open ? V.dot(Fr.dir(g, d), [0.01, 1, 0.1]) >= 0 : a.open) ? 1 : -1;
    const spot = (s) => Fr.point(g, V.add(at, V.mul(d, s * up > 0 ? a.at : -b.at))), way = V.norm(Fr.dir(g, V.mul(d, up)));
    return { p: Fr.point(g, V.add(at, V.mul(d, (a.at - b.at) / 2))), d: way, r: r * g.s, out: way, mouth: spot(1), other: spot(-1), depth: depth * g.s, through: a.open && b.open, size: wide.map((x) => 2 * x * g.s), ways: ways.filter((w) => w !== d).map((w) => V.norm(Fr.dir(g, w))) };
  };

  Object.defineProperty(Piece.prototype, "axis", { get() { return new Line(this, "axis", () => axisOf(this)); } });
  Object.assign(Piece.prototype, {
    holes(name) {
      const l = cutsOf(this).filter((c) => name === undefined || c.name === name || c.tool.name === name);
      return l.map((c) => new Line(this, c.name, () => bore(this, c)));
    },
    hole(name) {
      const l = this.holes(name);
      if (l.length === 1) return l[0];
      const all = cutsOf(this).map((c) => c.name);
      throw new Error(K.say(this) + (l.length ? ": " + (name === undefined ? "multiple holes. Specify one: " : "multiple holes named " + name + ". Specify one: ") + l.map((x) => x.label).join(", ") : all.length ? " has no hole named " + name + ". Available: " + all.join(", ") : " has no holes. Create holes with subtract"));
    },
    edge(...l) {
      if (l.length < 2) return K.rim(this, l[0]);
      const dirs = sides(this, l, 2, "Select an intersection with .edge(\"front\", \"left\"), a face with .edge(\"front\") or the nearest edge with .edge([x, y, z])"), c = V.cross(...dirs), d = V.dot(c, [1, 1, 1]) < 0 ? neg(c) : c;
      return Object.defineProperty(Object.assign(new Line(this, "edge(" + l.join(", ") + ")", () => ({ p: meet(this, dirs), d, r: 0 })), { sides: dirs }), "rim", { get: () => K.rim(this, l) });
    },
    corner(...l) {
      return new Corner(this, "corner(" + l.join(", ") + ")", sides(this, l, 3, "corner requires three intersecting faces: .corner(\"front\", \"left\", \"top\")"));
    },
  });
  Object.assign(K, { Line, Corner, axisOf });
  K.square = (a, b) => AXES.find((x) => [a, b].every((d) => V.len(V.flat(x, d)) > 0.5)) ?? null;
})();

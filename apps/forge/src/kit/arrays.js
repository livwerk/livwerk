"use strict";
(() => {
  const { Fr, V, Piece, Anchor, dim, designRule } = K;
  const countOf = K.patternCount = (n) => {
    if (!Number.isInteger(n) || n < 1 || n > 100000) throw new Error("Pattern count must be an integer from 1 to 100000");
    return n;
  };
  const pairMap = (list, closed, fn, keys = [], except) => {
    if (!Array.isArray(list) || typeof fn !== "function") throw new Error("Expected an array and a pair callback");
    const result = [];
    const n = list.length, end = closed && n > 2 ? n : n - 1;
    for (let i = 0; i < end; i++) {
      if (except?.includes(keys[i] ?? i)) continue;
      const a = list[i], b = list[(i + 1) % n], p = fn(a, b, i, keys[i]);
      if (p instanceof Piece) designRule(p, "edge", { closed, index: i, count: n, side: keys[i] }, [a, b]);
      result.push(p);
    }
    return result;
  };
  API.pairs = (list, fn) => pairMap(list, false, fn);
  API.cycle = (list, fn) => pairMap(list, true, fn);
  API.loop = (list, o, fn) => {
    if (typeof o === "function") return API.cycle(list, o);
    const t = o?.along;
    if (!(Number.isFinite(t) && t >= 0 && t <= 1)) throw new Error("loop along must be between 0 and 1");
    return API.cycle(list, (a, b, i) => fn(a.along(t), b.along(t), i));
  };
  const pattern = (list, kind, closed, options, sides = []) => {
    const props = {
      edges: { value: (o, fn) => {
        const skip = o?.except == null ? [] : [].concat(o.except);
        if (skip.some((x) => !sides.includes(x) && !Number.isInteger(x))) throw new Error("Unknown edge in except");
        return pairMap(list, closed, fn ?? o, sides, skip);
      } },
      pairs: { value: (fn) => API.pairs(list, fn) },
      loop: { value: (o, fn) => API.loop(list, o, fn) },
      map: { value: (fn, self) => {
        const out = Array.prototype.map.call(list, (a, i) => {
          const item = fn.call(self, a, i, list);
          if (item instanceof Piece && a instanceof Anchor) designRule(item, kind, { ...options, index: i, count: list.length }, [a]);
          return item;
        });
        return pattern(out, kind, closed, options, sides);
      } },
    };
    sides.forEach((s, i) => { props[s] = { get: () => [list[i], list[(i + 1) % list.length]] }; });
    return Object.defineProperties(list, props);
  };
  const mount = (face) => {
    const { p, f, n, axes: [u, v], size } = K.faceData(face);
    const make = (x, y) => {
      const point = [0, 0, 0];
      point[u] = x;
      point[v] = y;
      return new Anchor(f, n, point, p, V.norm(point));
    };
    return { make, width: size[u], height: size[v], u, v, f, p, n };
  };
  API.ring = (face, o) => {
    K.options(o, ["count", "radius", "from", "span"], "ring");
    const { count, radius = "100%", from = 0, span = 360 } = o;
    countOf(count);
    if (!Number.isFinite(from) || !Number.isFinite(span) || !span || Math.abs(span) > 360) throw new Error("Invalid ring angle or span");
    const { make, width, height } = mount(face);
    const r = dim(K.amount(radius, Math.min(width, height) / 2, "ring"), "ring radius", true);
    const closed = Math.abs(span) === 360;
    const list = Array.from({ length: count }, (_, i) => {
      const a = from + span * i / (closed ? count : Math.max(1, count - 1));
      return make(r * API.sind(a), r * API.cosd(a));
    });
    return pattern(list, "ring", closed, { radius, span, from });
  };
  const corners = (face, o = {}) => {
    K.options(o, ["inset"], "corners");
    const { make, width, height, u, v } = mount(face);
    const { inset = 0 } = o, [x, y] = Array.isArray(inset) ? inset : [inset, inset];
    const a = width / 2 - dim(x, "inset", true), b = height / 2 - dim(y, "inset", true);
    if (!(a > 0 && b > 0)) throw new Error("Corner inset exceeds half the surface size");
    const sides = [K.facesOfBox[v], K.facesOfBox[u + 3], K.facesOfBox[v + 3], K.facesOfBox[u]];
    return pattern([make(a, b), make(-a, b), make(-a, -b), make(a, -b)], "corners", true, { inset }, sides);
  };
  const grid = (width, height, options, make, strip) => {
    const { rows, columns, gap = 0 } = options;
    countOf(countOf(rows) * countOf(columns));
    dim(gap, "grid gap", true);
    const w = dim((width - gap * (columns - 1)) / columns, "cell width");
    const h = dim((height - gap * (rows - 1)) / rows, "cell height");
    const x = (i) => (columns - 1 - 2 * i) * (w + gap) / 2, y = (i) => (rows - 1 - 2 * i) * (h + gap) / 2;
    const lines = Array.from({ length: rows }, (_, j) => Array.from({ length: columns }, (_, i) => make(x(i), y(j), w, h)));
    const vertical = [], horizontal = [];
    if (gap > 0) {
      for (let i = 1; i < columns; i++) vertical.push(strip(x(i - 0.5), 0, gap, height));
      for (let j = 1; j < rows; j++) for (let i = 0; i < columns; i++) horizontal.push(strip(x(i), y(j - 0.5), w, gap));
    }
    const boundary = lines.flatMap((row, i) => row.filter((_, j) => !i || !j || i === rows - 1 || j === columns - 1));
    return { cells: lines.flat(), rows: lines, columns: lines[0].map((_, i) => lines.map((row) => row[i])), boundary, vertical, horizontal };
  };
  K.gridRooms = (r, o) => {
    const { size, f, meta } = K.regionData(r);
    const part = (x, y, w, h) => K.room({ ...f, t: Fr.point(f, [x, y, 0]) }, [w, h, size[2]], { ...meta, steps: [...(meta.steps ?? []), { grid: o, x, y }] });
    return grid(size[0], size[1], o, part, part);
  };
  API.gridOn = (face, o) => {
    const { width, height, make, u, v, f, p, n } = mount(face);
    const depth = dim(o.depth ?? 0.01, "grid depth");
    const part = (x, y, w, h) => {
      const center = V.mul(n, depth / 2), size = V.mul(n.map(Math.abs), depth);
      center[u] = x; center[v] = y; size[u] = w; size[v] = h;
      return K.room({ ...f, t: Fr.point(f, center) }, size, { owner: p, refs: [p], axis: n.findIndex(Boolean), steps: [{ grid: o, x, y }] });
    };
    const g = grid(width, height, o, part, part);
    g.anchors = pattern(g.cells.map((r) => {
      const q = Fr.pointBack(f, r.center);
      return make(q[u], q[v]);
    }), "grid", false, o);
    return g;
  };
  K.constructors.push(() => {
    const old = API.corners, around = API.around;
    API.corners = (a, ...args) => a instanceof K.Spot ? corners(a, ...args) : old(a, ...args);
    API.around = (a, ...args) => a instanceof K.Spot ? API.ring(a, args[0]).map(args[1]) : around(a, ...args);
  });
})();

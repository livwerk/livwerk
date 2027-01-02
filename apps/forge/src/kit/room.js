"use strict";
(() => {
  const { V, Fr, WORDS, Piece, Spot, Y, Z } = K;
  const faces = ["right", "bottom", "back", "left", "top", "front"];
  const sides = ["left", "right", "up", "down", "front", "back", "ownLeft", "ownRight"];
  const names = ["width", "height", "depth"];
  const positive = (x) => Number.isFinite(x) && x > 0;
  const axis = (d) => d.findIndex(Boolean);
  const check = (o, keys, who) => {
    if (!o || !K.record(o) || Object.keys(o).some((k) => !keys.includes(k))) throw new Error(who + " requires an object with only the following keys: " + keys.join(", "));
  };
  const meters = (x = 0) => {
    if (!Number.isFinite(x) || x < 0) throw new Error("gap must be nonnegative (meters)");
    return x;
  };
  const margins = (gap = 0, who) => {
    if (typeof gap !== "number") check(gap, faces, who + " gap");
    return faces.map((k) => meters(typeof gap === "number" ? gap : gap[k]));
  };
  const inset = (size, gap, who) => {
    const g = margins(gap, who), inner = size.map((x, i) => x - (g[i] + g[i + 3])), i = inner.findIndex((x) => !positive(x));
    if (i >= 0) throw new Error(who + " leaves no usable " + names[i] + ". Reduce gap");
    return [inner, size.map((_, i) => (g[i] - g[i + 3]) / 2)];
  };
  const trackSizes = (tracks, available) => {
    let used = 0, weight = 0;
    const sizes = Array.from(tracks, (track, j) => {
      if (track === "auto") track = "1fr";
      const match = typeof track === "string" && /^(\d*\.?\d+)(fr|%)$/.exec(track);
      const value = match ? Number(match[1]) : track;
      if (!positive(value)) throw new Error("split tracks[" + j + "] must be positive meters, a positive fr value, a positive percentage or auto");
      if (match && match[2] === "fr") {
        weight += value;
        return -value;
      }
      const length = match ? available * (value / 100) : value;
      used += length;
      return length;
    });
    const rest = available - used, tolerance = available * 1e-12;
    if (rest < -tolerance) throw new Error("split tracks exceed available space after gaps");
    if (!weight && rest > tolerance) throw new Error("split tracks do not fill the available space. Increase sizes or add fr units");
    if (weight && rest <= tolerance) throw new Error("split tracks leave no room for fr units");
    return sizes.map((x) => {
      const length = x < 0 ? rest * (-x / weight) : x;
      if (!positive(length)) throw new Error("split track sizes are out of range");
      return length;
    });
  };
  const itemLimit = 100000;
  const fixedRow = (span, item, count, spacing) => {
    if (!positive(item)) throw new Error("split item must be positive (meters)");
    const autoGap = spacing === "auto";
    if (autoGap && count === "auto") throw new Error("split count and gap cannot both be auto");
    let gap = autoGap ? 0 : meters(spacing);
    const tolerance = span * 1e-12;
    const rest = (n) => span - (n * item + (n - 1) * gap);
    if (count === "auto") {
      let lo = 0, hi = itemLimit + 1;
      while (lo < hi) {
        const mid = Math.ceil((lo + hi) / 2);
        if (rest(mid) >= -tolerance) lo = mid;
        else hi = mid - 1;
      }
      count = lo;
    } else if (!Number.isSafeInteger(count) || count < 1) {
      throw new Error("Fixed-width split count must be a positive integer or auto");
    }
    if (count > itemLimit) throw new Error("Fixed-width split supports at most " + itemLimit + " items");
    if (count < 2) gap = 0;
    const free = rest(count);
    if (free < -tolerance) throw new Error("Specified item, count and gap do not fit");
    if (autoGap && count > 1 && free > tolerance) gap = free / (count - 1);
    return { count, gap };
  };
  const dims = ([width, height, depth]) => ({ width, height, depth });
  const part = ({ f, size }, offset, span, more) => ({ f: { ...f, t: Fr.point(f, offset) }, size: span, ...more });
  const thinned = (v, i, offset, length, more) => {
    const span = [...v.size], at = [0, 0, 0];
    span[i] = length;
    at[i] = offset;
    return part(v, at, span, more);
  };
  const splitSize = (size, { along, count, tracks, gap, item }) => {
    const i = axis(WORDS[along]);
    if (item !== undefined) ({ count, gap } = fixedRow(size[i], item, count, gap));
    else {
      count = tracks ? tracks.length : count;
      gap = meters(gap);
      if (!Number.isSafeInteger(count) || count < 1 || count > itemLimit) throw new Error("split count must be a positive integer up to " + itemLimit);
    }
    const available = size[i] - gap * (count - 1), equal = item ?? available / count;
    if (!positive(equal)) throw new Error("split leaves no usable " + names[i] + " after gaps. Reduce gap or cell count");
    return { i, count, gap, equal, lengths: tracks && trackSizes(tracks, available) };
  };
  K.law("region", { fields: ["size", "center", "up", "front"], solve({ size, center, up = Y, front = Z }) {
    return { f: { ...Fr.ID, t: center ?? [0, size[1] / 2, 0], m: Fr.basis(up, front) }, size };
  } });
  K.law("space", { solve: ({ name }, { host }, { of, unit, cell }) => {
    const spaces = of(host).spaces, v = Object.hasOwn(spaces, name) ? spaces[name] : undefined;
    if (!v) throw new Error("Unknown region: " + name);
    const s = K.scaleOf(cell.owner) / unit;
    return { ...v, f: { ...v.f, s: v.f.s / s }, size: V.mul(v.size, s) };
  } });
  K.law("bounds", { solve: (_, { piece }, { unit }) => {
    const s = K.scaleOf(piece) / unit;
    return { f: { ...Fr.ID, t: piece.mid, s: 1 / s }, size: V.mul(piece.extent, s) };
  } });
  K.law("inset", { fields: ["gap"], solve({ gap }, { from }, { of }) {
    const v = of(from), [inner, offset] = inset(v.size, gap, "inset");
    return { ...v, ...part(v, offset, inner) };
  } });
  K.law("side", { fields: ["thickness"], solve({ side, thickness }, { from }, { of }) {
    const v = of(from), d = WORDS[side], i = axis(d);
    if (!positive(thickness) || thickness > v.size[i] + 1e-12) throw new Error("face thickness must be positive (meters) and cannot exceed the available " + names[i]);
    return thinned(v, i, d[i] * (v.size[i] - thickness) / 2, thickness, { axis: i, normal: d });
  } });
  K.law("slice", { fields: ["at", "thick"], solve({ along, at, thick }, { from }, { of }) {
    const v = of(from), d = WORDS[along], i = axis(d);
    if (Math.abs(at) + thick / 2 > v.size[i] / 2 + 1e-9) throw new Error("slice reaches outside the space");
    return thinned(v, i, d[i] * at, thick, { axis: i });
  } });
  K.law("avoid", { fields: ["gap"], solve({ along, gap }, { from, obstacles }, { of, unit, cell }) {
    const v = of(from), { f, size } = v, d = WORDS[along], i = axis(d), half = size.map((x) => x / 2), eps = size.map((x) => Math.max(1e-8, x * 5e-7)), cuts = [];
    for (const p of obstacles) {
      const [lo, hi] = K.boundsAt(p, Fr.then(Fr.inv(f), p.seen(cell.owner ?? null)));
      if (half.some((h, j) => j !== i && Math.min(h, hi[j]) - Math.max(-h, lo[j]) <= eps[j])) continue;
      const a = Math.max(-half[i], (d[i] > 0 ? lo[i] : -hi[i]) - gap), b = Math.min(half[i], (d[i] > 0 ? hi[i] : -lo[i]) + gap);
      if (b - a > eps[i]) cuts.push([a, b]);
    }
    cuts.sort((a, b) => a[0] - b[0]);
    const cells = [];
    let cursor = -half[i];
    const emit = (end) => { if (end - cursor > eps[i]) cells.push(thinned(v, i, d[i] * (cursor + end) / 2, end - cursor)); };
    for (const [a, b] of cuts) {
      emit(a);
      cursor = Math.max(cursor, b);
    }
    emit(half[i]);
    return { cells, unit };
  } });
  const shelves = (cell) => [...cell.outputs].filter((c) => c.kind === "cell" && c.data.list === "gaps").flatMap((c) => [...c.outputs]).filter((op) => op.kind === "divider");
  K.law("split", { fields: ["tracks", "gap", "item"], fixed: { count: "the number of cells" }, spread: (cell, { gap }) => (gap === undefined ? [] : shelves(cell).map((op) => [op, { thick: gap }])), solve(o, { from }, { of }) {
    const v = of(from), { i, count, gap, equal, lengths } = splitSize(v.size, o), d = WORDS[o.along][i], cells = [], gaps = [];
    let cursor = -v.size[i] / 2;
    for (let j = 0; j < count; j++) {
      const length = lengths ? lengths[j] : equal, step = lengths ? cursor + length / 2 : (j - (count - 1) / 2) * (equal + gap);
      cells.push(thinned(v, i, d * step, length, { axis: i }));
      cursor = step + length / 2;
      if (gap && j < count - 1) gaps.push(thinned(v, i, d * (cursor + gap / 2), gap, { axis: i }));
      cursor += gap;
    }
    return { cells, gaps, gap };
  } });
  K.law("cell", { solve({ index, list = "cells" }, { from }, { of }) {
    const v = of(from)[list][index];
    if (!v) throw new Error("This " + (list === "cells" ? "space" : "gap") + " no longer exists after the change");
    return v;
  } });
  K.law("between", { fields: ["gap"], solve({ gap }, { a, b }, { unit }) {
    const A = K.faceOf(a), B = K.faceOf(b), { s, f } = K.faceFrame(A, unit), i = A.axis, back = B.piece ? (A.piece ? B.piece.seen(A.piece) : B.piece.seen(null)) : Fr.ID;
    const to = (v) => [0, 1, 2].map((k) => V.dot(A.m[k], v)), n = to(Fr.dir(back, K.faceNormal(B))), sign = A.sign;
    if (Math.abs(n[i] * sign + 1) > 1e-7) throw new Error("scene.between requires parallel faces pointing in opposite directions");
    const [u, v] = K.faceAxes(A), corners = [[B.lo[0], B.lo[1]], [B.hi[0], B.lo[1]], [B.hi[0], B.hi[1]], [B.lo[0], B.hi[1]]].map(([x, y]) => V.mul(to(V.sub(Fr.point(back, K.facePoint(B, x, y)), A.t)), s));
    const edge = V.sub(corners[1], corners[0]);
    if (Math.min(Math.abs(edge[u]), Math.abs(edge[v])) > 1e-6 * Math.max(1e-3, V.len(edge))) throw new Error("scene.between does not support skewed edges. Align the local axes of the boards");
    const room = corners[0][i] * sign, size = [0, 0, 0], center = [0, 0, 0];
    if (!(room > 1e-9)) throw new Error("scene.between has no positive clearance: faces point away, touch or intersect");
    size[i] = room;
    center[i] = sign * room / 2;
    [u, v].forEach((k, j) => {
      const l = corners.map((c) => c[k]), lo = Math.max(A.lo[j] * s, Math.min(...l)), hi = Math.min(A.hi[j] * s, Math.max(...l));
      if (!(hi - lo > 1e-9)) throw new Error("scene.between: boards do not overlap along the " + names[k] + " axis");
      size[k] = hi - lo;
      center[k] = (lo + hi) / 2;
    });
    const [inner, offset] = inset(size, gap, "scene.between");
    return part({ f }, V.add(center, offset), inner, { axis: i, way: sign });
  } });
  const bases = new WeakMap();
  const baseOf = (r) => {
    const m = bases.get(r);
    if (!m) throw new Error("Expected a Room");
    return m;
  };
  const unitOf = (space) => K.scaleOf(space ?? null);
  K.roomIn = (r, space) => {
    const cell = K.cellOf(r), v = cell.at(unitOf(space)), o = cell.owner;
    return { ...v, f: o ? { ...Fr.then(o.seen(space ?? null), v.f), s: 1 } : v.f };
  };
  K.regionData = (r) => {
    const meta = baseOf(r), cell = K.cellOf(r);
    return K.glance(() => { const v = K.roomIn(r, null); return { f: v.f, size: v.size, cell, meta: { ...meta, axis: v.axis, normal: v.normal, round: v.round, owner: cell.owner } }; });
  };
  const read = (r, k) => K.regionData(r)[k];

  class Room {
    get name() { return baseOf(this).name; }
    get size() { return [...read(this, "size")]; }
    get center() { return [...read(this, "f").t]; }
    get width() { return read(this, "size")[0]; }
    get height() { return read(this, "size")[1]; }
    get depth() { return read(this, "size")[2]; }
    named(name) {
      if (typeof name !== "string" || !name.trim()) throw new Error("Room name must be nonempty");
      return K.room(K.cellOf(this), { ...baseOf(this), name });
    }
    at(side, offsets = {}) { return K.roomPoint(this, side, offsets); }
    get border() { return K.roomBorder(this); }
    get mouth() {
      const { normal } = K.regionData(this).meta;
      if (!normal) throw new Error("Only an opening or a face region has a mouth");
      return this.at(K.sideWord(normal));
    }
    grid(o) { return K.gridRooms(this, o); }
    fill(target, o) { return this.fit(target, o); }
    inset(gap) { return step(this, "inset", { gap }); }
    set(change) {
      K.reviseCell(K.cellOf(this), change);
      return this;
    }
    slice(along, at, thick) {
      if (!sides.includes(along)) throw new Error("slice along must name a direction: " + sides.join(", "));
      return step(this, "slice", { along, at: K.signed(at, "slice at"), thick: K.dim(thick, "slice thickness") });
    }
    rib(name, o) {
      const { along = "right", at = 0, thick, ...style } = o;
      return this.slice(along, at, thick).fit(API.board(name, { ...style, thick }));
    }
    face(side, thickness) {
      if (!faces.includes(side)) throw new Error("face side must name a face: " + faces.join(", "));
      return step(this, "side", { side, thickness });
    }
    avoid(o) {
      check(o, ["along", "obstacles", "gap"], "avoid");
      const { along, obstacles } = o, gap = meters(o.gap);
      if (!sides.includes(along)) throw new Error("avoid along must name a direction: " + sides.join(", "));
      const pieces = [...new Set(Array.isArray(obstacles) ? obstacles : [obstacles])];
      for (const p of pieces) if (!(p instanceof Piece)) throw new Error("avoid obstacles must be a part or an array of parts");
      const cell = after(this, "avoid", { along, gap }, { obstacles: pieces }), { cells } = cell.value, { size } = this;
      return cells.length === 1 && cells[0].size.every((x, i) => Math.abs(x - size[i]) < 1e-12) ? [this] : cells.map((_, index) => pick(this, cell, { index }));
    }
    split(o) {
      check(o, ["along", "count", "tracks", "gap", "item", "divider", "names"], "split");
      const { along, divider, names: labels, ...rest } = o;
      if (divider !== undefined && "gap" in o) throw new Error("split divider supplies the gap. Omit gap");
      if (!sides.includes(along)) throw new Error("split along must name a direction: " + sides.join(", "));
      if (("count" in o) === ("tracks" in o)) throw new Error("split requires exactly one of count and tracks");
      if ("tracks" in o && (!Array.isArray(o.tracks) || !o.tracks.length)) throw new Error("split tracks must be a nonempty array");
      if (o.tracks && "item" in o) throw new Error("split cannot combine item and tracks");
      const spec = divider === undefined ? undefined : K.panelSpec(divider, "divider");
      const cell = after(this, "split", { along, ...rest, gap: spec ? spec.thick : rest.gap ?? 0 }), { cells: made, gaps: strips } = cell.value, count = made.length;
      if (labels !== undefined && (!Array.isArray(labels) || labels.length !== count || labels.some((s) => typeof s !== "string" || !s.trim()) || new Set(labels).size !== count)) throw new Error("split names must be distinct and match the cell count");
      const gaps = strips.map((_, index) => pick(this, cell, { index, list: "gaps" }));
      const cells = K.pattern(made.map((_, index) => pick(this, cell, { index }, labels?.[index])), { kind: "split", closed: false });
      const dividers = spec ? gaps.map((strip, index) => K.divider(strip, spec, index, count, along)) : [];
      return Object.defineProperties(cells, {
        gaps: { value: gaps }, dividers: { value: K.pattern(dividers, { kind: "split", closed: false }) },
        get: { value: (name) => {
          const match = cells.find((c) => c.name === name);
          if (!match) throw new Error("Unknown cell: " + name);
          return match;
        } },
      });
    }
    fit(target, o = {}) {
      check(o, ["gap"], "fit");
      return K.fitRoom(this, target, o.gap ?? 0);
    }
  }
  for (const side of faces) Object.defineProperty(Room.prototype, side, { get() { return this.at(side); } });
  const after = (r, kind, data, refs) => new K.Cell(kind, data, { from: K.cellOf(r), ...refs }, { owner: K.cellOf(r).owner });
  const pick = (r, cell, data, name) => K.room(new K.Cell("cell", data, { from: cell }, { owner: cell.owner }), { ...baseOf(r), name });
  const step = (r, kind, data, refs) => K.room(after(r, kind, data, refs), baseOf(r));
  K.room = (cell, meta = {}) => {
    const r = Object.freeze(K.bindCell(new Room(), cell));
    bases.set(r, meta);
    cell.value;
    return r;
  };
  K.Room = Room;
  K.roomAfter = after;
  K.insetSize = inset;
  K.sizeWords = dims;
  K.between = (a, b, o = {}) => {
    check(o, ["gap"], "scene.between");
    for (const x of [a, b]) if (!(x instanceof Spot)) throw new Error("scene.between requires two opposite faces, e.g. left.right and right.left");
    return K.room(new K.Cell("between", { gap: o.gap ?? 0 }, { a, b }, { owner: K.faceOf(a).piece }));
  };
})();

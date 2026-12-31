"use strict";
(() => {
  const K = globalThis.__kit;
  const { V, Fr, X, Y, Z, WORDS, Piece, Spot } = K;
  const neg = (v) => V.mul(v, -1), num = (x) => typeof x === "number" && Number.isFinite(x);
  const OWN = ["at", "facing", "size", "depth", "turn", "gap", "by", "note"];
  const span = (x, who, what) => {
    if (x === undefined) return undefined;
    const l = num(x) ? [x, x] : x;
    if (!Array.isArray(l) || l.length !== 2 || !l.every(num) || l[0] > l[1]) throw new Error(who + " 的 " + what + " 写成 [最小, 最大],或一个数");
    return l;
  };
  const facing = (w, who) => {
    const d = Array.isArray(w) ? w : WORDS[w];
    if (!d || d.length !== 3 || !d.every(num) || V.len(d) < 1e-6) throw new Error(who + " 的 facing 写朝哪边插出来:left、right、up、down、front、back 或 [x, y, z]");
    return V.norm(d);
  };

  class Socket extends Spot {
    constructor(piece, name, how) {
      super(piece, how.way ?? Y, {});
      Object.assign(this, { name, how });
    }
    find(space) {
      const p = this.piece, f = p.seen(space), a = this.how.at.find(p), n = this.how.way ?? V.norm(a.n);
      return { p: Fr.point(f, a.p), n: V.norm(Fr.dir(f, n)), m: [X, Y, Z].map((d) => Fr.dir(f, d)), t: K.tangent(n).map((d) => V.norm(Fr.dir(f, d))), who: null };
    }
    slide() {
      throw new Error(K.say(this.piece) + " 的接口 " + this.name + " 是定死的:要挪就改 socket 里的 at");
    }
    turn() {
      throw new Error(K.say(this.piece) + " 的接口 " + this.name + " 不能 turn:装的时候写 .connect(接口, { spin: 30 })");
    }
  }

  const named = (p, name, what) => {
    if (typeof name !== "string" || !name.trim()) throw new Error(K.say(p) + " 的 " + what + " 第一个参数是名字");
    return name.trim();
  };
  Object.assign(Piece.prototype, {
    anchor(name, x) {
      named(this, name, "anchor");
      if (x === undefined) return this.spot(name);
      K.touch(this);
      return K.hooks(this, { [name]: x });
    },
    socket(name, o) {
      named(this, name, "socket");
      const who = K.say(this) + " 的接口 " + name;
      if (o === undefined) {
        const s = this.spot(name);
        return s instanceof Socket ? s : new Socket(this, name, { at: s });
      }
      const odd = !K.record(o) ? "这种写法" : Object.keys(o).find((k) => !OWN.includes(k));
      if (odd) throw new Error(who + " 不认识 " + odd + ":写 { at: 位置, facing: \"left\", size: [最小, 最大], depth: 插多深, turn: [最小, 最大] }");
      if (o.at === undefined) throw new Error(who + " 要写 at:接在哪一处([x, y, z] 或 body.left 这样的一处)");
      const at = K.spot(o.at, "above"), way = o.facing === undefined ? Array.isArray(o.at) ? Y : undefined : facing(o.facing, who);
      K.touch(this);
      this.spots = { ...this.spots, [name]: new Socket(this, name, { at, way, size: span(o.size, who, "size"), turn: span(o.turn, who, "turn"), depth: o.depth ?? 0, gap: o.gap ?? 0, by: o.by, note: o.note }) };
      return this;
    },
    connect(to, o = {}) {
      const s = to instanceof Socket ? to : to instanceof Spot ? new Socket(to.piece, "这一处", { at: to }) : null;
      if (!s) throw new Error(K.say(this) + " 的 connect 要一个接口:wheel.connect(car.socket(\"frontLeft\"))");
      const odd = Object.keys(o).find((k) => !["by", "spin", "depth", "gap", "float", "through"].includes(k));
      if (odd) throw new Error(K.say(this) + " 的 connect 不认识 " + odd + ":有 by(自己哪一处插进去)、spin(绕接口转几度)、depth、gap");
      const { size, turn, depth, gap, by } = s.how, spin = o.spin ?? 0, where = K.say(s.piece) + " 的接口 " + s.name;
      if (turn && !(spin >= turn[0] && spin <= turn[1])) throw new Error(where + " 只能转 " + turn.join(" … ") + " 度,给的是 " + spin);
      if (o.depth !== undefined && !(o.depth >= 0 && (!depth || o.depth <= depth))) throw new Error(where + " 最多插进 " + depth + " 米,给的是 " + o.depth);
      K.tie(this, s.piece, { float: o.float, through: o.through, gap: 0 });
      this.wiring = { part: s.piece, name: s.name };
      return this.place((me) => {
        const plug = plugOf(me, o.by ?? by), out = s.find(me.parent), wide = V.mul(me.extent, me.size);
        if (size) {
          const across = Math.max(...[X, Y, Z].map((d, i) => (Math.abs(V.dot(d, plug.n)) > 0.7 ? 0 : wide[i])));
          if (across < size[0] - 1e-6 || across > size[1] + 1e-6) throw new Error(where + " 要 " + size.map((x) => +x.toFixed(4)).join(" … ") + " 米的件," + K.say(me) + " 是 " + across.toFixed(4) + " 米:改零件的尺寸,接口不会替你缩放");
        }
        const from = Fr.basis(plug.v, plug.n), onto = Fr.basis(V.turn(out.t[1], out.n, spin), neg(out.n));
        const m = [0, 1, 2].map((j) => onto.reduce((v, c, k) => V.add(v, V.mul(c, from[k][j])), [0, 0, 0]));
        const f = { m, t: [0, 0, 0], s: me.size, flip: me.flip };
        return { ...f, t: V.sub(V.add(out.p, V.mul(out.n, (o.gap ?? gap) - (o.depth ?? depth))), Fr.point(f, plug.p)) };
      }, "摆到别处");
    },
  });
  const plugOf = (me, by) => {
    const own = by === undefined ? me.spots?.plug : typeof by === "string" ? me.spots?.[by] : by instanceof Spot ? by : undefined;
    if (own instanceof Socket) {
      const a = own.find(me);
      return { p: a.p, n: a.n, v: a.t[1] };
    }
    if (own) {
      const a = own.find(me);
      return { p: a.p, n: V.norm(a.n), v: K.tangent(V.norm(a.n))[1] };
    }
    const w = by ?? "bottom", d = WORDS[w];
    if (!d) throw new Error(K.say(me) + " 没有叫 " + w + " 的接头:写 bottom、back 这些面,或先 .socket(\"" + w + "\", { at, facing })");
    return { p: V.add(me.mid, V.mul(d, me.sup(d) - V.dot(me.mid, d))), n: d, v: K.tangent(d)[1] };
  };
  K.Socket = Socket;
  K.socketsOf = (p) => Object.entries(p.spots ?? {}).filter(([, s]) => s instanceof Socket).map(([name, { how }]) => ({ name, size: how.size, turn: how.turn, depth: how.depth || undefined, note: how.note }));
})();

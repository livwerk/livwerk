struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct U { me: Cam, size: vec4u, k: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> a: array<vec4f>;
@group(0) @binding(2) var<storage, read> b: array<vec4f>;
@group(0) @binding(3) var<storage, read> spot: array<vec2u>;
@group(0) @binding(4) var<storage, read> kinds: array<vec4u>;
@group(0) @binding(5) var<storage, read> tris: array<vec4f>;
@group(0) @binding(6) var<storage, read> tris_to: array<vec4f>;
@group(0) @binding(7) var<storage, read> pts: array<vec4f>;
@group(0) @binding(8) var<storage, read> pts_to: array<vec4f>;
@group(0) @binding(9) var<storage, read> flow: array<vec4f>;
@group(0) @binding(10) var<storage, read_write> moves: array<vec4f>;

@compute @workgroup_size(8, 8)
fn aim(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    let at = u.size.z * u.size.x * u.size.y + i;
    let id = u32(abs(b[i].w));
    moves[at] = vec4f(0.0);
    if id == 0u {
        return;
    }
    let kind = kinds[id - 1u];
    let what = kind.x & 7u;
    if what == 0u {
        return;
    }
    if what == 4u {
        moves[at] = vec4f(0.0, 0.0, 0.0, -1.0);
        return;
    }
    let size = vec2f(u.size.xy);
    let s = (vec2f(g.xy) + 0.5) / size * 2.0 - 1.0;
    let d = normalize(u.me.fwd.xyz + u.me.right.xyz * (s.x * u.me.pos.w * size.x / size.y) - u.me.up.xyz * (s.y * u.me.pos.w));
    let p = u.me.pos.xyz + d * a[i].w;
    let uv = unpack2x16unorm(spot[i].y);
    let t = spot[i].x;
    if what == 2u {
        let part = t / 4u;
        let j = kind.y + part / kind.z * (kind.z + 1u) + part % kind.z;
        let k = select(uv.x + uv.y, uv.y, t % 2u == 0u);
        let was = mix(pts[j].xyz, pts[j + 1u].xyz, k);
        moves[at] = vec4f(p + mix(pts_to[j].xyz, pts_to[j + 1u].xyz, k) - was, 2.0);
        return;
    }
    let j = (t - u.size.w) * 3u;
    if t < u.size.w || j + 2u >= arrayLength(&tris) {
        moves[at] = vec4f(0.0, 0.0, 0.0, -1.0);
        return;
    }
    let w = vec3f(1.0 - uv.x - uv.y, uv);
    if what == 3u {
        moves[at] = vec4f(p + (flow[j].xyz * w.x + flow[j + 1u].xyz * w.y + flow[j + 2u].xyz * w.z) * u.k.x, 1.0);
        return;
    }
    let way = (tris_to[j].xyz - tris[j].xyz) * w.x + (tris_to[j + 1u].xyz - tris[j + 1u].xyz) * w.y + (tris_to[j + 2u].xyz - tris[j + 2u].xyz) * w.z;
    moves[at] = vec4f(p + way, 1.0);
}

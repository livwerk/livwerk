struct U { w: u32, h: u32, sw: u32, sh: u32, scale: f32, c4: u32, x: u32, y: u32 }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> irr: array<vec4f>;
@group(0) @binding(2) var<storage, read> nid: array<vec4f>;
@group(0) @binding(3) var<storage, read> alb: array<vec4f>;
@group(0) @binding(4) var<storage, read> behind: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> into: array<vec2u>;
@group(0) @binding(6) var<storage, read> feat: array<vec2u>;
@group(0) @binding(7) var<storage, read_write> rgb: array<vec4f>;

fn un(v: vec2u) -> vec4f {
    return vec4f(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn squash(y: f32) -> f32 {
    if y <= 1.57945760e-06 { return 1.41283765e+03 * y; }
    if y <= 3.22087631e-02 { return 1.64593172 * pow(y, 4.31384981e-01) - 2.94139609e-03; }
    return 1.92653254e-01 * log(y + 6.26026094e-03) + 9.98620152e-01;
}

fn widen(x: f32) -> f32 {
    if x <= 2.23151711e-03 { return x / 1.41283765e+03; }
    if x <= 3.70974749e-01 { return pow((x + 2.94139609e-03) / 1.64593172, 1.0 / 4.31384981e-01); }
    return exp((x - 9.98620152e-01) / 1.92653254e-01) - 6.26026094e-03;
}

fn topof() -> f32 {
    return squash(65504.0);
}

@compute @workgroup_size(8, 8)
fn load(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.w || g.y >= u.h {
        return;
    }
    let i = min(g.y, u.sh - 1u) * u.sw + min(g.x, u.sw - 1u);
    let c = clamp((irr[i].xyz * max(alb[i].xyz, vec3f(0.02)) * (1.0 - behind[i].w) + behind[i].xyz) * u.scale, vec3f(0.0), vec3f(65504.0));
    let k = 1.0 / topof();
    let q = vec3f(squash(c.x), squash(c.y), squash(c.z)) * k;
    let al = clamp(alb[i].xyz + alb[i].w, vec3f(0.0), vec3f(1.0));
    let n = clamp(nid[i].xyz, vec3f(-1.0), vec3f(1.0)) * 0.5 + 0.5;
    let at = (g.y * u.w + g.x) * 3u;
    into[at] = vec2u(pack2x16float(q.xy), pack2x16float(vec2f(q.z, al.x)));
    into[at + 1u] = vec2u(pack2x16float(al.yz), pack2x16float(n.xy));
    into[at + 2u] = vec2u(pack2x16float(vec2f(n.z, 0.0)), 0u);
}

@compute @workgroup_size(8, 8)
fn pool(@builtin(global_invocation_id) g: vec3u) {
    let w = u.w / 2u;
    if g.x >= w || g.y >= u.h / 2u {
        return;
    }
    for (var c = 0u; c < u.c4; c++) {
        let p = (g.y * 2u * u.w + g.x * 2u) * u.c4 + c;
        let r = u.w * u.c4;
        let v = max(max(un(feat[p]), un(feat[p + u.c4])), max(un(feat[p + r]), un(feat[p + r + u.c4])));
        into[(g.y * w + g.x) * u.c4 + c] = vec2u(pack2x16float(v.xy), pack2x16float(v.zw));
    }
}

@compute @workgroup_size(8, 8)
fn store(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.sw || g.y >= u.sh {
        return;
    }
    let x = un(feat[(g.y * u.w + g.x) * u.c4]).xyz * topof();
    rgb[g.y * u.sw + g.x] = vec4f(max(vec3f(widen(x.x), widen(x.y), widen(x.z)), vec3f(0.0)) / u.scale, 1.0);
}

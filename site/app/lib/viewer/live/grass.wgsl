fn grass_hash(c: vec2i, k: u32) -> vec4f {
    var h = vec3u(vec3i(c + 40000, i32(k))) * vec3u(1664525u, 22695477u, 48271u) + 1013904223u;
    h.x += h.y * h.z; h.y += h.z * h.x; h.z += h.x * h.y;
    h ^= h >> vec3u(16u);
    h.x += h.y * h.z; h.y += h.z * h.x; h.z += h.x * h.y;
    return vec4f(vec3f(h >> vec3u(8u)) / 16777216.0, f32((h.x ^ h.y) >> 8u) / 16777216.0);
}

fn grass_cell(i: u32, n: i32, eye: vec2f, cell: f32) -> vec2i {
    let low = vec2i(floor(eye / cell)) - n / 2;
    let q = vec2i(i32(i) % n, i32(i) / n) - low;
    return low + ((q % n) + n) % n;
}

fn grass_field(p: vec2f, land: texture_2d<f32>, area: vec3f) -> vec2f {
    let size = vec2i(textureDimensions(land));
    let q = clamp((p - area.xy) / area.z, vec2f(0.0), vec2f(size - 2) - 0.001);
    let b = vec2i(q);
    let f = q - vec2f(b);
    let top = mix(textureLoad(land, b, 0).xy, textureLoad(land, b + vec2i(1, 0), 0).xy, f.x);
    let low = mix(textureLoad(land, b + vec2i(0, 1), 0).xy, textureLoad(land, b + vec2i(1, 1), 0).xy, f.x);
    return mix(top, low, f.y);
}

fn grass_place(i: u32, side: vec2f, n: i32, eye: vec3f, cell: f32, reach: vec2f, blade: vec3f, wind: vec4f, land: texture_2d<f32>, area: vec3f) -> vec3f {
    let c = grass_cell(i, n, eye.xz, cell);
    let h = grass_hash(c, 1u);
    let p = (vec2f(c) + h.xy) * cell;
    let field = grass_field(p, land, area);
    let far = distance(p, eye.xz) * (0.94 + 0.12 * h.w);
    let keep = step(h.z, field.y) * smoothstep(reach.y, reach.y * 0.82, far) * smoothstep(reach.x * 0.82, reach.x, far);
    if (keep <= 0.01) { return vec3f(p.x, field.x - 50.0, p.y); }
    let k = grass_hash(c, 2u);
    let turn = k.x * 6.2831853;
    let face = vec2f(cos(turn), sin(turn));
    let tall = blade.x * (0.55 + 0.75 * k.y) * mix(0.5, 1.0, field.y) * keep;
    let t = side.y;
    let gust = sin(dot(p, wind.xy) * 0.35 - wind.w * 1.7) * 0.5 + sin(dot(p, vec2f(-wind.y, wind.x)) * 0.9 + wind.w * 2.6 + k.z * 2.0) * 0.25 + 0.55;
    let push = wind.xy * wind.z * gust * 0.22;
    let bend = face * (0.18 + 0.5 * k.z) + push;
    let lean = bend * t * t * tall;
    let drop = sqrt(max(1.0 - min(dot(bend, bend) * t * t * 0.5, 0.75), 0.25));
    let wide = blade.y * (1.0 - t * t * 0.92) * side.x * (0.7 + 0.6 * k.w);
    return vec3f(p.x + lean.x - face.y * wide, field.x + tall * t * drop, p.y + lean.y + face.x * wide);
}

fn grass_tone(i: u32, t: f32, n: i32, eye: vec3f, cell: f32, tint: texture_2d<f32>, area: vec3f) -> vec3f {
    let c = grass_cell(i, n, eye.xz, cell);
    let h = grass_hash(c, 3u);
    let p = (vec2f(c) + 0.5) * cell;
    let size = vec2i(textureDimensions(tint));
    let base = textureLoad(tint, clamp(vec2i((p - area.xy) / area.z + 0.5), vec2i(0), size - 1), 0).rgb;
    let dry = smoothstep(0.82, 1.0, h.x);
    let c0 = base * mix(vec3f(0.34, 0.38, 0.3), vec3f(1.12, 1.1, 0.95), t) * (0.78 + 0.44 * h.y);
    return mix(c0, c0 * vec3f(1.55, 1.22, 0.75), dry);
}

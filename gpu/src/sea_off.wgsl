const SEA: bool = false;
const SEA_N: f32 = 1.33;

struct SeaStep { o: vec3f, d: vec3f, thr: vec3f, n: vec3f, albedo: f32, foam: bool, wet: bool, lo: Lobes }

fn sea_hit(s: Surf, hit: Hit, d: vec3f, first: f32, seen: bool, froth: f32) -> SeaStep {
    return SeaStep();
}

fn sea_nee(p: vec3f, lo: Lobes) -> vec3f {
    return vec3f(0.0);
}

fn sea_glow(o: vec3f, d: vec3f, far: f32) -> vec3f {
    return vec3f(0.0);
}

fn sea_edge(o: vec3f) -> vec2f {
    return vec2f(0.0, 1.0);
}

fn sea_under(o: vec3f) -> bool {
    return false;
}

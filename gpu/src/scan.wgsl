struct U { many: u32, x: u32, y: u32, z: u32 }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read_write> low: array<u32>;
@group(0) @binding(2) var<storage, read_write> high: array<u32>;

@compute @workgroup_size(64)
fn rise(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let k = id.x + id.y * n.x * 64u;
    if k * 256u >= u.many {
        return;
    }
    var sum = 0u;
    for (var i = k * 256u; i < min(k * 256u + 256u, u.many); i++) {
        let v = low[i];
        low[i] = sum;
        sum += v;
    }
    high[k] = sum;
}

@compute @workgroup_size(64)
fn fall(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = id.x + id.y * n.x * 64u;
    if i >= u.many {
        return;
    }
    low[i] += high[i / 256u];
}

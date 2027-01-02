use super::run::device;
use engine_core_mesh::v::V3;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

static WEIGHTS: &[u8] = include_bytes!("oidn_small.tza");

struct Layer {
    pipe: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    size: (u32, u32),
}

pub struct Net {
    steps: Vec<Layer>,
    store: wgpu::ComputePipeline,
    loader: wgpu::ComputePipeline,
    input: wgpu::Buffer,
    last: wgpu::Buffer,
    size: (u32, u32),
    full: (u32, u32),
}

fn half(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as u32, (h & 1023) as u32);
    if e == 0 {
        let v = m as f32 / 16_777_216.0;
        return if s == 1 { -v } else { v };
    }
    f32::from_bits(s << 31 | (if e == 31 { 255 } else { e + 112 }) << 23 | m << 13)
}

fn tensors() -> Result<HashMap<String, (Vec<usize>, Vec<f32>)>, String> {
    let b = WEIGHTS;
    let bad = || "Cannot read the denoiser weights".to_string();
    let num = |p: usize, n: usize| b.get(p..p + n).map(|x| x.iter().rev().fold(0u64, |s, c| s << 8 | *c as u64) as usize).ok_or_else(bad);
    let mut p = num(4, 8)?;
    let n = num(p, 4)?;
    p += 4;
    let mut out = HashMap::new();
    for _ in 0..n {
        let l = num(p, 2)?;
        let name = String::from_utf8_lossy(b.get(p + 2..p + 2 + l).ok_or_else(bad)?).to_string();
        p += 2 + l;
        let d = num(p, 1)?;
        let dims: Vec<usize> = (0..d).map(|k| num(p + 1 + k * 4, 4)).collect::<Result<_, _>>()?;
        p += 1 + d * 5 + 1;
        let at = num(p, 8)?;
        p += 8;
        let count: usize = dims.iter().product();
        let raw = b.get(at..at + count * 2).ok_or_else(bad)?;
        out.insert(name, (dims, raw.chunks_exact(2).map(|x| half(u16::from_le_bytes([x[0], x[1]]))).collect()));
    }
    Ok(out)
}

fn raw(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

impl Net {
    pub fn new(w: u32, h: u32) -> Result<Net, String> {
        let dev = &device()?.device;
        let t = tensors()?;
        let (fw, fh) = (w.div_ceil(16) * 16, h.div_ceil(16) * 16);
        let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
        let feat = |lv: u32, c4: u32| dev.create_buffer(&wgpu::BufferDescriptor { label: Some("reel.net"), size: ((fw >> lv) * (fh >> lv) * c4) as u64 * 8, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let uni = |v: &[u32]| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.netu"), contents: &v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), usage: wgpu::BufferUsages::UNIFORM });
        let pipe = |src: String, entry: &str| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("reel.net"), source: wgpu::ShaderSource::Wgsl(src.into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("reel.net"), layout: None, module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: crate::pipecache::get() })
        };
        let io = include_str!("netio.wgsl").to_string();
        let (pooler, loader, store) = (pipe(io.clone(), "pool"), pipe(io.clone(), "load"), pipe(io, "store"));
        let mut steps = Vec::new();
        let mut conv = |name: &str, lv: u32, a: (&wgpu::Buffer, u32, bool), b: Option<(&wgpu::Buffer, u32)>| -> Result<(wgpu::Buffer, u32), String> {
            let (dims, wt) = t.get(&format!("{name}.weight")).ok_or("The denoiser weights are missing a layer")?;
            let bias = &t.get(&format!("{name}.bias")).ok_or("The denoiser weights are missing a layer")?.1;
            let (no, ni) = (dims[0], dims[1]);
            let (o4, i4) = (no.div_ceil(4), (a.1 + b.map_or(0, |x| x.1)) as usize);
            let mut k = vec![0f32; o4 * 9 * i4 * 16];
            let mut add = vec![0f32; o4 * 4];
            for o in 0..no {
                for i in 0..ni {
                    for c in 0..9 {
                        k[(((c * i4 + i / 4) * o4 + o / 4) * 4 + i % 4) * 4 + o % 4] = wt[(o * ni + i) * 9 + c];
                    }
                }
                add[o] = bias[o];
            }
            let mut body = format!("        let pa = ((u32(y) >> {0}u) * u.aw + (u32(x) >> {0}u)) * {1}u;\n        let pb = (u32(y) * u.bw + u32(x)) * {2}u;\n", a.2 as u32, a.1, b.map_or(1, |x| x.1));
            for i in 0..i4 {
                let from = if i < a.1 as usize { format!("a[pa + {i}u]") } else { format!("b[pb + {}u]", i - a.1 as usize) };
                body += &format!("        let v{i} = un({from});\n");
            }
            for o in 0..o4 {
                body += &format!("        r{o} += {};\n", (0..i4).map(|i| format!("k[q + {}u] * v{i}", i * o4 + o)).collect::<Vec<_>>().join(" + "));
            }
            let src = include_str!("net.wgsl").replace("$START", &(0..o4).map(|o| format!("    var r{o} = bias[{o}];\n")).collect::<String>()).replace("$STRIDE", &(i4 * o4).to_string()).replace("$BODY", &body).replace("$OUT", &o4.to_string()).replace("$END", &(0..o4).map(|o| format!("    put(at + {o}u, r{o});\n")).collect::<String>());
            let p = pipe(src, "main");
            let out = feat(lv, o4 as u32);
            let (cw, ch) = (fw >> lv, fh >> lv);
            let un = uni(&[cw, ch, if a.2 { cw / 2 } else { cw }, cw]);
            let kb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.k"), contents: &raw(&k), usage: wgpu::BufferUsages::STORAGE });
            let ab = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.bias"), contents: &raw(&add), usage: wgpu::BufferUsages::STORAGE });
            let mut l = vec![(0, &un), (1, a.0), (3, &kb), (4, &out), (5, &ab)];
            if let Some(x) = b {
                l.push((2, x.0));
            }
            let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("reel.net"), layout: &p.get_bind_group_layout(0), entries: &l.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.as_entire_binding() }).collect::<Vec<_>>() });
            steps.push((p, bind, (cw, ch), None::<(wgpu::Buffer, u32)>));
            Ok((out, o4 as u32))
        };
        let input = feat(0, 3);
        let e0 = conv("enc_conv0", 0, (&input, 3, false), None)?;
        let e1 = conv("enc_conv1", 0, (&e0.0, e0.1, false), None)?;
        let p1 = feat(1, e1.1);
        let e2 = conv("enc_conv2", 1, (&p1, e1.1, false), None)?;
        let p2 = feat(2, e2.1);
        let e3 = conv("enc_conv3", 2, (&p2, e2.1, false), None)?;
        let p3 = feat(3, e3.1);
        let e4 = conv("enc_conv4", 3, (&p3, e3.1, false), None)?;
        let p4 = feat(4, e4.1);
        let e5 = conv("enc_conv5a", 4, (&p4, e4.1, false), None)?;
        let e6 = conv("enc_conv5b", 4, (&e5.0, e5.1, false), None)?;
        let a4 = conv("dec_conv4a", 3, (&e6.0, e6.1, true), Some((&p3, e3.1)))?;
        let b4 = conv("dec_conv4b", 3, (&a4.0, a4.1, false), None)?;
        let a3 = conv("dec_conv3a", 2, (&b4.0, b4.1, true), Some((&p2, e2.1)))?;
        let b3 = conv("dec_conv3b", 2, (&a3.0, a3.1, false), None)?;
        let a2 = conv("dec_conv2a", 1, (&b3.0, b3.1, true), Some((&p1, e1.1)))?;
        let b2 = conv("dec_conv2b", 1, (&a2.0, a2.1, false), None)?;
        let a1 = conv("dec_conv1a", 0, (&b2.0, b2.1, true), Some((&input, 3)))?;
        let b1 = conv("dec_conv1b", 0, (&a1.0, a1.1, false), None)?;
        let last = conv("dec_conv0", 0, (&b1.0, b1.1, false), None)?;
        let mut all = Vec::new();
        for (i, (p, bind, size, _)) in steps.into_iter().enumerate() {
            all.push(Layer { pipe: p, bind, size });
            let down = match i { 1 => Some((&e1, &p1, 0u32)), 2 => Some((&e2, &p2, 1)), 3 => Some((&e3, &p3, 2)), 4 => Some((&e4, &p4, 3)), _ => None };
            if let Some((from, to, lv)) = down {
                let (cw, ch) = (fw >> lv, fh >> lv);
                let un = uni(&[cw, ch, 0, 0, 0, from.1, 0, 0]);
                let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("reel.pool"), layout: &pooler.get_bind_group_layout(0), entries: &[(0, &un), (5, to), (6, &from.0)].map(|(b, r)| wgpu::BindGroupEntry { binding: b, resource: r.as_entire_binding() }) });
                all.push(Layer { pipe: pooler.clone(), bind, size: (cw / 2, ch / 2) });
            }
        }
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(format!("Cannot build the denoiser: {e}"));
        }
        Ok(Net { steps: all, store, loader, input, last: last.0, size: (w, h), full: (fw, fh) })
    }

    pub fn run(&self, enc: &mut wgpu::CommandEncoder, irr: &wgpu::Buffer, nid: &wgpu::Buffer, alb: &wgpu::Buffer, behind: &wgpu::Buffer, scale: f32, out: &wgpu::Buffer) -> Result<(), String> {
        let dev = &device()?.device;
        let ((w, h), (fw, fh)) = (self.size, self.full);
        let un = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.io"), contents: &[fw, fh, w, h, scale.to_bits(), 1, 0, 0].iter().flat_map(|x: &u32| x.to_le_bytes()).collect::<Vec<u8>>(), usage: wgpu::BufferUsages::UNIFORM });
        let bind = |p: &wgpu::ComputePipeline, l: &[(u32, &wgpu::Buffer)]| dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("reel.io"), layout: &p.get_bind_group_layout(0), entries: &l.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.as_entire_binding() }).collect::<Vec<_>>() });
        let first = bind(&self.loader, &[(0, &un), (1, irr), (2, nid), (3, alb), (4, behind), (5, &self.input)]);
        let end = bind(&self.store, &[(0, &un), (6, &self.last), (7, out)]);
        let mut go = |p: &wgpu::ComputePipeline, b: &wgpu::BindGroup, (x, y): (u32, u32)| {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(p);
            pass.set_bind_group(0, b, &[]);
            pass.dispatch_workgroups(x.div_ceil(8), y.div_ceil(8), 1);
        };
        go(&self.loader, &first, (fw, fh));
        self.steps.iter().for_each(|l| go(&l.pipe, &l.bind, l.size));
        go(&self.store, &end, (w, h));
        Ok(())
    }
}

pub struct Still<'a> {
    pub size: (u32, u32),
    pub irr: &'a [V3],
    pub normal: &'a [V3],
    pub albedo: &'a [V3],
    pub behind: &'a [V3],
    pub scale: f32,
}

pub fn still(a: &Still) -> Result<Vec<V3>, String> {
    let gpu = device()?;
    let dev = &gpu.device;
    let (w, h) = a.size;
    let net = Net::new(w, h)?;
    let held = |v: &[V3]| crate::film_kit::store(dev, "still", &crate::film_kit::raw(v.iter().map(|c| [c[0], c[1], c[2], 0.0])));
    let (irr, nrm, alb, back) = (held(a.irr), held(a.normal), held(a.albedo), held(a.behind));
    let out = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("still.out"), size: (w * h) as u64 * 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let mut enc = dev.create_command_encoder(&Default::default());
    net.run(&mut enc, &irr, &nrm, &alb, &back, a.scale, &out)?;
    gpu.queue.submit([enc.finish()]);
    let b = crate::film_kit::fetch(gpu, &[&out])?;
    let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(b[0].chunks_exact(16).map(|p| [f(p), f(&p[4..]), f(&p[8..])]).collect())
}

use super::run::device;
use std::time::Instant;
use wgpu::util::DeviceExt;

pub struct Ask<'a> {
    pub code: &'a str,
    pub size: (u32, u32),
    pub steps: u32,
    pub frame: [[f32; 4]; 4],
    pub params: &'a [[f32; 4]],
    pub inputs: &'a [&'a [[f32; 4]]],
    pub again: bool,
}

const BAND: u32 = 64;
const PATIENCE: f64 = 20.0;

fn raw(v: &[[f32; 4]]) -> Vec<u8> {
    v.iter().flatten().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn pass(a: &Ask) -> Result<Vec<[f32; 4]>, String> {
    let gpu = device()?;
    let dev = &gpu.device;
    let (w, h) = a.size;
    let size = (w * h) as u64 * 16;
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("style"), source: wgpu::ShaderSource::Wgsl(a.code.into()) });
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(format!("does not compile: {}", plain(&e.to_string())));
    }
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let slot = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None };
    let read = wgpu::BufferBindingType::Storage { read_only: true };
    let mut slots = vec![slot(0, wgpu::BufferBindingType::Uniform), slot(1, read), slot(2, wgpu::BufferBindingType::Storage { read_only: false })];
    if a.again {
        slots.push(slot(3, read));
    }
    slots.extend((0..a.inputs.len() as u32).map(|i| slot(4 + i, read)));
    let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("style"), entries: &slots });
    let whole = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("style"), bind_group_layouts: &[Some(&layout)], ..Default::default() });
    let pipe = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("style"), layout: Some(&whole), module: &module, entry_point: Some("livwerk_main"), compilation_options: Default::default(), cache: None });
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(format!("cannot run: {}", plain(&e.to_string())));
    }
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let held = |v: &[[f32; 4]]| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("style.in"), contents: &raw(if v.is_empty() { &[[0.0; 4]] } else { v }), usage: wgpu::BufferUsages::STORAGE });
    let free = || dev.create_buffer(&wgpu::BufferDescriptor { label: Some("style.out"), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let (params, inputs) = (held(a.params), a.inputs.iter().map(|i| held(i)).collect::<Vec<_>>());
    let turns = [free(), free()];
    let t0 = Instant::now();
    let mut done = 0u32;
    for step in 0..a.steps.max(1) {
        let (from, to) = (&turns[(step % 2) as usize], &turns[1 - (step % 2) as usize]);
        for y in (0..h).step_by(BAND as usize) {
            let mut f = a.frame;
            (f[3][0], f[3][1]) = (step as f32, y as f32);
            let frame = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("style.frame"), contents: &raw(&f), usage: wgpu::BufferUsages::UNIFORM });
            let mut l: Vec<(u32, &wgpu::Buffer)> = vec![(0, &frame), (1, &params), (2, to)];
            if a.again {
                l.push((3, from));
            }
            l.extend(inputs.iter().enumerate().map(|(i, b)| (4 + i as u32, b)));
            let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("style"), layout: &layout, entries: &l.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.as_entire_binding() }).collect::<Vec<_>>() });
            let mut enc = dev.create_command_encoder(&Default::default());
            {
                let mut p = enc.begin_compute_pass(&Default::default());
                p.set_pipeline(&pipe);
                p.set_bind_group(0, &bind, &[]);
                p.dispatch_workgroups(w.div_ceil(8), BAND.min(h - y).div_ceil(8), 1);
            }
            gpu.queue.submit([enc.finish()]);
            dev.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("stopped the graphics card: {e}"))?;
            done += 1;
            let all = a.steps.max(1) * h.div_ceil(BAND);
            let spent = t0.elapsed().as_secs_f64();
            if spent > 1.0 && spent / done as f64 * all as f64 > PATIENCE {
                return Err(format!("is too slow: about {:.0} s for one picture, the limit is {PATIENCE:.0} s", spent / done as f64 * all as f64));
            }
        }
    }
    let last = &turns[(a.steps.max(1) % 2) as usize];
    let back = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("style.back"), size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(last, 0, &back, 0, size);
    gpu.queue.submit([enc.finish()]);
    back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    dev.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("stopped the graphics card: {e}"))?;
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(format!("cannot run: {}", plain(&e.to_string())));
    }
    let v = back.slice(..).get_mapped_range().map_err(|e| format!("gave nothing back: {e:?}"))?;
    let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(v.chunks_exact(16).map(|b| [f(b), f(&b[4..]), f(&b[8..]), f(&b[12..])].map(|x| if x.is_finite() { x } else { 0.0 })).collect())
}

fn plain(e: &str) -> String {
    let place = e.find("wgsl:").map(|i| e[i + 5..].chars().take_while(|c| c.is_ascii_digit() || *c == ':').collect::<String>());
    let l: Vec<&str> = e.lines().map(str::trim).filter(|l| !l.is_empty() && !["In Device::", "Validation Error", "Caused by"].iter().any(|s| l.starts_with(s)) && !l.contains(['│', '┌', '└', '═'])).collect();
    let text = l.join(" ").replace("Shader 'style' parsing error: ", "");
    let text: String = text.chars().take(300).collect();
    place.map_or(text.clone(), |p| { let mut q = p.split(':'); format!("{text} (line {}, column {})", q.next().unwrap_or("?"), q.next().unwrap_or("?")) })
}

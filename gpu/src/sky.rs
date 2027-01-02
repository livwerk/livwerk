use super::film_kit::{fetch, uniform};
use super::live::{f32s, u32s};
use super::run::device;
use engine_core_mesh::v::V3;

macro_rules! site {
    ($name:literal) => {
        include_str!(concat!("../../site/app/lib/viewer/live/air/", $name, ".wgsl"))
    };
}

const SIDE: u32 = 128;
const FIELD: u32 = 1024;
const DOME: (u32, u32) = (2048, 320);

pub struct Sky {
    pub sun: [f32; 4],
    pub air: [f32; 4],
    pub cloud: [f32; 4],
    pub form: [f32; 4],
    pub wind: [f32; 4],
    pub hue: [f32; 4],
    pub beam: V3,
    pub night: f32,
}

pub fn sky(a: &Sky, (w, h): (u32, u32)) -> Result<Vec<V3>, String> {
    let gpu = device()?;
    let dev = &gpu.device;
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let make = |(w, h, d): (u32, u32, u32), format: wgpu::TextureFormat| dev.create_texture(&wgpu::TextureDescriptor { label: Some("sky"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: d }, mip_level_count: 1, sample_count: 1, dimension: if d > 1 { wgpu::TextureDimension::D3 } else { wgpu::TextureDimension::D2 }, format, usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
    let (half, byte) = (wgpu::TextureFormat::Rgba16Float, wgpu::TextureFormat::Rgba8Unorm);
    let [trans, multi, clear, dome] = [(256, 64, 1), (32, 32, 1), (512, 256, 1), (DOME.0, DOME.1, 1)].map(|s| make(s, half));
    let (body, field) = (make((SIDE, SIDE, SIDE), byte), make((FIELD, FIELD, 1), byte));
    let sampler = |edge: wgpu::AddressMode| dev.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: edge, address_mode_v: edge, address_mode_w: edge, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let (hold, around) = (sampler(wgpu::AddressMode::ClampToEdge), sampler(wgpu::AddressMode::Repeat));
    let module = |code: String| dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sky"), source: wgpu::ShaderSource::Wgsl(code.into()) });
    let noise = module(site!("noise").into());
    let (air, cloud) = (module(concat!(site!("common"), site!("clear")).into()), module(concat!(site!("common"), site!("cloud")).into()));
    let last = module(concat!(site!("heaven"), include_str!("sky.wgsl")).into());
    let pipe = |module: &wgpu::ShaderModule, entry: &str| dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("sky"), layout: None, module, entry_point: Some(entry), compilation_options: Default::default(), cache: crate::pipecache::get() });
    let run = |p: &wgpu::ComputePipeline, l: &[(u32, wgpu::BindingResource)], size: (u32, u32, u32)| {
        let entries: Vec<wgpu::BindGroupEntry> = l.iter().map(|(binding, r)| wgpu::BindGroupEntry { binding: *binding, resource: r.clone() }).collect();
        let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("sky"), layout: &p.get_bind_group_layout(0), entries: &entries });
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(p);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(size.0, size.1, size.2);
        }
        gpu.queue.submit([enc.finish()]);
    };
    let tex = wgpu::BindingResource::TextureView;
    let smp = wgpu::BindingResource::Sampler;
    let ask = |x: u32, y: u32| uniform(dev, &[f32s(&[a.sun, a.air, a.cloud, a.form, a.wind].concat()), u32s(&[DOME.0, DOME.1, x, y]), f32s(&[[0.0; 4], a.hue].concat())].concat());
    let u = ask(0, 0);
    run(&pipe(&noise, "body"), &[(0, tex(&body))], (SIDE / 4, SIDE / 4, SIDE / 4));
    run(&pipe(&air, "trans"), &[(0, u.as_entire_binding()), (4, tex(&trans))], (32, 8, 1));
    run(&pipe(&air, "multi"), &[(0, u.as_entire_binding()), (1, tex(&trans)), (3, smp(&hold)), (4, tex(&multi))], (4, 4, 1));
    run(&pipe(&air, "air"), &[(0, u.as_entire_binding()), (1, tex(&trans)), (2, tex(&multi)), (3, smp(&hold)), (4, tex(&clear))], (64, 32, 1));
    let cloudy = a.cloud[0] > 0.0 || a.form[2] > 0.0;
    if cloudy {
        run(&pipe(&cloud, "field"), &[(0, u.as_entire_binding()), (6, tex(&body)), (7, smp(&around)), (11, tex(&field))], (FIELD / 8, FIELD / 8, 1));
        let p = pipe(&cloud, "dome");
        for k in 0..64 {
            let u = ask(k % 8, k / 8);
            run(&p, &[(0, u.as_entire_binding()), (1, tex(&trans)), (3, smp(&hold)), (5, tex(&clear)), (6, tex(&body)), (7, smp(&around)), (8, tex(&dome)), (10, tex(&field))], (DOME.0 / 64, DOME.1 / 64, 1));
        }
    }
    let out = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("sky.out"), size: (w * h) as u64 * 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let u = uniform(dev, &[u32s(&[w, h, cloudy as u32, 0]), f32s(&[a.sun[0], a.sun[1], a.sun[2], a.night, a.beam[0], a.beam[1], a.beam[2], a.air[2]])].concat());
    run(&pipe(&last, "picture"), &[(0, u.as_entire_binding()), (1, tex(&clear)), (2, tex(&dome)), (3, smp(&around)), (4, out.as_entire_binding())], (w.div_ceil(8), h.div_ceil(8), 1));
    crate::pipecache::flush();
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(format!("Cannot paint the sky: {e}"));
    }
    let b = fetch(gpu, &[&out])?;
    let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(b[0].chunks_exact(16).map(|p| [f(p), f(&p[4..]), f(&p[8..])]).collect())
}

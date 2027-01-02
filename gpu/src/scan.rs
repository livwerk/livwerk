use crate::film_kit::{bind, go, uniform};
use crate::live::u32s;
use std::sync::OnceLock;

static PIPES: [OnceLock<wgpu::ComputePipeline>; 2] = [const { OnceLock::new() }; 2];
pub const WIDE: u32 = 65_535;

pub fn spread(groups: u32) -> (u32, u32) {
    if groups <= WIDE { (groups.max(1), 1) } else { (WIDE, groups.div_ceil(WIDE)) }
}

fn pipe(dev: &wgpu::Device, k: usize) -> &'static wgpu::ComputePipeline {
    PIPES[k].get_or_init(|| {
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scan"), source: wgpu::ShaderSource::Wgsl(include_str!("scan.wgsl").into()) });
        dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("scan"), layout: None, module: &module, entry_point: Some(["rise", "fall"][k]), compilation_options: Default::default(), cache: crate::pipecache::get() })
    })
}

pub fn scan(dev: &wgpu::Device, enc: &mut wgpu::CommandEncoder, low: &wgpu::Buffer, many: u32, tops: &mut Vec<wgpu::Buffer>) -> usize {
    let mut sizes = vec![many];
    while sizes[sizes.len() - 1] > 1 || sizes.len() == 1 {
        sizes.push(sizes[sizes.len() - 1].div_ceil(256));
    }
    for (k, n) in sizes.iter().enumerate().skip(1) {
        let size = *n as u64 * 4;
        let make = || dev.create_buffer(&wgpu::BufferDescriptor { label: Some("scan"), size: size.next_power_of_two().max(16), usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        match tops.get_mut(k - 1) {
            Some(b) if b.size() >= size => {}
            Some(b) => *b = make(),
            None => tops.push(make()),
        }
    }
    let at = |k: usize| if k == 0 { low } else { &tops[k - 1] };
    let asks: Vec<wgpu::Buffer> = sizes.iter().map(|n| uniform(dev, &u32s(&[*n, 0, 0, 0]))).collect();
    for k in 0..sizes.len() - 1 {
        let p = pipe(dev, 0);
        go(enc, p, &bind(dev, p, &[(0, &asks[k]), (1, at(k)), (2, at(k + 1))]), spread(sizes[k + 1].div_ceil(64)));
    }
    for k in (0..sizes.len() - 2).rev() {
        let p = pipe(dev, 1);
        go(enc, p, &bind(dev, p, &[(0, &asks[k]), (1, at(k)), (2, at(k + 1))]), spread(sizes[k].div_ceil(64)));
    }
    sizes.len() - 2
}

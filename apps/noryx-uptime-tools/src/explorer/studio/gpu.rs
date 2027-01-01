//! The worker owns an offscreen scene. Only the camera uniform changes while dragging.
use super::{Bounds, Camera, Mesh};
use anyhow::{Context, Result, ensure};
use image::RgbaImage;
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, OnceLock},
};
use wgpu::{self as w, util::DeviceExt};
const FORMAT: w::TextureFormat = w::TextureFormat::Rgba8UnormSrgb;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
type Vertex = [f32; 16];

struct Device {
    gpu: w::Device,
    queue: w::Queue,
    pipeline: w::RenderPipeline,
    sampler: w::Sampler,
    resolve: [w::RenderPipeline; 2],
}
impl Device {
    fn shared() -> Result<&'static Self> {
        static INSTANCE: OnceLock<Result<Device, String>> = OnceLock::new();
        INSTANCE
            .get_or_init(|| pollster::block_on(Self::open()).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
    async fn open() -> Result<Self> {
        let instance = w::Instance::new(&w::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&w::RequestAdapterOptions {
                power_preference: w::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await?;
        ensure!(
            adapter.get_info().device_type != w::DeviceType::Cpu,
            "Hardware acceleration unavailable"
        );
        let (gpu, queue) = adapter
            .request_device(&w::DeviceDescriptor {
                label: Some("NORYX Studio"),
                ..Default::default()
            })
            .await?;
        gpu.push_error_scope(w::ErrorFilter::Validation);
        let shader = gpu.create_shader_module(w::include_wgsl!("studio.wgsl"));
        let pipeline=gpu.create_render_pipeline(&w::RenderPipelineDescriptor{
            label:Some("Studio"),layout:None,cache:None,multiview:None,
            vertex:w::VertexState{module:&shader,entry_point:Some("vertex"),compilation_options:Default::default(),
                buffers:&[w::VertexBufferLayout{array_stride:64,step_mode:w::VertexStepMode::Vertex,
                    attributes:&w::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4,4=>Float32x4]}]},
            fragment:Some(w::FragmentState{module:&shader,entry_point:Some("fragment"),compilation_options:Default::default(),
                targets:&[Some(FORMAT.into())]}),
            primitive:Default::default(),
            depth_stencil:Some(w::DepthStencilState{format:DEPTH,depth_write_enabled:true,depth_compare:w::CompareFunction::LessEqual,
                stencil:Default::default(),bias:Default::default()}),
            multisample:w::MultisampleState{count:SAMPLES,..Default::default()},
        });
        let sampler = gpu.create_sampler(&w::SamplerDescriptor {
            address_mode_u: w::AddressMode::Repeat,
            address_mode_v: w::AddressMode::Repeat,
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            mipmap_filter: w::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let post = gpu.create_shader_module(w::include_wgsl!("resolve.wgsl"));
        let resolve = ["one", "two"].map(|entry| {
            gpu.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Studio resolve"),
                layout: None,
                cache: None,
                multiview: None,
                vertex: w::VertexState {
                    module: &post,
                    entry_point: Some("fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(w::FragmentState {
                    module: &post,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(FORMAT.into())],
                }),
                primitive: Default::default(),
                multisample: Default::default(),
                depth_stencil: None,
            })
        });
        if let Some(error) = gpu.pop_error_scope().await {
            anyhow::bail!("{error}");
        }
        Ok(Self {
            gpu,
            queue,
            pipeline,
            sampler,
            resolve,
        })
    }
    fn texture(&self, source: &RgbaImage, uniform: &w::Buffer) -> w::BindGroup {
        let (width, height) = source.dimensions();
        let levels = width.max(height).ilog2() + 1;
        let texture = self.gpu.create_texture(&w::TextureDescriptor {
            label: Some("Embedded base color"),
            size: w::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: FORMAT,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut mip = None;
        for level in 0..levels {
            let img = mip.as_ref().unwrap_or(source);
            let (width, height) = img.dimensions();
            self.queue.write_texture(
                w::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: w::Origin3d::ZERO,
                    aspect: w::TextureAspect::All,
                },
                img.as_raw(),
                w::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                w::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            if level + 1 < levels {
                mip = Some(image::imageops::resize(
                    img,
                    (width / 2).max(1),
                    (height / 2).max(1),
                    image::imageops::FilterType::Triangle,
                ));
            }
        }
        let view = texture.create_view(&Default::default());
        self.gpu.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::TextureView(&view),
                },
                w::BindGroupEntry {
                    binding: 2,
                    resource: w::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
}

struct Target {
    size: (u32, u32),
    color: w::TextureView,
    depth: w::TextureView,
    lit: w::TextureView,
    group: w::BindGroup,
    output: w::Texture,
    readback: w::Buffer,
    stride: u32,
}
impl Target {
    fn factor((w, h): (u32, u32)) -> u32 {
        if w * h <= 1_400_000 && w.max(h) <= 3072 {
            2
        } else {
            1
        }
    }
    fn new(device: &Device, size: (u32, u32)) -> Self {
        let gpu = &device.gpu;
        let factor = Self::factor(size);
        let (width, height) = size;
        let create = |format, samples, usage, scale| {
            gpu.create_texture(&w::TextureDescriptor {
                label: None,
                size: w::Extent3d {
                    width: width * scale,
                    height: height * scale,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: w::TextureDimension::D2,
                format,
                usage: w::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            })
        };
        let color = create(FORMAT, SAMPLES, w::TextureUsages::empty(), factor)
            .create_view(&Default::default());
        let depth = create(DEPTH, SAMPLES, w::TextureUsages::TEXTURE_BINDING, factor)
            .create_view(&Default::default());
        let lit = create(FORMAT, 1, w::TextureUsages::TEXTURE_BINDING, factor)
            .create_view(&Default::default());
        let group = gpu.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &device.resolve[factor as usize - 1].get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(&lit),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::TextureView(&depth),
                },
            ],
        });
        let output = create(FORMAT, 1, w::TextureUsages::COPY_SRC, 1);
        let stride = (width * 4).next_multiple_of(w::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = gpu.create_buffer(&w::BufferDescriptor {
            label: None,
            size: u64::from(stride * height),
            usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            size,
            color,
            depth,
            lit,
            group,
            output,
            readback,
            stride,
        }
    }
    fn read(&self, device: &Device, mut commands: w::CommandEncoder) -> Result<RgbaImage> {
        let (w, h) = self.size;
        commands.copy_texture_to_buffer(
            self.output.as_image_copy(),
            w::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: w::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.stride),
                    rows_per_image: None,
                },
            },
            self.output.size(),
        );
        device.queue.submit([commands.finish()]);
        let slice = self.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        slice.map_async(w::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.gpu.poll(w::PollType::Wait)?;
        rx.recv_timeout(std::time::Duration::from_secs(2))??;
        let bytes = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for row in bytes.chunks_exact(self.stride as usize) {
            pixels.extend_from_slice(&row[..(w * 4) as usize]);
        }
        drop(bytes);
        self.readback.unmap();
        RgbaImage::from_raw(w, h, pixels).context("Invalid frame")
    }
}

pub(super) struct Scene {
    device: &'static Device,
    bounds: Bounds,
    uniform: w::Buffer,
    vertices: w::Buffer,
    indices: w::Buffer,
    draws: Vec<(Range<u32>, w::BindGroup, Vec<u8>)>,
    markers: Range<u32>,
    target: Option<Target>,
}
impl Scene {
    pub fn new(mesh: &Mesh) -> Result<Self> {
        Self::with_bounds(mesh, Bounds::new(mesh)?)
    }
    pub(super) fn with_bounds(mesh: &Mesh, bounds: Bounds) -> Result<Self> {
        let device = Device::shared()?;
        let gpu = &device.gpu;
        let uniform = gpu.create_buffer(&w::BufferDescriptor {
            label: Some("Camera"),
            size: 96,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let white = RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]));
        let base = device.texture(&white, &uniform);
        let mut groups = HashMap::new();
        let mut vertices: Vec<Vertex> = vec![];
        let mut indices: Vec<u32> = vec![];
        let mut draws = vec![];
        for part in &mesh.parts {
            let start = indices.len() as u32;
            let offset = vertices.len() as u32;
            let [r, g, b] = part.color;
            for v in &part.vertices {
                let [x, y, z] =
                    ((glam::Vec3::from_array(v.p) - bounds.center) / bounds.span).to_array();
                let [nx, ny, nz] = v.n;
                vertices.push([
                    x,
                    y,
                    z,
                    nx,
                    ny,
                    nz,
                    v.uv[0],
                    v.uv[1],
                    r * v.tint[0],
                    g * v.tint[1],
                    b * v.tint[2],
                    part.material[0],
                    part.material[1],
                    0.,
                    super::rack::UNIT / bounds.span,
                    0.,
                ]);
            }
            indices.extend(part.ids.iter().map(|v| offset + *v as u32));
            let group = match &part.texture {
                None => base.clone(),
                Some(t) => groups
                    .entry(Arc::as_ptr(t))
                    .or_insert_with(|| device.texture(t, &uniform))
                    .clone(),
            };
            draws.push((start..indices.len() as u32, group, part.slots.clone()));
        }
        let start = indices.len() as u32;
        for [x, y] in [[-1., -1.], [3., -1.], [-1., 3.]] {
            indices.push(vertices.len() as u32);
            vertices.push([x, y, 0., 0., 0., 1., 0., 0., 0., 0., 0., 0., 0., 1., 0., 0.]);
        }
        draws.push((start..indices.len() as u32, base, vec![0]));
        let start = indices.len() as u32;
        for marker in &mesh.markers {
            let [x, y, z] =
                ((glam::Vec3::from_array(marker.p) - bounds.center) / bounds.span).to_array();
            for [u, v] in [[-1., -1.], [3., -1.], [-1., 3.]] {
                indices.push(vertices.len() as u32);
                vertices.push([
                    x,
                    y,
                    z,
                    0.,
                    0.,
                    1.,
                    u,
                    v,
                    0.,
                    0.,
                    0.,
                    0.,
                    0.,
                    if marker.power { 3. } else { 2. },
                    0.,
                    0.,
                ]);
            }
        }
        let markers = start..indices.len() as u32;
        let buffer = |contents, usage| {
            gpu.create_buffer_init(&w::util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
        };
        let vertices = buffer(bytemuck::cast_slice(&vertices), w::BufferUsages::VERTEX);
        let indices = buffer(bytemuck::cast_slice(&indices), w::BufferUsages::INDEX);
        Ok(Self {
            device,
            bounds,
            uniform,
            vertices,
            indices,
            draws,
            markers,
            target: None,
        })
    }
    pub fn render(&mut self, cam: Camera, size: (u32, u32)) -> Result<RgbaImage> {
        self.draw(cam, size, self.bounds.framing(cam, size), None)
    }
    pub(super) fn draw(
        &mut self,
        cam: Camera,
        size: (u32, u32),
        (scale, offset): (glam::Vec2, glam::Vec2),
        preview_slot: Option<u8>,
    ) -> Result<RgbaImage> {
        let device = self.device;
        let gpu = &device.gpu;
        let rotation = Camera::rotation(cam.yaw, cam.pitch);
        let mut camera = rotation
            .to_cols_array_2d()
            .map(|v| [v[0], v[1], v[2], 0.])
            .concat();
        camera.extend(cam.offset.extend(0.).to_array());
        let factor = Target::factor(size);
        camera.extend([
            scale.x,
            scale.y,
            offset.x,
            offset.y,
            (size.0 * factor) as f32,
            (size.1 * factor) as f32,
            factor as f32,
            0.,
        ]);
        device
            .queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&camera));
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.target = Some(Target::new(device, size));
        }
        let target = self.target.as_ref().context("Missing render target")?;
        let mut commands = gpu.create_command_encoder(&Default::default());
        let view = target.output.create_view(&Default::default());
        {
            let mut pass = commands.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Hardware preview"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &target.color,
                    resolve_target: Some(&target.lit),
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::TRANSPARENT),
                        store: w::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&device.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
            // The final draw is the full-screen studio backdrop.
            let count = self.draws.len() - usize::from(cam.transparent || preview_slot.is_some());
            for (range, group, slots) in &self.draws[..count] {
                pass.set_bind_group(0, group, &[]);
                for &slot in slots {
                    let first = u32::from(slot) + u32::from(preview_slot.unwrap_or(0));
                    pass.draw_indexed(range.clone(), 0, first..first + 1);
                }
            }
            if cam.markers && preview_slot.is_none() {
                pass.draw_indexed(self.markers.clone(), 0, 0..1);
            }
        }
        {
            let mut pass = commands.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Contact shading and resolution"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::BLACK),
                        store: w::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&device.resolve[factor as usize - 1]);
            pass.set_bind_group(0, &target.group, &[]);
            pass.draw(0..3, 0..1);
        }
        target.read(device, commands)
    }
}

//! THROWAWAY PROTOTYPE — `wgpu` WGSL `widget::Shader` rendering `assets/husky-hailstorm.png`
//! with true blend-mode per-key RGB glow (Multiply + Crevice Underglow + Skirt Rim).

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Color, Rectangle};

use crate::layout::{KEYS, KEY_COUNT, KeyShape, PHOTO_ASPECT, PHOTO_HEIGHT, PHOTO_WIDTH, StageTransform};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    stage_uv: [f32; 4],
    params: [f32; 4],
    extra: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GpuKey {
    rect: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct KeyBuffer {
    keys: [GpuKey; 70],
}

#[derive(Debug, Clone)]
pub struct StageShaderProgram {
    pub colors: [Option<Color>; KEY_COUNT],
    pub brightness: f32,
    pub variant_id: u8,
    pub hovered: Option<usize>,
    pub selected: Option<usize>,
}

#[derive(Debug)]
pub struct StagePrimitive {
    colors: [Option<Color>; KEY_COUNT],
    brightness: f32,
    variant_id: u8,
    hovered: Option<usize>,
    selected: Option<usize>,
}

impl<Message> shader::Program<Message> for StageShaderProgram {
    type State = ();
    type Primitive = StagePrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: iced::mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        StagePrimitive {
            colors: self.colors,
            brightness: self.brightness,
            variant_id: self.variant_id,
            hovered: self.hovered,
            selected: self.selected,
        }
    }
}

pub struct StagePipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    key_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    target_is_srgb: bool,
}

impl shader::Pipeline for StagePipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        // Load assets/husky-hailstorm.png once relative to crate manifest dir
        let photo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/husky-hailstorm.png");
        let rgba_img = image::open(&photo_path)
            .unwrap_or_else(|e| panic!("Failed to load keyboard photo at {}: {e}", photo_path.display()))
            .to_rgba8();
        let (img_w, img_h) = rgba_img.dimensions();

        // Keep texture as Rgba8Unorm so WGSL performs perceptual sRGB blend modes directly
        // and converts to linear at output if the swapchain surface format is sRGB.
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hailstorm_keyboard_photo"),
            size: wgpu::Extent3d {
                width: img_w,
                height: img_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba_img,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * img_w),
                rows_per_image: Some(img_h),
            },
            wgpu::Extent3d {
                width: img_w,
                height: img_h,
                depth_or_array_layers: 1,
            },
        );

        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hailstorm_photo_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hailstorm_stage_uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let key_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hailstorm_stage_keys"),
            size: std::mem::size_of::<KeyBuffer>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hailstorm_stage_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hailstorm_stage_bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: key_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hailstorm_stage_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("stage.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hailstorm_stage_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hailstorm_stage_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            uniform_buffer,
            key_buffer,
            bind_group,
            target_is_srgb: format.is_srgb(),
        }
    }
}

impl shader::Primitive for StagePrimitive {
    type Pipeline = StagePipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        let local_bounds = Rectangle::new(iced::Point::ORIGIN, bounds.size());
        let tf = StageTransform::fit(local_bounds);
        let bw = bounds.width.max(1.0);
        let bh = bounds.height.max(1.0);

        let uniforms = Uniforms {
            stage_uv: [
                tf.photo_rect.x / bw,
                tf.photo_rect.y / bh,
                tf.photo_rect.width / bw,
                tf.photo_rect.height / bh,
            ],
            params: [
                self.variant_id as f32,
                self.brightness,
                if pipeline.target_is_srgb { 1.0 } else { 0.0 },
                PHOTO_ASPECT,
            ],
            extra: [
                self.hovered.map(|i| i as f32).unwrap_or(-1.0),
                self.selected.map(|i| i as f32).unwrap_or(-1.0),
                PHOTO_WIDTH,
                PHOTO_HEIGHT,
            ],
        };

        let mut gpu_keys = [GpuKey::zeroed(); 70];
        let mut rect_slot = 0usize;
        for key in KEYS.iter() {
            let col = match self.colors[key.index] {
                Some(c) => [c.r, c.g, c.b, 1.0],
                None => [0.0, 0.0, 0.0, 0.0],
            };
            match key.shape {
                KeyShape::Rect(r) => {
                    gpu_keys[rect_slot] = GpuKey {
                        rect: [r.x0, r.y0, r.x1, r.y1],
                        color: col,
                    };
                    rect_slot += 1;
                }
                KeyShape::IsoEnter {
                    top_rect, bot_rect, ..
                } => {
                    gpu_keys[68] = GpuKey {
                        rect: [top_rect.x0, top_rect.y0, top_rect.x1, top_rect.y1],
                        color: col,
                    };
                    gpu_keys[69] = GpuKey {
                        rect: [bot_rect.x0, bot_rect.y0, bot_rect.x1, bot_rect.y1],
                        color: col,
                    };
                }
            }
        }

        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        queue.write_buffer(
            &pipeline.key_buffer,
            0,
            bytemuck::bytes_of(&KeyBuffer { keys: gpu_keys }),
        );
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

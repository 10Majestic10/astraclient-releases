//! 3D skin viewer (Phase 5): the player model drawn with wgpu inside an iced `shader` widget.
//!
//! Renders into a 4× MSAA texture (smooth silhouette, crisp nearest-sampled pixels), resolves
//! it and blends the premultiplied result onto the stage, so the stage light shows around it.
//! Frames are only drawn on input or while the model coasts, so an idle viewer costs 0 % GPU.

mod mesh;

use std::sync::Arc;

use astra_core::capes::Texture as CapeTexture;
use astra_core::skin::Skin;
use glam::{Mat4, Vec3};
use iced::widget::shader::{self, Action, Viewport};
use iced::{Event, Point, Rectangle, mouse, wgpu, window};

use mesh::Vertex;

/// Resting 3/4 view, like a character select screen.
const REST_YAW: f32 = 0.38;
const REST_PITCH: f32 = 0.10;
const DRAG_SPEED: f32 = 0.012;
const FRICTION: f32 = 0.90;
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What the Start page can show for the player model.
#[derive(Debug, Clone)]
pub enum SkinState {
    Loading,
    Ready(Arc<Skin>),
    /// No cached skin and no connection: the flat fallback figure is shown instead.
    Unavailable,
}

/// The widget program. `turn` is an extra yaw from the app (intro sweep, arrow keys).
pub struct SkinView {
    pub skin: Arc<Skin>,
    /// Astra cape worn by the figure (Capes page).
    pub cape: Option<Arc<CapeTexture>>,
    pub turn: f32,
}

pub struct Orbit {
    yaw: f32,
    pitch: f32,
    drag_from: Option<Point>,
    velocity: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: REST_YAW,
            pitch: REST_PITCH,
            drag_from: None,
            velocity: 0.0,
        }
    }
}

impl<M> shader::Program<M> for SkinView {
    type State = Orbit;
    type Primitive = SkinPrimitive;

    fn update(
        &self,
        s: &mut Orbit,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<M>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                s.drag_from = Some(cursor.position_over(bounds)?);
                s.velocity = 0.0;
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let from = s.drag_from?;
                s.yaw += (position.x - from.x) * DRAG_SPEED;
                s.pitch = (s.pitch + (position.y - from.y) * DRAG_SPEED).clamp(-0.5, 0.6);
                s.velocity = (position.x - from.x) * DRAG_SPEED;
                s.drag_from = Some(*position);
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                s.drag_from.take()?;
                (s.velocity.abs() > 1e-4).then(Action::request_redraw)
            }
            // Inertia after a flick: keep drawing only while the model still turns.
            Event::Window(window::Event::RedrawRequested(_))
                if s.drag_from.is_none() && s.velocity != 0.0 =>
            {
                s.yaw += s.velocity;
                s.velocity *= FRICTION;
                if s.velocity.abs() < 1e-4 {
                    s.velocity = 0.0;
                    None
                } else {
                    Some(Action::request_redraw())
                }
            }
            _ => None,
        }
    }

    fn draw(&self, s: &Orbit, _: mouse::Cursor, _: Rectangle) -> SkinPrimitive {
        SkinPrimitive {
            skin: Arc::clone(&self.skin),
            cape: self.cape.clone(),
            yaw: s.yaw + self.turn,
            pitch: s.pitch,
        }
    }

    fn mouse_interaction(
        &self,
        s: &Orbit,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match (s.drag_from, cursor.is_over(bounds)) {
            (Some(_), _) => mouse::Interaction::Grabbing,
            (None, true) => mouse::Interaction::Grab,
            (None, false) => mouse::Interaction::default(),
        }
    }
}

#[derive(Debug)]
pub struct SkinPrimitive {
    skin: Arc<Skin>,
    cape: Option<Arc<CapeTexture>>,
    yaw: f32,
    pitch: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
}

/// Model-view-projection for a widget of the given aspect ratio. Pixels → blocks of 1/16,
/// model centred on its chest, camera slightly above looking straight on.
fn matrices(yaw: f32, pitch: f32, aspect: f32) -> (Mat4, Mat4) {
    let model = Mat4::from_rotation_x(pitch)
        * Mat4::from_rotation_y(yaw)
        * Mat4::from_scale(Vec3::splat(1.0 / 16.0))
        * Mat4::from_translation(Vec3::new(0.0, -16.5, 0.0));
    let view = Mat4::look_at_rh(Vec3::new(0.0, 0.1, 5.8), Vec3::ZERO, Vec3::Y);
    let proj = Mat4::perspective_rh(24f32.to_radians(), aspect.max(0.01), 0.1, 50.0);
    (proj * view * model, model)
}

/// Where the feet touch the ground, in widget pixels from the top, so the floor shadow can sit
/// exactly under the model instead of at a guessed position.
pub fn floor_y(width: f32, height: f32) -> f32 {
    let (mvp, _) = matrices(REST_YAW, REST_PITCH, width / height);
    let feet = mvp.project_point3(Vec3::ZERO);
    (1.0 - feet.y) / 2.0 * height
}

/// Offscreen targets, recreated only when the widget's pixel size changes.
struct Targets {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    blit_group: wgpu::BindGroup,
    resolve: wgpu::TextureView,
}

pub struct SkinPipeline {
    format: wgpu::TextureFormat,
    model_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    model_layout: wgpu::BindGroupLayout,
    blit_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    vertices: wgpu::Buffer,
    /// Player vertices; the 36 cape vertices follow them in the same buffer.
    vertex_count: u32,
    slim: bool,
    /// Which skin and cape the bind group shows (pointer identity of the shared `Arc`s).
    skin_id: usize,
    cape_id: usize,
    model_group: Option<wgpu::BindGroup>,
    targets: Option<Targets>,
    /// Widget rectangle in physical pixels.
    rect: Rectangle,
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn vertex_buffer(device: &wgpu::Device, slim: bool) -> (wgpu::Buffer, u32) {
    use wgpu::util::DeviceExt;
    let mut vertices = mesh::build(slim);
    let count = vertices.len() as u32;
    vertices.extend(mesh::cape());
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("skin vertices"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    (buffer, count)
}

impl shader::Pipeline for SkinPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let model_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skin layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                sampler_entry(2),
                texture_entry(3),
            ],
        });
        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skin blit layout"),
            entries: &[texture_entry(0), sampler_entry(1)],
        });

        let model_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("skin shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("skin blit shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });

        let model_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("skin pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("skin pipeline layout"),
                bind_group_layouts: &[&model_layout],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &model_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32],
                }],
            },
            // No culling: the outer layer is double-sided, as in the game.
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &model_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview: None,
            cache: None,
        });

        let premultiplied = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("skin blit pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("skin blit pipeline layout"),
                    bind_group_layouts: &[&blit_layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: premultiplied,
                        alpha: premultiplied,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("skin nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skin uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (vertices, vertex_count) = vertex_buffer(device, false);

        Self {
            format,
            model_pipeline,
            blit_pipeline,
            model_layout,
            blit_layout,
            sampler,
            uniforms,
            vertices,
            vertex_count,
            slim: false,
            skin_id: 0,
            cape_id: 0,
            model_group: None,
            targets: None,
            rect: Rectangle::default(),
        }
    }
}

impl SkinPipeline {
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        skin: &Arc<Skin>,
        cape: Option<&Arc<CapeTexture>>,
    ) {
        use wgpu::util::DeviceExt;
        let make = |label, width, height, rgba: &[u8]| {
            device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                rgba,
            )
        };
        let texture = make("skin texture", 64, 64, &skin.rgba);
        // Without a cape a 1x1 stand-in keeps the layout; cape vertices are not drawn then.
        let cape_texture = match cape {
            Some(c) => make("cape texture", c.width, c.height, &c.rgba),
            None => make("no cape", 1, 1, &[0, 0, 0, 0]),
        };
        self.model_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skin bind group"),
            layout: &self.model_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &cape_texture.create_view(&Default::default()),
                    ),
                },
            ],
        }));
        if skin.slim != self.slim {
            (self.vertices, self.vertex_count) = vertex_buffer(device, skin.slim);
            self.slim = skin.slim;
        }
        self.skin_id = Arc::as_ptr(skin) as usize;
        self.cape_id = cape.map_or(0, |c| Arc::as_ptr(c) as usize);
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |label, format, samples, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let resolve = texture(
            "skin resolve",
            self.format,
            1,
            attach | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let blit_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skin blit bind group"),
            layout: &self.blit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resolve),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.targets = Some(Targets {
            size,
            msaa: texture("skin msaa", self.format, SAMPLES, attach),
            depth: texture("skin depth", DEPTH, SAMPLES, attach),
            blit_group,
            resolve,
        });
    }
}

impl shader::Primitive for SkinPrimitive {
    type Pipeline = SkinPipeline;

    fn prepare(
        &self,
        p: &mut SkinPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let cape_id = self.cape.as_ref().map_or(0, |c| Arc::as_ptr(c) as usize);
        if p.model_group.is_none()
            || p.skin_id != Arc::as_ptr(&self.skin) as usize
            || p.cape_id != cape_id
        {
            p.upload(device, queue, &self.skin, self.cape.as_ref());
        }
        let scale = viewport.scale_factor();
        p.rect = Rectangle {
            x: (bounds.x * scale).round(),
            y: (bounds.y * scale).round(),
            width: (bounds.width * scale).round().max(1.0),
            height: (bounds.height * scale).round().max(1.0),
        };
        p.ensure_targets(device, (p.rect.width as u32, p.rect.height as u32));
        let (mvp, model) = matrices(self.yaw, self.pitch, bounds.width / bounds.height.max(1.0));
        let u = Uniforms {
            mvp: mvp.to_cols_array_2d(),
            model: model.to_cols_array_2d(),
        };
        queue.write_buffer(&p.uniforms, 0, bytemuck::bytes_of(&u));
    }

    fn render(
        &self,
        p: &SkinPipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip: &Rectangle<u32>,
    ) {
        let (Some(t), Some(group)) = (&p.targets, &p.model_group) else {
            return;
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("skin model pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.msaa,
                    depth_slice: None,
                    resolve_target: Some(&t.resolve),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&p.model_pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, p.vertices.slice(..));
            let cape = if p.cape_id != 0 { 36 } else { 0 };
            pass.draw(0..p.vertex_count + cape, 0..1);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("skin blit pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let r = p.rect;
        pass.set_viewport(r.x, r.y, r.width, r.height, 0.0, 1.0);
        pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
        pass.set_pipeline(&p.blit_pipeline);
        pass.set_bind_group(0, &t.blit_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Projects a model-space point (skin pixels) to normalized device coordinates.
    fn ndc(yaw: f32, p: [f32; 3]) -> glam::Vec3 {
        let (mvp, _) = matrices(yaw, REST_PITCH, 300.0 / 370.0);
        mvp.project_point3(Vec3::from(p))
    }

    #[test]
    fn whole_figure_fits_the_view_in_any_rotation() {
        // Corners of the outer layer: head top ±4.5, feet, arms reach ±8.25.
        for yaw in [0.0, REST_YAW, 1.2, std::f32::consts::FRAC_PI_2, 3.0] {
            for p in [
                [-8.25, 0.0, -4.5],
                [8.25, 0.0, 4.5],
                [-4.5, 32.5, -4.5],
                [4.5, 32.5, 4.5],
            ] {
                let q = ndc(yaw, p);
                assert!(
                    q.x.abs() < 0.98 && q.y.abs() < 0.98,
                    "yaw {yaw}: {p:?} -> {q:?}"
                );
            }
        }
    }

    #[test]
    fn model_fills_most_of_the_height_and_floor_is_near_the_bottom() {
        let top = ndc(REST_YAW, [0.0, 32.5, 0.0]).y;
        let bottom = ndc(REST_YAW, [0.0, 0.0, 0.0]).y;
        assert!(
            top - bottom > 1.4,
            "model uses {:.0} % of the height",
            (top - bottom) * 50.0
        );
        let floor = floor_y(300.0, 370.0);
        assert!((300.0..360.0).contains(&floor), "floor at {floor}");
    }

    #[test]
    fn head_is_above_feet_and_face_points_to_the_camera() {
        assert!(ndc(0.0, [0.0, 32.0, 0.0]).y > ndc(0.0, [0.0, 0.0, 0.0]).y);
        // Front of the head (z = +4) is closer to the camera than the back (z = -4).
        assert!(ndc(0.0, [0.0, 28.0, 4.0]).z < ndc(0.0, [0.0, 28.0, -4.0]).z);
    }
}

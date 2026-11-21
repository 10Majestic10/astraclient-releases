//! Spike T02: Can iced 0.14 host our own wgpu renderer (depth buffer, nearest texture,
//! drag rotation with inertia) while staying idle when nothing changes?

use iced::mouse;
use iced::wgpu;
use iced::widget::shader::{self, Action, Viewport};
use iced::widget::{column, container, shader as shader_widget, text};
use iced::window;
use iced::{Color, Element, Event, Fill, Point, Rectangle};

use glam::{Mat4, Vec3};

fn main() -> iced::Result {
    iced::application(|| App, update, view)
        .title("Astra – Spike iced shader")
        .window_size((960.0, 640.0))
        .style(|_, _| iced::theme::Style {
            background_color: Color::from_rgb8(0x0D, 0x0A, 0x18),
            text_color: Color::from_rgb8(0xF5, 0xF3, 0xFF),
        })
        .run()
}

struct App;

#[derive(Debug, Clone)]
enum Message {}

fn update(_: &mut App, message: Message) {
    match message {}
}

fn view(_: &App) -> Element<'_, Message> {
    container(
        column![
            text("Ziehen zum Drehen – im Leerlauf sollte nichts neu gezeichnet werden").size(14),
            shader_widget(Cube).width(Fill).height(Fill),
        ]
        .spacing(12),
    )
    .padding(24)
    .into()
}

// ---------- Program: input + state (runs on the UI thread, cheap) ----------

struct Cube;

struct Orbit {
    yaw: f32,
    pitch: f32,
    drag_from: Option<Point>,
    velocity: f32,
}

impl Default for Orbit {
    // Angled start so depth testing and lighting are visible without input.
    fn default() -> Self {
        Self { yaw: 0.6, pitch: 0.45, drag_from: None, velocity: 0.0 }
    }
}

const DRAG_SPEED: f32 = 0.01;
const FRICTION: f32 = 0.92;

impl shader::Program<Message> for Cube {
    type State = Orbit;
    type Primitive = CubePrimitive;

    fn update(
        &self,
        s: &mut Orbit,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_over(bounds)?;
                s.drag_from = Some(pos);
                s.velocity = 0.0;
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let from = s.drag_from?;
                let (dx, dy) = (position.x - from.x, position.y - from.y);
                s.yaw += dx * DRAG_SPEED;
                s.pitch = (s.pitch + dy * DRAG_SPEED).clamp(-1.2, 1.2);
                s.velocity = dx * DRAG_SPEED;
                s.drag_from = Some(*position);
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                s.drag_from.take()?;
                (s.velocity.abs() > 1e-4).then(Action::request_redraw)
            }
            // Inertia: only keep requesting frames while the cube is still coasting.
            Event::Window(window::Event::RedrawRequested(_)) if s.drag_from.is_none() && s.velocity != 0.0 => {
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

    fn draw(&self, s: &Orbit, _: mouse::Cursor, _: Rectangle) -> CubePrimitive {
        CubePrimitive { yaw: s.yaw, pitch: s.pitch }
    }

    fn mouse_interaction(&self, s: &Orbit, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if s.drag_from.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

// ---------- Primitive + Pipeline: GPU side ----------

#[derive(Debug)]
struct CubePrimitive {
    yaw: f32,
    pitch: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct CubePipeline {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    depth: Option<(wgpu::TextureView, (u32, u32))>,
    /// Physical-pixel rect of the widget, set in `prepare`, used in `render`.
    viewport_rect: Rectangle,
}

impl shader::Pipeline for CubePipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        use wgpu::util::DeviceExt;

        let (verts, idx) = cube_mesh();
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube vertices"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube indices"),
            contents: bytemuck::cast_slice(&idx),
            usage: wgpu::BufferUsages::INDEX,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cube uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 8x8 purple/white checker: stands in for a skin texture, proves nearest sampling.
        let size = 8u32;
        let texels: Vec<u8> = (0..size * size)
            .flat_map(|i| {
                if (i % size + i / size) % 2 == 0 { [0x8B, 0x5C, 0xF6, 0xFF] } else { [0xF5, 0xF3, 0xFF, 0xFF] }
            })
            .collect();
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("checker"),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &texels,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cube bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cube bg"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cube shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("cube.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cube layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cube pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
                }],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            vertices,
            indices,
            index_count: idx.len() as u32,
            uniforms,
            bind_group,
            depth: None,
            viewport_rect: Rectangle::default(),
        }
    }
}

impl shader::Primitive for CubePrimitive {
    type Pipeline = CubePipeline;

    fn prepare(
        &self,
        p: &mut CubePipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        p.viewport_rect = Rectangle {
            x: bounds.x * scale,
            y: bounds.y * scale,
            width: bounds.width * scale,
            height: bounds.height * scale,
        };

        // Depth buffer must match the full render target; recreate only on resize.
        let target = viewport.physical_size();
        let size = (target.width.max(1), target.height.max(1));
        if p.depth.as_ref().map(|(_, s)| *s) != Some(size) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("cube depth"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            p.depth = Some((tex.create_view(&Default::default()), size));
        }

        let aspect = (bounds.width / bounds.height.max(1.0)).max(0.01);
        let model = Mat4::from_rotation_x(self.pitch) * Mat4::from_rotation_y(self.yaw);
        let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO, Vec3::Y);
        let proj = Mat4::perspective_rh(45f32.to_radians(), aspect, 0.1, 100.0);
        let u = Uniforms { mvp: (proj * view * model).to_cols_array_2d(), model: model.to_cols_array_2d() };
        queue.write_buffer(&p.uniforms, 0, bytemuck::bytes_of(&u));
    }

    // Own render pass (instead of `draw`) because we need a depth attachment.
    fn render(
        &self,
        p: &CubePipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip: &Rectangle<u32>,
    ) {
        let Some((depth, _)) = &p.depth else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cube pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let r = p.viewport_rect;
        pass.set_viewport(r.x, r.y, r.width, r.height, 0.0, 1.0);
        pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &p.bind_group, &[]);
        pass.set_vertex_buffer(0, p.vertices.slice(..));
        pass.set_index_buffer(p.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..p.index_count, 0, 0..1);
    }
}

fn cube_mesh() -> (Vec<Vertex>, Vec<u16>) {
    // (normal, right, up) per face; each face gets its own 4 vertices for flat normals + UVs.
    let faces = [
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    ];
    let mut v = Vec::new();
    let mut i = Vec::new();
    for (n, r, u) in faces {
        let base = v.len() as u16;
        for (sx, sy, uv) in [(-1.0, -1.0, [0.0, 1.0]), (1.0, -1.0, [1.0, 1.0]), (1.0, 1.0, [1.0, 0.0]), (-1.0, 1.0, [0.0, 0.0])] {
            let pos = n + r * sx + u * sy;
            v.push(Vertex { pos: pos.to_array(), normal: n.to_array(), uv });
        }
        i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (v, i)
}

#[cfg(test)]
mod tests {
    #[test]
    fn cube_mesh_is_closed_box() {
        let (v, i) = super::cube_mesh();
        assert_eq!(v.len(), 24);
        assert_eq!(i.len(), 36);
        assert!(v.iter().all(|v| v.pos.iter().all(|c| c.abs() == 1.0)));
    }
}

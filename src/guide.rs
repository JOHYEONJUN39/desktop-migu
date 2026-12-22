//! The tutorial and size controls share rounded shapes and pixel-aligned text.
use crate::{
    brain::ease,
    lesson::{Demo, Lesson},
    render::View,
    settings::{DEFAULT_SIZE, MAX_SIZE, MIN_SIZE},
    size_panel::Layout,
    strings::Language,
    text::{self, Weight},
};
use glam::Vec2;
use wgpu::{util::DeviceExt, *};

/// Inside the frame, in logical pixels.
pub const SIZE: Vec2 = Vec2::new(640., 470.);
const CAPTION: f32 = 132.;
// Her outline reaches this far below her feet, down to the window's edge.
const SOLE: f32 = 1.;

const WHITE: [f32; 3] = [1., 1., 1.];
const INK: [f32; 3] = [0.246, 0.196, 0.203];
const SOFT_INK: [f32; 3] = [0.400, 0.350, 0.357];
const MINT: [f32; 3] = [0.254, 0.783, 0.779];
const ROSE: [f32; 3] = [1., 0.584, 0.706];
const BLACK: [f32; 3] = [0.; 3];
// The system arrow is white on Windows, and black on macOS and most of Linux.
const ARROW: [[f32; 3]; 2] = if cfg!(windows) {
    [WHITE, BLACK]
} else {
    [BLACK, WHITE]
};

/// The area inside the window, in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    size: [u32; 2],
    dpi: f32,
}

impl Card {
    pub fn new(size: [u32; 2], dpi: f32) -> Self {
        Self { size, dpi }
    }

    /// Her desktop size, with the bottom of the window as the floor.
    pub fn view(&self, desktop: &View) -> View {
        let [w, h] = self.size;
        View {
            size: self.size,
            scale: desktop.scale,
            origin: Vec2::new((w as f32 * 0.5).round(), h as f32 - SOLE * self.dpi),
            paper: Color::WHITE,
        }
    }

    /// She stays inside the window and below the instructions.
    pub fn limits(&self, view: &View) -> Vec2 {
        // Far enough from the sides to stay off rounded window corners.
        let side = view.origin.x - 8. * self.dpi;
        Vec2::new(side, view.origin.y - CAPTION * self.dpi) / view.scale
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shape {
    rect: [f32; 4],
    fill: [f32; 4],
    line: [f32; 4],
    style: [f32; 4],
    extra: [f32; 4],
}

#[derive(Clone, Copy)]
struct Caption {
    // Row in the sheet, then size and baseline in pixels.
    row: u32,
    size: [u32; 2],
    baseline: i32,
}

struct Sheet {
    dpi: f32,
    titles: [Caption; 5],
    bodies: [Caption; 5],
    group: BindGroup,
}

/// The slider uses the same pixel-perfect text and rounded shapes as the
/// tutorial, while keeping its small window independent from tutorial state.
struct PanelSheet {
    dpi: f32,
    reset: Caption,
    ends: [Caption; 2],
    glyphs: Vec<Caption>,
    group: BindGroup,
}

pub struct Guide {
    language: Language,
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
    screen: Buffer,
    shapes: Buffer,
    sheet: Option<Sheet>,
    panel: Option<PanelSheet>,
}

const CAPACITY: usize = 24;
// Afterimages of the demonstrating cursor, and the pixels between them.
const ECHOES: usize = 8;
const SPACING: f32 = 10.;

struct Pen {
    shapes: Vec<Shape>,
    opacity: f32,
}

impl Pen {
    fn color(&self, rgb: [f32; 3]) -> [f32; 4] {
        [rgb[0], rgb[1], rgb[2], self.opacity]
    }
    fn caption(&mut self, c: Caption, x: f32, baseline: f32, rgb: [f32; 3]) {
        let min = Vec2::new(x, baseline - c.baseline as f32).round();
        self.shapes.push(Shape {
            rect: [
                min.x,
                min.y,
                min.x + c.size[0] as f32,
                min.y + c.size[1] as f32,
            ],
            fill: self.color(rgb),
            line: [0.; 4],
            style: [0., 0., 1., 0.],
            extra: [0., c.row as f32, 0., 0.],
        });
    }
    fn dot(&mut self, at: Vec2, r: f32, border: f32, rgb: [f32; 3]) {
        self.shapes.push(Shape {
            rect: [at.x - r, at.y - r, at.x + r, at.y + r],
            fill: self.color(rgb),
            line: self.color(INK),
            style: [r, border, 0., 0.],
            extra: [0.; 4],
        });
    }
    fn segment(&mut self, a: Vec2, b: Vec2, width: f32, rgb: [f32; 3]) {
        let (lo, hi) = (a.min(b) - width, a.max(b) + width);
        self.shapes.push(Shape {
            rect: [lo.x, lo.y, hi.x, hi.y],
            fill: self.color(rgb),
            line: [0.; 4],
            style: [0., width, 2., 0.],
            extra: [a.x, a.y, b.x, b.y],
        });
    }
    fn arrow(&mut self, tip: Vec2, scale: f32, dpi: f32, rim: bool) {
        let [fill, [r, g, b]] = ARROW;
        self.shapes.push(Shape {
            rect: [
                tip.x - 2. * scale,
                tip.y - 2. * scale,
                tip.x + 14. * scale,
                tip.y + 21. * scale,
            ],
            fill: self.color(fill),
            // Fades along with the fill, so this only says whether it's there.
            line: [r, g, b, f32::from(rim)],
            style: [0., dpi, 3., scale],
            extra: [tip.x, tip.y, 0., 0.],
        });
    }
    /// Faint copies a fixed distance apart, so a slow cursor leaves
    /// distinct arrows too instead of a smudge. At rest there are none.
    /// A black arrow leaves plain silhouettes; a white one needs its outline.
    fn trail(&mut self, trail: &[Demo], view: &View, dpi: f32) {
        let opacity = self.opacity;
        let (mut walked, mut count) = (0., 0);
        // A thin outline takes more ink than a silhouette to be noticed.
        let (rim, strength) = if ARROW[0] == WHITE {
            (true, 0.65)
        } else {
            (false, 0.4)
        };
        let first = self.shapes.len();
        for pair in trail.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|demo| view.screen(demo.at));
            let length = a.distance(b);
            while count < ECHOES && walked + length >= (count + 1) as f32 * SPACING * dpi {
                count += 1;
                let t = (count as f32 * SPACING * dpi - walked) / length;
                let fresh = pair[0].opacity + (pair[1].opacity - pair[0].opacity) * t;
                let near = 1. - count as f32 / (ECHOES + 1) as f32;
                self.opacity = opacity * fresh * near * strength;
                self.arrow(a.lerp(b, t), dpi, dpi, rim);
            }
            walked += length;
        }
        // The freshest lies on top.
        self.shapes[first..].reverse();
        self.opacity = opacity;
    }
    fn pointer(&mut self, demo: Demo, view: &View, dpi: f32) {
        self.opacity *= demo.opacity;
        let tip = view.screen(demo.at);
        let scale = dpi * if demo.pressed { 0.92 } else { 1. };
        if demo.pressed {
            let r = 15. * dpi;
            self.shapes.push(Shape {
                rect: [tip.x - r, tip.y - r, tip.x + r, tip.y + r],
                fill: [0.; 4],
                line: self.color(SOFT_INK),
                style: [r, 1.5 * dpi, 0., 0.],
                extra: [0.; 4],
            });
        }
        self.arrow(tip, scale, dpi, true);
    }
}

impl Guide {
    pub fn new(d: &Device, format: TextureFormat, language: Language) -> Self {
        let shader = d.create_shader_module(include_wgsl!("shaders/guide.wgsl"));
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Tutorial"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    count: None,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: false },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
            ],
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Tutorial"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Tutorial"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("shape"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: size_of::<Shape>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![
                        0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4
                    ],
                }],
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some(if format.is_srgb() {
                    "flat_shape_srgb"
                } else {
                    "flat_shape"
                }),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let buffer = |label, size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            language,
            layout,
            pipeline,
            screen: buffer("Tutorial frame", 16, BufferUsages::UNIFORM),
            shapes: buffer(
                "Tutorial shapes",
                (CAPACITY * size_of::<Shape>()) as u64,
                BufferUsages::VERTEX,
            ),
            sheet: None,
            panel: None,
        }
    }

    // Letter every line once. Moving to a display with another scale
    // letters them again instead of stretching the old pixels.
    fn atlas(
        &self,
        d: &Device,
        q: &Queue,
        label: &str,
        lines: Vec<text::Line>,
    ) -> (Vec<Caption>, BindGroup) {
        let width = lines.iter().map(|l| l.width).max().unwrap();
        let mut pixels = vec![];
        let mut captions = vec![];
        for line in lines {
            captions.push(Caption {
                row: pixels.len() as u32 / width,
                size: [line.width, line.height],
                baseline: line.baseline,
            });
            for row in line.pixels.chunks_exact(line.width as usize) {
                pixels.extend_from_slice(row);
                pixels.resize(pixels.len().next_multiple_of(width as usize), 0);
            }
        }
        let texture = d.create_texture_with_data(
            q,
            &TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width,
                    height: pixels.len() as u32 / width,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &pixels,
        );
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some(label),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.screen.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
            ],
        });
        (captions, group)
    }

    fn letter(&self, d: &Device, q: &Queue, dpi: f32) -> Sheet {
        let steps = self.language.strings().steps;
        let mut lines = vec![];
        for (title, body) in steps {
            lines.push(text::line(self.language, Weight::Bold, 32. * dpi, title));
            lines.push(text::line(self.language, Weight::Medium, 16. * dpi, body));
        }
        let (captions, group) = self.atlas(d, q, "Captions", lines);
        Sheet {
            dpi,
            titles: std::array::from_fn(|i| captions[2 * i]),
            bodies: std::array::from_fn(|i| captions[2 * i + 1]),
            group,
        }
    }

    fn letter_panel(&self, d: &Device, q: &Queue, dpi: f32) -> PanelSheet {
        let text = self.language.strings();
        let mut lines = vec![text::line(
            self.language,
            Weight::Medium,
            14. * dpi,
            text.reset_size,
        )];
        for value in [MIN_SIZE, MAX_SIZE] {
            lines.push(text::line(
                self.language,
                Weight::Medium,
                13. * dpi,
                &format!("{value}%"),
            ));
        }
        for glyph in "0123456789%".chars() {
            lines.push(text::line(
                self.language,
                Weight::Bold,
                28. * dpi,
                &glyph.to_string(),
            ));
        }
        let (captions, group) = self.atlas(d, q, "Size captions", lines);
        PanelSheet {
            dpi,
            reset: captions[0],
            ends: [captions[1], captions[2]],
            glyphs: captions[3..].to_vec(),
            group,
        }
    }

    /// Draw the character-size controls into their own native window.
    pub fn paint_size_panel(
        &mut self,
        renderer: &crate::render::Renderer,
        encoder: &mut CommandEncoder,
        output: &TextureView,
        layout: Layout,
        percent: u16,
        hover: bool,
    ) {
        let Layout { size, dpi } = layout;
        let q = &renderer.q;
        if self.panel.as_ref().is_none_or(|sheet| sheet.dpi != dpi) {
            self.panel = Some(self.letter_panel(&renderer.d, q, dpi));
        }
        let panel = self.panel.as_ref().unwrap();
        let (left, right, y) = layout.track();
        let thumb = layout.thumb(percent);
        let mut pen = Pen {
            shapes: Vec::with_capacity(12),
            opacity: 1.,
        };
        let mut x = 20. * dpi;
        for c in format!("{percent}%").chars() {
            let glyph = panel.glyphs[c.to_digit(10).unwrap_or(10) as usize];
            pen.caption(glyph, x, 43. * dpi, INK);
            x += glyph.size[0] as f32;
        }
        pen.segment(
            Vec2::new(left, y),
            Vec2::new(right, y),
            8. * dpi,
            [0.90, 0.87, 0.88],
        );
        pen.segment(Vec2::new(left, y), Vec2::new(thumb, y), 8. * dpi, MINT);
        pen.dot(
            Vec2::new(layout.thumb(DEFAULT_SIZE), y),
            2. * dpi,
            0.,
            WHITE,
        );
        pen.dot(Vec2::new(thumb, y), 11. * dpi, 2. * dpi, ROSE);
        let [min, max] = panel.ends;
        pen.caption(min, left - 5. * dpi, 116. * dpi, SOFT_INK);
        pen.caption(
            max,
            right + 5. * dpi - max.size[0] as f32,
            116. * dpi,
            SOFT_INK,
        );
        let reset = layout.reset();
        pen.shapes.push(Shape {
            rect: reset,
            fill: pen.color(if hover { MINT } else { [0.84, 0.96, 0.95] }),
            line: [0.; 4],
            style: [16. * dpi, 0., 0., 0.],
            extra: [0.; 4],
        });
        pen.caption(
            panel.reset,
            (reset[0] + reset[2] - panel.reset.size[0] as f32) * 0.5,
            37. * dpi,
            INK,
        );
        q.write_buffer(
            &self.screen,
            0,
            bytemuck::cast_slice(&[size[0] as f32, size[1] as f32, 0., 0.]),
        );
        q.write_buffer(&self.shapes, 0, bytemuck::cast_slice(&pen.shapes));
        let mut pass = crate::render::pass(encoder, output, LoadOp::Clear(Color::WHITE));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &panel.group, &[]);
        pass.set_vertex_buffer(0, self.shapes.slice(..));
        pass.draw(0..4, 0..pen.shapes.len() as u32);
    }

    /// Upload one frame. Returns the number of shapes behind and above her.
    fn prepare(&mut self, d: &Device, q: &Queue, view: &View, scene: &Scene) -> [u32; 2] {
        let card = scene.card;
        let dpi = card.dpi;
        if self.sheet.as_ref().is_none_or(|s| s.dpi != dpi) {
            self.sheet = Some(self.letter(d, q, dpi));
        }
        let sheet = self.sheet.as_ref().unwrap();
        let at = |x: f32, y: f32| Vec2::new(x, y) * dpi;
        let mut pen = Pen {
            shapes: Vec::with_capacity(CAPACITY),
            opacity: scene.opacity,
        };
        let lesson = scene.lesson;
        let index = lesson.step as usize;
        let done = index + usize::from(lesson.praise.is_some());
        // Everything hangs from one axis, with her at the foot of it.
        let middle = card.size[0] as f32 / dpi * 0.5;
        for i in 0..5 {
            // Pink marks what to do now.
            let (r, color) = if i < done {
                (5., MINT)
            } else if i == index {
                (5., ROSE)
            } else {
                (4., WHITE)
            };
            let x = middle + 20. * (i as f32 - 2.);
            pen.dot(at(x, 28.), r * dpi, 1.5 * dpi, color);
        }
        let opacity = pen.opacity;
        pen.opacity *= ease(lesson.shown, 0., 0.18);
        let title = sheet.titles[index];
        let body = sheet.bodies[index];
        let [title_x, body_x] = [title, body].map(|c| at(middle, 0.).x - c.size[0] as f32 * 0.5);
        if let Some(t) = lesson.praise {
            // A marker stroke under the title says it worked.
            let from = Vec2::new(title_x, at(0., 84.).y);
            let to = from + Vec2::X * title.size[0] as f32;
            pen.segment(from, from.lerp(to, ease(t, 0., 0.24)), 12. * dpi, MINT);
        }
        pen.caption(title, title_x, at(0., 84.).y, INK);
        pen.caption(body, body_x, at(0., 114.).y, SOFT_INK);
        let behind = pen.shapes.len() as u32;
        if let Some(demo) = scene.demo {
            pen.opacity = opacity;
            pen.trail(&scene.trail, view, dpi);
            pen.pointer(demo, view, dpi);
        }
        let [w, h] = view.size;
        q.write_buffer(
            &self.screen,
            0,
            bytemuck::cast_slice(&[w as f32, h as f32, 0., 0.]),
        );
        q.write_buffer(&self.shapes, 0, bytemuck::cast_slice(&pen.shapes));
        [behind, pen.shapes.len() as u32]
    }

    fn draw(&self, pass: &mut RenderPass<'_>, shapes: std::ops::Range<u32>) {
        if shapes.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.sheet.as_ref().unwrap().group, &[]);
        pass.set_vertex_buffer(0, self.shapes.slice(..));
        pass.draw(0..4, shapes);
    }
}

/// What the window shows in one frame.
pub struct Scene<'a> {
    pub card: Card,
    pub lesson: &'a Lesson,
    pub demo: Option<Demo>,
    pub trail: Vec<Demo>,
    pub opacity: f32,
}

impl crate::render::Renderer {
    /// The text goes behind her and the demonstrating cursor in front.
    pub fn paint_lesson(
        &mut self,
        encoder: &mut CommandEncoder,
        output: &TextureView,
        view: &View,
        drawing: &crate::render::Drawing,
        guide: &mut Guide,
        scene: &Scene,
    ) {
        let [behind, total] = guide.prepare(&self.d, &self.q, view, scene);
        {
            let mut pass = crate::render::pass(encoder, output, LoadOp::Clear(view.paper));
            guide.draw(&mut pass, 0..behind);
        }
        self.paint_over(encoder, output, view, drawing);
        let mut pass = crate::render::pass(encoder, output, LoadOp::Load);
        guide.draw(&mut pass, behind..total);
    }
}

//! The renderer (spec debugger §18.11, decision T311): draws a scene of the
//! engine (`wowlua_engine::scene`) with `wgpu`, off-screen into an image or
//! into a texture view the host presents (Studio's window).
//!
//! Fast by keeping work: images and glyphs are uploaded once and kept on
//! the GPU; a frame is one vertex buffer and a draw call per run of quads
//! sharing a texture, mask, blend mode and clip rectangle.

mod answers;
#[cfg(test)]
mod bench;
pub mod client;
mod combiners;
pub mod compare;
mod composite;
mod glyphs;
mod model;
mod world;

pub use world::project;

use std::collections::HashMap;

pub use wowlua_casc::Rgba;
pub use wowlua_casc::display::Display;
use wowlua_engine::scene::{Blend, Image, Item, ModelSource, Rect, Scene, Slice, Wrap};

/// Where images and fonts come from: the addon's folder, the user's
/// installation.
pub trait Assets {
    /// An image, decoded.
    fn image(&mut self, image: &Image) -> Option<Rgba>;
    /// A font file's bytes (`Fonts\FRIZQT__.TTF`).
    fn font(&mut self, path: &str) -> Option<Vec<u8>>;
    /// An atlas as the build's own tables give it (its file, region,
    /// size, slices, tiling); none to use the engine's.
    fn atlas(&mut self, _name: &str) -> Option<AtlasRegion> {
        None
    }
    /// A file of the client's storage by ID (models, skins, animations).
    fn file(&mut self, _id: u32) -> Option<Vec<u8>> {
        None
    }
    /// What a model shows, as the build's tables give it.
    fn model(&mut self, _source: &ModelSource) -> Option<Display> {
        None
    }
    /// A map's terrain tile, by column and row from the north-west
    /// (decision T522).
    fn terrain(
        &mut self,
        _map: u32,
        _x: i32,
        _y: i32,
    ) -> Option<std::sync::Arc<wowlua_casc::adt::Tile>> {
        None
    }
    /// A terrain tile's buildings and doodads (decision T523).
    fn objects(
        &mut self,
        _map: u32,
        _x: i32,
        _y: i32,
    ) -> Option<std::sync::Arc<wowlua_casc::obj::Objects>> {
        None
    }
    /// A building with its groups, by its root file (decision T523).
    fn building(&mut self, _file: u32) -> Option<std::sync::Arc<wowlua_casc::display::Building>> {
        None
    }
    /// A map's minimap picture of a terrain tile (a file ID; decision T525).
    fn minimap_tile(&mut self, _map: u32, _x: i32, _y: i32) -> Option<u32> {
        None
    }
    /// The light at a place of a map (north, west, up) at a time of day in
    /// half-minutes (decision T555), its clear or its storm set (the
    /// weather's, T565); none for a plain sky.
    fn light(
        &mut self,
        _map: u32,
        _at: [f64; 3],
        _day_time: f64,
        _kind: wowlua_casc::light::Kind,
    ) -> Option<wowlua_casc::light::Sky> {
        None
    }
    /// The build's weathers (decision T565).
    fn weathers(&mut self) -> Option<std::sync::Arc<wowlua_casc::weather::Weathers>> {
        None
    }
    /// The build's spell visuals (decision T582).
    fn spell_visuals(&mut self) -> Option<std::sync::Arc<wowlua_casc::spellvisual::SpellVisuals>> {
        None
    }
    /// The build's liquids (decision T557).
    fn liquids(&mut self) -> Option<std::sync::Arc<wowlua_casc::liquid::Liquids>> {
        None
    }
    /// The build's ground effects (decision T560).
    fn clutter(&mut self) -> Option<std::sync::Arc<wowlua_casc::clutter::Clutter>> {
        None
    }
}

/// An atlas's part of its file.
#[derive(Clone, Debug)]
pub struct AtlasRegion {
    pub image: Image,
    /// Left, right, top, bottom (0 to 1).
    pub coords: [f32; 4],
    /// Its size in the file's pixels.
    pub size: (u32, u32),
    pub tiles: (bool, bool),
}

/// One axis of a sliced or tiled quad: (destination start, length, source
/// start, length) pieces.
fn axis_pieces(
    start: f32,
    len: f32,
    src: (f32, f32),
    px: f32,
    margins: Option<(f32, f32)>,
    tile_middle: bool,
    unit: f32,
) -> Vec<(f32, f32, f32, f32)> {
    let (s0, s1) = src;
    let span = s1 - s0;
    let mut out = Vec::new();
    // The ends, as they are (scaled down where they would overlap).
    let (a, b) = margins.unwrap_or((0.0, 0.0));
    let (mut da, mut db) = (a * unit, b * unit);
    if da + db > len && da + db > 0.0 {
        let k = len / (da + db);
        da *= k;
        db *= k;
    }
    if da > 0.0 {
        out.push((start, da, s0, span * a / px));
    }
    let (ms, ml) = (start + da, len - da - db);
    let (src_ms, src_ml) = (s0 + span * a / px, span * (px - a - b) / px);
    if ml > 0.0 && src_ml > 0.0 {
        let tile = (px - a - b) * unit;
        if tile_middle && tile > 0.5 && ml / tile < 512.0 {
            let mut at = 0.0;
            while at < ml - 0.01 {
                let l = tile.min(ml - at);
                out.push((ms + at, l, src_ms, src_ml * l / tile));
                at += tile;
            }
        } else {
            out.push((ms, ml, src_ms, src_ml));
        }
    }
    if db > 0.0 {
        out.push((
            start + len - db,
            db,
            s0 + span * (px - b) / px,
            span * b / px,
        ));
    }
    out
}

/// The pieces of a grid: each column's of `xs` by each row's of `ys`, as
/// [`axis_pieces`] cuts them.
fn grid(xs: &[(f32, f32, f32, f32)], ys: &[(f32, f32, f32, f32)]) -> Vec<(Rect, [f32; 4])> {
    let mut out = Vec::with_capacity(xs.len() * ys.len());
    for &(y, h, v0, vl) in ys {
        for &(x, w, u0, ul) in xs {
            out.push((Rect { x, y, w, h }, [u0, u0 + ul, v0, v0 + vl]));
        }
    }
    out
}

/// A sliced picture's pieces in `r` (decision T671, `/stdtest engine
/// slices`): `src` its part of the file (left, right, top, bottom), `px`
/// that part's size in pixels, `unit` screen pixels per unit of the
/// texture's own coordinates. The margins count the picture's pixels and
/// draw at one scale for both axes, k = min(1, width / picture width,
/// height / picture height) in its own units; tiled, the edges and middle
/// repeat at that scale from the corners, the last copy cut off. A region
/// smaller than the picture both ways is the picture stretched: none.
fn slice_pieces(
    r: Rect,
    src: [f32; 4],
    px: (f32, f32),
    slice: Slice,
    unit: f32,
) -> Option<Vec<(Rect, [f32; 4])>> {
    let (rx, ry) = (r.w / unit / px.0, r.h / unit / px.1);
    if !(rx >= 1.0 || ry >= 1.0) {
        return None;
    }
    let k = rx.min(ry).min(1.0);
    let [l, t, rr, b] = slice.margins;
    let xs = axis_pieces(
        r.x,
        r.w,
        (src[0], src[1]),
        px.0,
        Some((l, rr)),
        slice.tiled,
        unit * k,
    );
    let ys = axis_pieces(
        r.y,
        r.h,
        (src[2], src[3]),
        px.1,
        Some((t, b)),
        slice.tiled,
        unit * k,
    );
    Some(grid(&xs, &ys))
}

/// Where a mask's image is under a point: its texture coordinate.
#[derive(Clone)]
enum MaskMap {
    /// Its rectangle and region, stretched.
    Whole(Rect, [f32; 4]),
    /// A sliced mask's pieces (as [`slice_pieces`]).
    Pieces(Vec<(Rect, [f32; 4])>),
}

impl MaskMap {
    /// The texture coordinate at `pos` of a quad whose centre is `mid`: the
    /// piece under the centre, carried on linearly (a quad is cut at the
    /// pieces' edges first).
    fn uv(&self, pos: [f32; 2], mid: [f32; 2]) -> [f32; 2] {
        let linear = |m: &Rect, region: &[f32; 4]| {
            if m.w <= 0.0 || m.h <= 0.0 {
                return [0.5, 0.5];
            }
            let (u, v) = ((pos[0] - m.x) / m.w, (pos[1] - m.y) / m.h);
            [
                region[0] + u * (region[1] - region[0]),
                region[2] + v * (region[3] - region[2]),
            ]
        };
        match self {
            MaskMap::Whole(m, region) => linear(m, region),
            MaskMap::Pieces(pieces) => {
                // The piece nearest the centre (outside, the edge's).
                let off = |p: &Rect| {
                    let dx = (p.x - mid[0]).max(mid[0] - p.x - p.w).max(0.0);
                    let dy = (p.y - mid[1]).max(mid[1] - p.y - p.h).max(0.0);
                    dx + dy
                };
                pieces
                    .iter()
                    .min_by(|a, b| off(&a.0).total_cmp(&off(&b.0)))
                    .map_or([0.5, 0.5], |(p, region)| linear(p, region))
            }
        }
    }
}

/// Pieces cut at the lines `xs` (`ys`) that cross them, each part's
/// texture coordinates its share of the piece's.
fn cut_pieces(pieces: Vec<(Rect, [f32; 4])>, xs: &[f32], ys: &[f32]) -> Vec<(Rect, [f32; 4])> {
    let mut out = Vec::with_capacity(pieces.len());
    for (p, [u0, u1, v0, v1]) in pieces {
        let inside = |cuts: &[f32], a: f32, len: f32| {
            let mut lines = vec![a];
            lines.extend(
                cuts.iter()
                    .copied()
                    .filter(|&c| c > a + 0.01 && c < a + len - 0.01),
            );
            lines.push(a + len);
            lines
        };
        let (cx, cy) = (inside(xs, p.x, p.w), inside(ys, p.y, p.h));
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for y in cy.windows(2) {
            let (t0, t1) = ((y[0] - p.y) / p.h, (y[1] - p.y) / p.h);
            for x in cx.windows(2) {
                let (s0, s1) = ((x[0] - p.x) / p.w, (x[1] - p.x) / p.w);
                out.push((
                    Rect {
                        x: x[0],
                        y: y[0],
                        w: x[1] - x[0],
                        h: y[1] - y[0],
                    },
                    [
                        lerp(u0, u1, s0),
                        lerp(u0, u1, s1),
                        lerp(v0, v1, t0),
                        lerp(v0, v1, t1),
                    ],
                ));
            }
        }
    }
    out
}

/// One axis of a plain image tiled (`SetHorizTile`, `SetVertTile`;
/// decision T598): from the texture coordinate `from` on (`dir` +1 or -1,
/// a flipped texture's -1), one whole image each `tile` pixels across
/// `len`, as (destination start, length, source start, source end)
/// pieces each within the image. Past the image's edge it repeats
/// (`Repeat`), mirrors every other copy (`Mirror`) or holds its edge
/// texels (`Clamp`: `texel` is half a texel, the edge texel's center that
/// far in), one piece for all of that.
fn tile_pieces(
    start: f32,
    len: f32,
    from: f32,
    dir: f32,
    tile: f32,
    wrap: Wrap,
    texel: f32,
) -> Vec<(f32, f32, f32, f32)> {
    let to = from + dir * len / tile.max(f32::MIN_POSITIVE);
    // Too small a tile, or too many copies, to draw piece by piece.
    if tile <= 0.5 || (wrap != Wrap::Clamp && len / tile >= 512.0) {
        return vec![(start, len, from, to)];
    }
    let mut out: Vec<(f32, f32, f32, f32)> = Vec::new();
    let (mut at, mut u) = (0.0f32, from);
    while at < len - 0.01 {
        // The next whole coordinate the way it runs, past this one.
        let next = if dir > 0.0 {
            u.floor() + 1.0
        } else {
            u.ceil() - 1.0
        };
        let whole = (next - u).abs() * tile;
        let (l, end) = if whole <= len - at {
            (whole, next)
        } else {
            (len - at, u + dir * (len - at) / tile)
        };
        // Its copy's number: 0 the image itself.
        let k = ((u + end) / 2.0).floor();
        let (s0, s1) = match wrap {
            Wrap::Repeat => (u - k, end - k),
            Wrap::Mirror if k.rem_euclid(2.0) == 1.0 => (1.0 - (u - k), 1.0 - (end - k)),
            Wrap::Mirror => (u - k, end - k),
            Wrap::Clamp if k == 0.0 => (u, end),
            Wrap::Clamp if k > 0.0 => (1.0 - texel, 1.0 - texel),
            Wrap::Clamp => (texel, texel),
        };
        // The edge held on: one piece.
        match out.last_mut() {
            Some(p) if s0 == s1 && p.2 == p.3 && p.2 == s0 => p.1 += l,
            _ => out.push((start + at, l, s0, s1)),
        }
        at += l;
        u = end;
        // Held at the edge to the end: no need to walk the copies.
        if wrap == Wrap::Clamp && s0 == s1 && (k > 0.0) == (dir > 0.0) && at < len - 0.01 {
            if let Some(p) = out.last_mut() {
                p.1 += len - at;
            }
            break;
        }
    }
    out
}

/// A plain image (a file, not an atlas) tiled on an axis, drawn at
/// `unit` pixels per image pixel in `r`: its pieces, as `tile_pieces` cuts
/// each axis, the other axis's coordinates as they are. The copies start
/// at the quad's left (top) texture coordinate; the right (bottom) one
/// only gives the direction. None to draw it as one quad: not tiled,
/// turned, or with texture coordinates that are not a rectangle (decision
/// T598).
fn plain_tile_pieces(
    q: &wowlua_engine::scene::Quad,
    r: Rect,
    unit: f32,
    size: (u32, u32),
) -> Option<Vec<(Rect, [f32; 4])>> {
    let tc = q.texcoord;
    let upright = tc[0] == tc[2] && tc[4] == tc[6] && tc[1] == tc[5] && tc[3] == tc[7];
    let image = matches!(q.image, Image::File(_) | Image::FileId(_));
    if !(q.tile.0 || q.tile.1) || q.rotation != 0.0 || !upright || !image {
        return None;
    }
    let axis = |start: f32, len: f32, (a, b): (f32, f32), tiled: bool, wrap: Wrap, px: u32| {
        if !tiled {
            return vec![(start, len, a, b)];
        }
        let px = px.max(1) as f32;
        let dir = if b < a { -1.0 } else { 1.0 };
        tile_pieces(start, len, a, dir, px * unit, wrap, 0.5 / px)
    };
    let xs = axis(r.x, r.w, (tc[0], tc[4]), q.tile.0, q.wrap.0, size.0);
    let ys = axis(r.y, r.h, (tc[1], tc[3]), q.tile.1, q.wrap.1, size.1);
    let mut out = Vec::with_capacity(xs.len() * ys.len());
    for &(y, h, v0, v1) in &ys {
        for &(x, w, u0, u1) in &xs {
            out.push((Rect { x, y, w, h }, [u0, u1, v0, v1]));
        }
    }
    Some(out)
}

/// An image and its mipmaps down to 1x1, each level the average of the
/// one above's 2x2 texels.
fn mipmaps(img: &Rgba) -> Vec<Rgba> {
    let mut levels = vec![img.clone()];
    loop {
        let l = levels.last().unwrap();
        if l.width <= 1 && l.height <= 1 {
            break;
        }
        let (w, h) = ((l.width / 2).max(1), (l.height / 2).max(1));
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let (y0, y1) = ((y * 2).min(l.height - 1), (y * 2 + 1).min(l.height - 1));
            for x in 0..w {
                let (x0, x1) = ((x * 2).min(l.width - 1), (x * 2 + 1).min(l.width - 1));
                for k in 0..4 {
                    let at =
                        |x: u32, y: u32| u32::from(l.pixels[((y * l.width + x) * 4) as usize + k]);
                    let sum = at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1);
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        levels.push(Rgba {
            width: w,
            height: h,
            pixels,
        });
    }
    levels
}

/// A quad's rectangle on whole pixels, as the client draws textures that
/// snap to the pixel grid (not turned ones): each edge rounded to the
/// nearest (unverified). Others keep their exact edges, and the GPU fills
/// the pixels whose centres they cover, one sample each: a line under a
/// pixel shows only where it crosses a centre (decision T633).
fn snapped(q: &wowlua_engine::scene::Quad, r: Rect) -> Rect {
    if !q.snap || q.rotation != 0.0 {
        return r;
    }
    let (x0, y0) = (r.x.round(), r.y.round());
    let (x1, y1) = ((r.x + r.w).round(), (r.y + r.h).round());
    Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

/// A buffer holding `contents`, written through the queue (no buffer
/// mapped at creation: a browser's WebGPU can refuse those).
pub(crate) fn buffer_with(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    // (writes are whole multiples of 4 bytes)
    let size = (contents.len() as u64)
        .next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
        .max(4);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if contents.len() as u64 == size {
        queue.write_buffer(&buffer, 0, contents);
    } else {
        let mut padded = contents.to_vec();
        padded.resize(size as usize, 0);
        queue.write_buffer(&buffer, 0, &padded);
    }
    buffer
}

/// No assets: every image a placeholder, every font a stand-in.
pub struct NoAssets;

impl Assets for NoAssets {
    fn image(&mut self, _: &Image) -> Option<Rgba> {
        None
    }
    fn font(&mut self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

/// The stand-in fonts (open licenses), for fonts not at hand.
const SANS: &[u8] = include_bytes!("../../wowlua-runtime/fonts/Figtree-Regular.ttf");
const SERIF: &[u8] = include_bytes!("../../wowlua-runtime/fonts/MarcellusSC-Regular.ttf");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// Where each of its masks' textures is sampled (`MASKS`).
    mask_uv: [[f32; 2]; MASKS],
    flags: u32,
}

/// The masks a texture takes (`AddMaskTexture`): the client's limit.
pub(crate) const MASKS: usize = 3;
/// No mask: white, sampled at its middle.
const NO_MASK_UV: [[f32; 2]; MASKS] = [[0.5, 0.5]; MASKS];

const DESATURATE: u32 = 1;
const ALPHA_KEY: u32 = 2;

#[derive(Clone, PartialEq, Eq, Hash)]
enum TexKey {
    Path(String),
    Id(u32),
    /// A model's texture, with its mipmaps.
    Model(u32),
    /// A UI texture drawn `TRILINEAR`, with its mipmaps.
    Mipmapped(Box<TexKey>),
}

pub(crate) struct Tex {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

/// A run of vertices drawn together.
struct Batch {
    pipeline: usize,
    tex: usize,
    mask: [usize; MASKS],
    clip: Option<Rect>,
    start: u32,
    end: u32,
}

pub struct Renderer {
    /// The vertices of the part being drawn, posed and placed (T538): each
    /// with the stamp of the part that posed it.
    posed: Vec<(u32, [f32; 3], [f32; 3])>,
    posed_stamp: u32,
    /// Which vertex a model's vertex became in the batch being drawn, with
    /// the batch's stamp.
    emitted: Vec<(u32, u32)>,
    emit_stamp: u32,
    /// The world's units' vertices and indices, kept from frame to frame
    /// (their room reused), and the farther units' last poses by unit
    /// (T538).
    world_verts: Vec<model::MVertex>,
    world_indices: Vec<u32>,
    world_poses: std::collections::HashMap<String, (u32, model::Posed)>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Vec<wgpu::RenderPipeline>,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    textures: Vec<Tex>,
    by_key: HashMap<TexKey, usize>,
    bind_groups: HashMap<(usize, [usize; MASKS]), wgpu::BindGroup>,
    fonts: Vec<fontdue::Font>,
    font_ids: HashMap<String, usize>,
    atlas: glyphs::Atlas,
    /// Indexes into `textures`.
    white: usize,
    missing: usize,
    atlas_tex: usize,
    models: model::Models,
    /// The 3D world's terrain and pipeline (decision T522).
    world: world::World,
    /// The textures the frame's models are drawn into, reused each frame.
    model_slots: Vec<usize>,
    model_slot_next: usize,
    /// The adapter's name, for reports.
    pub adapter: String,
    /// The screen's size (the vertex shader's uniform) and its bind group,
    /// rewritten each draw.
    screen: wgpu::Buffer,
    screen_group: wgpu::BindGroup,
    /// The quads' vertices and the buffer's size, rewritten each draw and
    /// made again only when a scene needs more.
    quads: Option<(wgpu::Buffer, u64)>,
    /// The memory both are written through, kept between draws: a buffer
    /// made is a wait in the GPU driver (`queue.write_buffer` makes one per
    /// write), and the size of its chunks.
    belt: wgpu::util::StagingBelt,
    belt_size: u64,
}

/// The color format the renderer draws in.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const PIPELINE_BLEND: usize = 0;
const PIPELINE_ADD: usize = 1;
const PIPELINE_MOD: usize = 2;
const PIPELINE_OPAQUE: usize = 3;
/// Colors premultiplied by alpha (a model's texture).
const PIPELINE_PREMUL: usize = 4;

impl Renderer {
    /// The 3D world's props posed one by one in its last frame: those that
    /// move, near the eye (decision T558).
    pub fn moving_props(&self) -> usize {
        self.world.moving
    }

    /// The 3D world's particles drawn in its last frame (decision T559).
    pub fn world_particles(&self) -> usize {
        self.world.particles
    }

    /// The spells' models on the 3D world's units and their missiles in
    /// flight in its last frame (decision T582).
    pub fn world_spell_effects(&self) -> (usize, usize) {
        (self.world.effects, self.world.missiles)
    }

    /// The ground's clutter placed in the 3D world's last frame (decision
    /// T560).
    pub fn world_clutter(&self) -> usize {
        self.world.clutter
    }

    /// The units' blob shadows drawn in the 3D world's last frame
    /// (decision T563).
    pub fn world_blobs(&self) -> usize {
        self.world.blobs
    }

    /// The sun's shadow maps drawn in the 3D world's last frame (decision
    /// T564).
    pub fn world_sun_maps(&self) -> usize {
        self.world.sun_maps
    }

    /// The weather's drops (rain, snowflakes, sand) drawn in the 3D
    /// world's last frame (decision T565).
    pub fn world_weather_drops(&self) -> u32 {
        self.world.weather_drops
    }

    /// The samples the 3D world was last drawn with (its MSAA, decision
    /// T578): 1 without.
    pub fn world_samples(&self) -> u32 {
        self.world.samples
    }

    /// The props' instances drawn into the sun's shadow maps in the 3D
    /// world's last frame (decision T581): those reaching into each map.
    pub fn world_sun_props(&self) -> usize {
        self.world.sun_props
    }

    /// A renderer on the first adapter there is (a software one when there
    /// is no GPU).
    pub async fn new() -> Result<Renderer, String> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let mut adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: None,
                ..Default::default()
            })
            .await;
        if adapter.is_err() {
            adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::default(),
                    force_fallback_adapter: true,
                    compatible_surface: None,
                    ..Default::default()
                })
                .await;
        }
        let adapter = adapter.map_err(|e| {
            format!("no GPU adapter to draw with ({e}); a software one (WARP, lavapipe) works too")
        })?;
        let name = adapter.get_info().name;
        let mut limits =
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        // (storage buffers where the adapter has them in the vertex stage:
        // the world's units skinned on the GPU, decision T540)
        if adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::VERTEX_STORAGE)
        {
            let most = adapter.limits();
            limits.max_storage_buffers_per_shader_stage =
                most.max_storage_buffers_per_shader_stage.min(8);
            limits.max_storage_buffer_binding_size = most.max_storage_buffer_binding_size;
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("wowlua"),
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("the GPU device: {e}"))?;
        Ok(Renderer::with_device(device, queue, name))
    }

    /// [`new`](Self::new), blocking (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new_blocking() -> Result<Renderer, String> {
        pollster::block_on(Renderer::new())
    }

    /// A renderer on the host's device (Studio's).
    pub fn with_device(device: wgpu::Device, queue: wgpu::Queue, adapter: String) -> Renderer {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("textures"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&screen_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let blend = |b: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ui"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x2, 4 => Float32x2, 5 => Float32x2, 6 => Uint32],
                    })],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: b,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
        let keep_alpha = C {
            src_factor: F::Zero,
            dst_factor: F::One,
            operation: O::Add,
        };
        let pipelines = vec![
            blend(Some(wgpu::BlendState {
                color: C {
                    src_factor: F::SrcAlpha,
                    dst_factor: F::OneMinusSrcAlpha,
                    operation: O::Add,
                },
                alpha: C {
                    src_factor: F::One,
                    dst_factor: F::OneMinusSrcAlpha,
                    operation: O::Add,
                },
            })),
            blend(Some(wgpu::BlendState {
                color: C {
                    src_factor: F::SrcAlpha,
                    dst_factor: F::One,
                    operation: O::Add,
                },
                alpha: keep_alpha,
            })),
            blend(Some(wgpu::BlendState {
                color: C {
                    src_factor: F::Dst,
                    dst_factor: F::Zero,
                    operation: O::Add,
                },
                alpha: keep_alpha,
            })),
            blend(None),
            blend(Some(wgpu::BlendState {
                color: C {
                    src_factor: F::One,
                    dst_factor: F::OneMinusSrcAlpha,
                    operation: O::Add,
                },
                alpha: C {
                    src_factor: F::One,
                    dst_factor: F::OneMinusSrcAlpha,
                    operation: O::Add,
                },
            })),
        ];
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // (only `TRILINEAR` textures have mipmaps to blend)
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let screen_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &screen_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });
        let mut r = Renderer {
            belt: wgpu::util::StagingBelt::new(device.clone(), 1 << 20),
            belt_size: 1 << 20,
            device,
            queue,
            pipelines,
            screen,
            screen_group,
            quads: None,
            tex_layout,
            sampler,
            textures: Vec::new(),
            by_key: HashMap::new(),
            bind_groups: HashMap::new(),
            fonts: Vec::new(),
            font_ids: HashMap::new(),
            atlas: glyphs::Atlas::default(),
            white: 0,
            posed: Vec::new(),
            posed_stamp: 0,
            emitted: Vec::new(),
            emit_stamp: 0,
            world_verts: Vec::new(),
            world_indices: Vec::new(),
            world_poses: std::collections::HashMap::new(),
            missing: 0,
            atlas_tex: 0,
            models: model::Models::default(),
            world: world::World::default(),
            model_slots: Vec::new(),
            model_slot_next: 0,
            adapter,
        };
        r.white = r.upload(&Rgba {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        });
        let mut checker = Vec::new();
        for y in 0..8 {
            for x in 0..8 {
                checker.extend_from_slice(if (x / 2 + y / 2) % 2 == 0 {
                    &[255, 0, 255, 255]
                } else {
                    &[40, 0, 40, 255]
                });
            }
        }
        r.missing = r.upload(&Rgba {
            width: 8,
            height: 8,
            pixels: checker,
        });
        r.atlas_tex = r.upload(&Rgba {
            width: glyphs::ATLAS,
            height: glyphs::ATLAS,
            pixels: vec![0; (glyphs::ATLAS * glyphs::ATLAS * 4) as usize],
        });
        for f in [SANS, SERIF] {
            if let Ok(font) = fontdue::Font::from_bytes(f, fontdue::FontSettings::default()) {
                r.fonts.push(font);
            }
        }
        r
    }

    fn upload(&mut self, img: &Rgba) -> usize {
        self.upload_levels(&[img])
    }

    /// Uploads an image with its mipmaps, as the client draws models'
    /// textures (seen small, they average their texels).
    fn upload_mipmapped(&mut self, img: &Rgba) -> usize {
        let levels = mipmaps(img);
        self.upload_levels(&levels.iter().collect::<Vec<_>>())
    }

    /// Uploads an image's levels (the first the image).
    fn upload_levels(&mut self, levels: &[&Rgba]) -> usize {
        let img = levels[0];
        let size = wgpu::Extent3d {
            width: img.width.max(1),
            height: img.height.max(1),
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, l) in levels.iter().enumerate() {
            let (w, h) = (l.width.max(1), l.height.max(1));
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &l.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.push(Tex {
            texture,
            view,
            width: size.width,
            height: size.height,
        });
        self.textures.len() - 1
    }

    /// The texture of an image: uploaded once (the placeholder when it
    /// cannot be read).
    fn texture(&mut self, image: &Image, assets: &mut dyn Assets) -> usize {
        self.filtered_texture(image, false, assets)
    }

    /// [`Renderer::texture`], with its mipmaps when `trilinear` (the UI's
    /// sampler blends between them; an image without has one level).
    fn filtered_texture(
        &mut self,
        image: &Image,
        trilinear: bool,
        assets: &mut dyn Assets,
    ) -> usize {
        let key = match image {
            Image::Color => return self.white,
            Image::File(p) => TexKey::Path(p.replace('/', "\\").to_ascii_lowercase()),
            Image::FileId(id) => TexKey::Id(*id),
            // The unit's model, else the flat stand-in.
            Image::Portrait { source, fallback } => {
                return match self.portrait(source, assets) {
                    Some(t) => t,
                    None => self.texture(&Image::File(fallback.clone()), assets),
                };
            }
        };
        let key = if trilinear {
            TexKey::Mipmapped(Box::new(key))
        } else {
            key
        };
        if let Some(&t) = self.by_key.get(&key) {
            return t;
        }
        let max = self.device.limits().max_texture_dimension_2d;
        let t = match assets.image(image) {
            Some(img) if img.width <= max && img.height <= max && trilinear => {
                self.upload_mipmapped(&img)
            }
            Some(img) if img.width <= max && img.height <= max => self.upload(&img),
            _ => self.missing,
        };
        self.by_key.insert(key, t);
        t
    }

    /// A model's texture (a file ID), with its mipmaps; uploaded once.
    fn model_texture(&mut self, file: u32, assets: &mut dyn Assets) -> usize {
        let key = TexKey::Model(file);
        if let Some(&t) = self.by_key.get(&key) {
            return t;
        }
        let max = self.device.limits().max_texture_dimension_2d;
        let t = match assets.image(&Image::FileId(file)) {
            Some(img) if img.width <= max && img.height <= max => self.upload_mipmapped(&img),
            _ => self.missing,
        };
        self.by_key.insert(key, t);
        t
    }

    /// The font of a path: the file's, else a stand-in.
    fn font(&mut self, path: &str, assets: &mut dyn Assets) -> usize {
        let key = path.replace('/', "\\").to_ascii_lowercase();
        if let Some(&f) = self.font_ids.get(&key) {
            return f;
        }
        let loaded = assets
            .font(path)
            .and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
        let id = match loaded {
            Some(f) => {
                self.fonts.push(f);
                self.fonts.len() - 1
            }
            None => {
                let serif = key.contains("morpheus") || key.contains("skurri");
                usize::from(serif && self.fonts.len() > 1)
            }
        };
        self.font_ids.insert(key, id);
        id
    }

    fn bind_group(&mut self, tex: usize, mask: [usize; MASKS]) -> &wgpu::BindGroup {
        let (device, layout, sampler, textures) = (
            &self.device,
            &self.tex_layout,
            &self.sampler,
            &self.textures,
        );
        self.bind_groups.entry((tex, mask)).or_insert_with(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&textures[tex].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&textures[mask[0]].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&textures[mask[1]].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&textures[mask[2]].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        })
    }

    /// The scene's vertices and batches, at `scale`.
    fn build(
        &mut self,
        scene: &Scene,
        scale: f32,
        assets: &mut dyn Assets,
    ) -> (Vec<Vertex>, Vec<Batch>) {
        let mut verts: Vec<Vertex> = Vec::new();
        let mut batches: Vec<Batch> = Vec::new();
        let push = |verts: &mut Vec<Vertex>,
                    batches: &mut Vec<Batch>,
                    pipeline: usize,
                    tex: usize,
                    mask: [usize; MASKS],
                    clip: Option<Rect>,
                    quad: [Vertex; 4]| {
            let start = verts.len() as u32;
            verts.extend_from_slice(&[quad[0], quad[1], quad[2], quad[2], quad[1], quad[3]]);
            let end = verts.len() as u32;
            match batches.last_mut() {
                Some(b)
                    if b.pipeline == pipeline
                        && b.tex == tex
                        && b.mask == mask
                        && b.clip == clip
                        && b.end == start =>
                {
                    b.end = end
                }
                _ => batches.push(Batch {
                    pipeline,
                    tex,
                    mask,
                    clip,
                    start,
                    end,
                }),
            }
        };
        let s = |r: Rect| Rect {
            x: r.x * scale,
            y: r.y * scale,
            w: r.w * scale,
            h: r.h * scale,
        };
        self.model_slot_next = 0;
        for item in &scene.items {
            match item {
                Item::Model(m) => {
                    let Some(tex) = self.draw_model(m, scale, assets) else {
                        continue;
                    };
                    let r = s(m.rect);
                    let c = [m.alpha; 4];
                    let mk = |pos: [f32; 2], uv: [f32; 2]| Vertex {
                        pos,
                        uv,
                        color: c,
                        mask_uv: NO_MASK_UV,
                        flags: 0,
                    };
                    let quad = [
                        mk([r.x, r.y], [0.0, 0.0]),
                        mk([r.x, r.y + r.h], [0.0, 1.0]),
                        mk([r.x + r.w, r.y], [1.0, 0.0]),
                        mk([r.x + r.w, r.y + r.h], [1.0, 1.0]),
                    ];
                    push(
                        &mut verts,
                        &mut batches,
                        PIPELINE_PREMUL,
                        tex,
                        [self.white; MASKS],
                        m.clip.map(s),
                        quad,
                    );
                }
                Item::Quad(q) => {
                    // The build's atlas, where the assets know it.
                    let own = q.atlas.as_deref().and_then(|n| assets.atlas(n));
                    let (image, tc) = match &own {
                        Some(a_) => {
                            let [l, r, t, b] = a_.coords;
                            let a = q.atlas_texcoord;
                            let mut tc = [0.0f32; 8];
                            for k in 0..4 {
                                tc[k * 2] = l + a[k * 2] * (r - l);
                                tc[k * 2 + 1] = t + a[k * 2 + 1] * (b - t);
                            }
                            (&a_.image, tc)
                        }
                        None => (&q.image, q.texcoord),
                    };
                    let tex = self.filtered_texture(image, q.trilinear, assets);
                    let r = snapped(q, s(q.rect));
                    let unit = q.unit * scale;
                    // Drawn upright (not turned, its coordinates a rectangle):
                    // its part of the file, left, right, top, bottom.
                    let upright = q.rotation == 0.0
                        && tc[0] == tc[2]
                        && tc[4] == tc[6]
                        && tc[1] == tc[5]
                        && tc[3] == tc[7];
                    let src = [tc[0], tc[4], tc[1], tc[3]];
                    let sliced = q
                        .slice
                        .filter(|_| upright && !matches!(image, Image::Color));
                    let pieces: Option<Vec<(Rect, [f32; 4])>> = if let Some(slice) = sliced {
                        // Sliced (decision T671): its part of the file is the
                        // picture, an atlas's in its units.
                        let (full, span) = match &own {
                            Some(a_) => (
                                slice
                                    .picture
                                    .unwrap_or((a_.size.0 as f32, a_.size.1 as f32)),
                                (a_.coords[1] - a_.coords[0], a_.coords[3] - a_.coords[2]),
                            ),
                            None => {
                                let t = &self.textures[tex];
                                ((t.width as f32, t.height as f32), (1.0, 1.0))
                            }
                        };
                        let part = |n: f32, d: f32| n.abs() / d.abs().max(1e-6);
                        let px = (
                            (full.0 * part(src[1] - src[0], span.0)).max(1.0),
                            (full.1 * part(src[3] - src[2], span.1)).max(1.0),
                        );
                        slice_pieces(r, src, px, slice, unit)
                    } else if let Some(a_) = &own {
                        // A tiling atlas drawn whole (not flipped): its copies.
                        let whole = q.atlas_texcoord == [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0];
                        (upright && whole && (a_.tiles.0 || a_.tiles.1)).then(|| {
                            let [l, rr, t, b] = a_.coords;
                            let (pw, ph) = (a_.size.0.max(1) as f32, a_.size.1.max(1) as f32);
                            let xs = axis_pieces(r.x, r.w, (l, rr), pw, None, a_.tiles.0, unit);
                            let ys = axis_pieces(r.y, r.h, (t, b), ph, None, a_.tiles.1, unit);
                            grid(&xs, &ys)
                        })
                    } else if q.atlas.is_none() {
                        // A plain image tiled: its copies.
                        let t = &self.textures[tex];
                        plain_tile_pieces(q, r, unit, (t.width, t.height))
                    } else {
                        None
                    };
                    // Its masks' images and where they lie (the build's
                    // atlas's where the assets know it). The slots it does
                    // not use repeat its first mask (white without one), so
                    // they add nothing to the union.
                    let mut mask = [self.white; MASKS];
                    let mut mask_at: [Option<MaskMap>; MASKS] = std::array::from_fn(|_| None);
                    for (k, m) in q.masks.iter().take(MASKS).enumerate() {
                        let own = m.atlas.as_deref().and_then(|n| assets.atlas(n));
                        let (image, region) = match &own {
                            Some(a) => (&a.image, a.coords),
                            None => (&m.image, m.region),
                        };
                        mask[k] = self.texture(image, assets);
                        let at = s(m.rect);
                        // A sliced mask as a sliced texture (`/stdtest engine
                        // slices`, S9).
                        let px = match &own {
                            Some(a) => m
                                .slice
                                .and_then(|sl| sl.picture)
                                .unwrap_or((a.size.0 as f32, a.size.1 as f32)),
                            None => {
                                let t = &self.textures[mask[k]];
                                (
                                    t.width as f32 * (region[1] - region[0]).abs(),
                                    t.height as f32 * (region[3] - region[2]).abs(),
                                )
                            }
                        };
                        let pieces = m.slice.and_then(|slice| {
                            slice_pieces(
                                at,
                                region,
                                (px.0.max(1.0), px.1.max(1.0)),
                                slice,
                                m.unit * scale,
                            )
                        });
                        mask_at[k] = Some(match pieces {
                            Some(p) => MaskMap::Pieces(p),
                            None => MaskMap::Whole(at, region),
                        });
                    }
                    for k in q.masks.len().clamp(1, MASKS)..MASKS {
                        mask[k] = mask[0];
                        mask_at[k] = mask_at[0].clone();
                    }
                    // Cut at a sliced mask's pieces' edges, each part maps
                    // into one piece. shortcut: a turned texture's sliced mask
                    // stretches over the mask's pieces; cut it too if one shows.
                    let (mut cut_x, mut cut_y) = (Vec::new(), Vec::new());
                    for m in mask_at.iter().take(q.masks.len()).flatten() {
                        if let MaskMap::Pieces(p) = m {
                            for (rect, _) in p {
                                cut_x.extend([rect.x, rect.x + rect.w]);
                                cut_y.extend([rect.y, rect.y + rect.h]);
                            }
                        }
                    }
                    let pieces = match pieces {
                        _ if cut_x.is_empty() || !upright => pieces,
                        Some(p) => Some(cut_pieces(p, &cut_x, &cut_y)),
                        None => Some(cut_pieces(vec![(r, src)], &cut_x, &cut_y)),
                    };
                    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let (sin, cos) = (-q.rotation).sin_cos();
                    let corner = |x: f32, y: f32| -> [f32; 2] {
                        let (dx, dy) = (x - cx, y - cy);
                        [cx + dx * cos - dy * sin, cy + dx * sin + dy * cos]
                    };
                    let flags = (if q.desaturated { DESATURATE } else { 0 })
                        | (if q.blend == Blend::AlphaKey {
                            ALPHA_KEY
                        } else {
                            0
                        });
                    // A gradient: each vertex's color by its place across
                    // the rectangle (the minimum's at left or bottom).
                    let shade = |pos: [f32; 2]| -> [f32; 4] {
                        let Some((horizontal, min, max)) = q.gradient else {
                            return q.color;
                        };
                        let t = if horizontal {
                            if r.w > 0.0 {
                                ((pos[0] - r.x) / r.w).clamp(0.0, 1.0)
                            } else {
                                0.0
                            }
                        } else if r.h > 0.0 {
                            ((r.y + r.h - pos[1]) / r.h).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let mut c = q.color;
                        for k in 0..4 {
                            c[k] *= min[k] + (max[k] - min[k]) * t;
                        }
                        c
                    };
                    // A vertex of the quad whose centre is `mid`.
                    let mk = |pos: [f32; 2], uv: [f32; 2], mid: [f32; 2]| Vertex {
                        pos,
                        uv,
                        color: shade(pos),
                        mask_uv: std::array::from_fn(|k| {
                            mask_at[k].as_ref().map_or([0.5, 0.5], |m| m.uv(pos, mid))
                        }),
                        flags,
                    };
                    let pipeline = match q.blend {
                        Blend::Blend => PIPELINE_BLEND,
                        Blend::Add => PIPELINE_ADD,
                        Blend::Mod => PIPELINE_MOD,
                        Blend::Disable | Blend::AlphaKey => PIPELINE_OPAQUE,
                    };
                    let quads: Vec<[Vertex; 4]> = match &pieces {
                        Some(pieces) => pieces
                            .iter()
                            .map(|(p, [u0, u1, v0, v1])| {
                                let mid = [p.x + p.w / 2.0, p.y + p.h / 2.0];
                                [
                                    mk([p.x, p.y], [*u0, *v0], mid),
                                    mk([p.x, p.y + p.h], [*u0, *v1], mid),
                                    mk([p.x + p.w, p.y], [*u1, *v0], mid),
                                    mk([p.x + p.w, p.y + p.h], [*u1, *v1], mid),
                                ]
                            })
                            .collect(),
                        None => vec![[
                            mk(corner(r.x, r.y), [tc[0], tc[1]], [cx, cy]),
                            mk(corner(r.x, r.y + r.h), [tc[2], tc[3]], [cx, cy]),
                            mk(corner(r.x + r.w, r.y), [tc[4], tc[5]], [cx, cy]),
                            mk(corner(r.x + r.w, r.y + r.h), [tc[6], tc[7]], [cx, cy]),
                        ]],
                    };
                    for quad in quads {
                        push(
                            &mut verts,
                            &mut batches,
                            pipeline,
                            tex,
                            mask,
                            q.clip.map(s),
                            quad,
                        );
                    }
                }
                Item::Text(t) => {
                    let font = self.font(&t.font, assets);
                    let px = (t.px * scale).max(1.0);
                    // The baseline: the font's height shared between its
                    // ascent and descent (the default UI's page number sits
                    // between its arrows so, as in game).
                    let ascent =
                        self.fonts[font]
                            .horizontal_line_metrics(px)
                            .map_or(px * 0.8, |m| {
                                let span = m.ascent - m.descent;
                                if span > 0.0 {
                                    px * m.ascent / span
                                } else {
                                    m.ascent
                                }
                            });
                    let line_h = t.line_height * scale;
                    // Shadow, outline, then the text.
                    let mut passes: Vec<([f32; 4], f32, f32, bool)> = Vec::new();
                    if let Some((c, dx, dy)) = t.shadow {
                        passes.push((c, dx * scale, dy * scale, true));
                    }
                    if t.outline > 0 {
                        let o = f32::from(t.outline) * scale.max(1.0);
                        for (dx, dy) in [
                            (-o, 0.0),
                            (o, 0.0),
                            (0.0, -o),
                            (0.0, o),
                            (-o, -o),
                            (o, -o),
                            (-o, o),
                            (o, o),
                        ] {
                            passes.push(([0.0, 0.0, 0.0, 1.0], dx, dy, true));
                        }
                    }
                    passes.push(([1.0; 4], 0.0, 0.0, false));
                    for (pc, dx, dy, fixed) in passes {
                        for line in &t.lines {
                            let baseline = line.y * scale + (line_h - px) / 2.0 + ascent;
                            for run in &line.runs {
                                let color = if fixed {
                                    [pc[0], pc[1], pc[2], pc[3] * run.color[3]]
                                } else {
                                    run.color
                                };
                                for (i, ch) in run.text.chars().enumerate() {
                                    let Some(g) = self.atlas.glyph(&self.fonts, font, px, ch)
                                    else {
                                        continue;
                                    };
                                    let x = (line.x * scale
                                        + run.xs.get(i).copied().unwrap_or(0.0) * scale
                                        + g.left
                                        + dx)
                                        .round();
                                    let y = (baseline - g.top + dy).round();
                                    let a = glyphs::ATLAS as f32;
                                    let (u0, v0, u1, v1) = (
                                        g.x as f32 / a,
                                        g.y as f32 / a,
                                        (g.x + g.w) as f32 / a,
                                        (g.y + g.h) as f32 / a,
                                    );
                                    let (w, h) = (g.w as f32, g.h as f32);
                                    let mk = |pos: [f32; 2], uv: [f32; 2]| Vertex {
                                        pos,
                                        uv,
                                        color,
                                        mask_uv: NO_MASK_UV,
                                        flags: 0,
                                    };
                                    let quad = [
                                        mk([x, y], [u0, v0]),
                                        mk([x, y + h], [u0, v1]),
                                        mk([x + w, y], [u1, v0]),
                                        mk([x + w, y + h], [u1, v1]),
                                    ];
                                    push(
                                        &mut verts,
                                        &mut batches,
                                        PIPELINE_BLEND,
                                        self.atlas_tex,
                                        [self.white; MASKS],
                                        t.clip.map(s),
                                        quad,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        (verts, batches)
    }

    fn upload_atlas(&mut self) {
        let Some((y0, y1)) = self.atlas.dirty.take() else {
            return;
        };
        let a = glyphs::ATLAS;
        let rows = &self.atlas.pixels[(y0 * a * 4) as usize..(y1 * a * 4) as usize];
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.textures[self.atlas_tex].texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rows,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * a),
                rows_per_image: Some(y1 - y0),
            },
            wgpu::Extent3d {
                width: a,
                height: y1 - y0,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Draws the scene into `view` (`width` × `height` pixels, the
    /// renderer's [`FORMAT`]) at `scale`, cleared to `clear` first. The
    /// encoder is submitted before the next draw.
    pub fn draw(
        &mut self,
        scene: &Scene,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f32,
        assets: &mut dyn Assets,
    ) -> wgpu::CommandEncoder {
        let (verts, batches) = self.build(scene, scale, assets);
        self.upload_atlas();
        for b in &batches {
            self.bind_group(b.tex, b.mask);
        }
        // One chunk holds a draw's writes: the belt keeps every chunk it
        // made, so a larger scene makes the belt again rather than add one.
        let upload = (std::mem::size_of_val(&verts[..]) as u64 + 64)
            .next_power_of_two()
            .max(1 << 20);
        if upload > self.belt_size {
            self.belt = wgpu::util::StagingBelt::new(self.device.clone(), upload);
            self.belt_size = upload;
        }
        // The previous draw's encoder is submitted: its memory is free again.
        self.belt.recall();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ui") });
        // The 3D world first, while it is on: the UI over it (T522).
        let world = scene.world.as_ref().inspect(|w| {
            self.draw_world(&mut encoder, view, width, height, w, assets);
        });
        let screen: [f32; 4] = [width as f32, height as f32, 0.0, 0.0];
        self.belt
            .write_buffer(
                &mut encoder,
                &self.screen,
                0,
                wgpu::BufferSize::new(16).expect("the screen's size"),
            )
            .copy_from_slice(bytemuck::cast_slice(&screen));
        let screen_group = &self.screen_group;
        let vbuf = (!verts.is_empty()).then(|| {
            let bytes: &[u8] = bytemuck::cast_slice(&verts);
            let len = (bytes.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
            if self.quads.as_ref().is_none_or(|(_, size)| *size < len) {
                // Room to grow: a larger scene makes it again, seldom.
                let size = len.next_power_of_two().max(64 * 1024);
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("quads"),
                    size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.quads = Some((buffer, size));
            }
            let (buffer, _) = self.quads.as_ref().expect("the quads' buffer");
            let mut view = self.belt.write_buffer(
                &mut encoder,
                buffer,
                0,
                wgpu::BufferSize::new(len).expect("a quad's vertices"),
            );
            view.slice(..bytes.len()).copy_from_slice(bytes);
            let pad = len as usize - bytes.len();
            view.slice(bytes.len()..).copy_from_slice(&[0; 4][..pad]);
            buffer.slice(..len)
        });
        self.belt.finish();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match world {
                            Some(_) => wgpu::LoadOp::Load,
                            None => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(vbuf) = vbuf {
                pass.set_vertex_buffer(0, vbuf);
                pass.set_bind_group(0, screen_group, &[]);
                for b in &batches {
                    let (x, y, w, h) = match b.clip {
                        Some(c) => {
                            let x0 = c.x.max(0.0).min(width as f32);
                            let y0 = c.y.max(0.0).min(height as f32);
                            let x1 = (c.x + c.w).max(0.0).min(width as f32);
                            let y1 = (c.y + c.h).max(0.0).min(height as f32);
                            (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32)
                        }
                        None => (0, 0, width, height),
                    };
                    if w == 0 || h == 0 {
                        continue;
                    }
                    pass.set_scissor_rect(x, y, w, h);
                    pass.set_pipeline(&self.pipelines[b.pipeline]);
                    pass.set_bind_group(1, &self.bind_groups[&(b.tex, b.mask)], &[]);
                    pass.draw(b.start..b.end, 0..1);
                }
            }
        }
        encoder
    }

    /// The scene as an image (`scale` times the screen's size), the part
    /// `crop` (screen pixels) gives, or all of it.
    pub async fn render(
        &mut self,
        scene: &Scene,
        scale: f32,
        crop: Option<Rect>,
        assets: &mut dyn Assets,
    ) -> Result<Rgba, String> {
        let width = ((scene.width as f32 * scale).round() as u32).max(1);
        let height = ((scene.height as f32 * scale).round() as u32).max(1);
        let max = self.device.limits().max_texture_dimension_2d;
        if width > max || height > max {
            return Err(format!(
                "{width}x{height} is larger than the GPU draws ({max})"
            ));
        }
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screenshot"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.draw(scene, &view, width, height, scale, assets);
        let row = (4 * width).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let mapped = Mapped::default();
        let done = mapped.clone();
        slice.map_async(wgpu::MapMode::Read, move |r| done.finish(r));
        // Natively the poll waits for the GPU; in the browser the event
        // loop calls back, and the future wakes.
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        mapped
            .await
            .map_err(|e| format!("reading the screenshot back: {e}"))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| format!("reading the screenshot back: {e}"))?;
        // The part asked for, opaque (the world behind the UI is black).
        let (cx, cy, cw, ch) = match crop {
            Some(c) => {
                let x0 = ((c.x * scale).floor().max(0.0) as u32).min(width);
                let y0 = ((c.y * scale).floor().max(0.0) as u32).min(height);
                let x1 = (((c.x + c.w) * scale).ceil().max(0.0) as u32).min(width);
                let y1 = (((c.y + c.h) * scale).ceil().max(0.0) as u32).min(height);
                (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
            }
            None => (0, 0, width, height),
        };
        let mut pixels = Vec::with_capacity((cw * ch * 4) as usize);
        for y in cy..(cy + ch).min(height) {
            let start = (y * row + cx * 4) as usize;
            let end = start + ((cw.min(width - cx)) * 4) as usize;
            pixels.extend_from_slice(&data[start..end]);
        }
        drop(data);
        buffer.unmap();
        for p in pixels.chunks_mut(4) {
            p[3] = 255;
        }
        Ok(Rgba {
            width: cw,
            height: ch,
            pixels,
        })
    }

    /// [`render`](Self::render), blocking (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_blocking(
        &mut self,
        scene: &Scene,
        scale: f32,
        crop: Option<Rect>,
        assets: &mut dyn Assets,
    ) -> Result<Rgba, String> {
        pollster::block_on(self.render(scene, scale, crop, assets))
    }

    /// Textures uploaded so far (placeholders included).
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// The size of a texture uploaded for an image, if it was.
    pub fn texture_size(&self, image: &Image) -> Option<(u32, u32)> {
        let key = match image {
            Image::Color => return Some((1, 1)),
            Image::File(p) => TexKey::Path(p.replace('/', "\\").to_ascii_lowercase()),
            Image::FileId(id) => TexKey::Id(*id),
            Image::Portrait { .. } => return Some((128, 128)),
        };
        self.by_key
            .get(&key)
            .map(|&t| (self.textures[t].width, self.textures[t].height))
    }
}

/// A buffer's mapping finishing: a future the map callback completes.
#[derive(Clone, Default)]
struct Mapped(std::sync::Arc<std::sync::Mutex<MappedState>>);

#[derive(Default)]
struct MappedState {
    result: Option<Result<(), wgpu::BufferAsyncError>>,
    waker: Option<std::task::Waker>,
}

impl Mapped {
    fn finish(&self, r: Result<(), wgpu::BufferAsyncError>) {
        if let Ok(mut s) = self.0.lock() {
            s.result = Some(r);
            if let Some(w) = s.waker.take() {
                w.wake();
            }
        }
    }
}

impl std::future::Future for Mapped {
    type Output = Result<(), wgpu::BufferAsyncError>;

    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let Ok(mut s) = self.0.lock() else {
            return std::task::Poll::Ready(Err(wgpu::BufferAsyncError));
        };
        match s.result.take() {
            Some(r) => std::task::Poll::Ready(r),
            None => {
                s.waker = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        }
    }
}

/// An image as PNG.
pub fn encode_png(img: &Rgba) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&img.pixels).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// A PNG's pixels, as RGBA.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        _ => return Err("an RGBA or gray PNG".into()),
    };
    Ok(Rgba {
        width: info.width,
        height: info.height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    /// Slicing as 1.60.1 draws it (decision T671, `/stdtest engine slices`):
    /// corners at one scale k = min(1, width / picture, height / picture),
    /// a region smaller than the picture both ways stretched, the tiles cut
    /// off at the end.
    #[test]
    fn slices_scale_corners_by_the_smaller_side() {
        let whole = [0.0, 1.0, 0.0, 1.0];
        let slice = |m: f32, tiled| Slice {
            margins: [m; 4],
            tiled,
            picture: None,
        };
        // S2: a 256-pixel picture in 512x128 with margins 64: 32 corners.
        let p = slice_pieces(
            rect(0.0, 0.0, 512.0, 128.0),
            whole,
            (256.0, 256.0),
            slice(64.0, false),
            1.0,
        )
        .unwrap();
        assert_eq!(p.len(), 9);
        assert_eq!(p[0], (rect(0.0, 0.0, 32.0, 32.0), [0.0, 0.25, 0.0, 0.25]));
        assert_eq!(p[8].0, rect(480.0, 96.0, 32.0, 32.0));
        // S3: bigger than the picture both ways, the corners as they are
        // (here at two screen pixels a unit).
        let p = slice_pieces(
            rect(0.0, 0.0, 4096.0, 1024.0),
            whole,
            (512.0, 512.0),
            slice(128.0, false),
            2.0,
        )
        .unwrap();
        assert_eq!(p[0].0, rect(0.0, 0.0, 256.0, 256.0));
        // S6 A: smaller both ways, the picture stretched.
        assert!(
            slice_pieces(
                rect(0.0, 0.0, 96.0, 96.0),
                whole,
                (256.0, 256.0),
                slice(64.0, false),
                1.0
            )
            .is_none()
        );
        // S14 E: tiled 480 wide, the middle's tiles 128, the last cut to 96.
        let p = slice_pieces(
            rect(0.0, 0.0, 480.0, 256.0),
            whole,
            (256.0, 256.0),
            slice(64.0, true),
            1.0,
        )
        .unwrap();
        let top: Vec<f32> = p
            .iter()
            .filter(|(r, _)| r.y == 0.0)
            .map(|(r, _)| r.w)
            .collect();
        assert_eq!(top, [64.0, 128.0, 128.0, 96.0, 64.0]);
        let last = p.iter().find(|(r, _)| r.y == 0.0 && r.w == 96.0).unwrap();
        assert_eq!(last.1[0], 0.25);
        assert_eq!(last.1[1], 0.25 + 0.5 * 0.75);
    }

    /// A quad cut at a sliced mask's lines: each part maps into one of
    /// its pieces.
    #[test]
    fn a_sliced_mask_maps_by_its_pieces() {
        let parts = cut_pieces(
            vec![(rect(0.0, 0.0, 10.0, 10.0), [0.0, 1.0, 0.0, 1.0])],
            &[4.0],
            &[],
        );
        assert_eq!(
            parts,
            [
                (rect(0.0, 0.0, 4.0, 10.0), [0.0, 0.4, 0.0, 1.0]),
                (rect(4.0, 0.0, 6.0, 10.0), [0.4, 1.0, 0.0, 1.0]),
            ]
        );
        let mask = MaskMap::Pieces(vec![
            (rect(0.0, 0.0, 4.0, 10.0), [0.0, 0.25, 0.0, 1.0]),
            (rect(4.0, 0.0, 6.0, 10.0), [0.25, 1.0, 0.0, 1.0]),
        ]);
        // The edge between them, by the part it belongs to.
        assert_eq!(mask.uv([4.0, 0.0], [2.0, 5.0]), [0.25, 0.0]);
        assert_eq!(mask.uv([4.0, 0.0], [7.0, 5.0]), [0.25, 0.0]);
        assert_eq!(mask.uv([10.0, 10.0], [7.0, 5.0]), [1.0, 1.0]);
    }

    /// A tiled axis: one copy per tile; past the image's edge `Repeat`
    /// starts it again, `Mirror` turns every other copy, `Clamp` holds the
    /// edge texel in one piece (decision T598).
    #[test]
    fn tiles_repeat_mirror_or_hold_the_edge() {
        let cut = |wrap| tile_pieces(5.0, 25.0, 0.0, 1.0, 10.0, wrap, 0.05);
        assert_eq!(
            cut(Wrap::Repeat),
            [
                (5.0, 10.0, 0.0, 1.0),
                (15.0, 10.0, 0.0, 1.0),
                (25.0, 5.0, 0.0, 0.5)
            ]
        );
        assert_eq!(
            cut(Wrap::Mirror),
            [
                (5.0, 10.0, 0.0, 1.0),
                (15.0, 10.0, 1.0, 0.0),
                (25.0, 5.0, 0.0, 0.5)
            ]
        );
        assert_eq!(
            cut(Wrap::Clamp),
            [(5.0, 10.0, 0.0, 1.0), (15.0, 15.0, 0.95, 0.95)]
        );
        // Shorter than a copy: part of the image, either way.
        assert_eq!(
            tile_pieces(0.0, 4.0, 0.0, 1.0, 10.0, Wrap::Clamp, 0.05),
            [(0.0, 4.0, 0.0, 0.4)]
        );
        // From halfway in: the rest of the copy, then whole ones.
        assert_eq!(
            tile_pieces(0.0, 15.0, 0.5, 1.0, 10.0, Wrap::Repeat, 0.05),
            [(0.0, 5.0, 0.5, 1.0), (5.0, 10.0, 0.0, 1.0)]
        );
        // Flipped: the coordinates run back, the edge held is the first
        // texel.
        assert_eq!(
            tile_pieces(0.0, 25.0, 1.0, -1.0, 10.0, Wrap::Clamp, 0.05),
            [(0.0, 10.0, 1.0, 0.0), (10.0, 15.0, 0.05, 0.05)]
        );
        // Thousands of copies held at the edge: still two pieces.
        assert_eq!(
            tile_pieces(0.0, 1e6, 0.0, 1.0, 10.0, Wrap::Clamp, 0.05).len(),
            2
        );
    }

    /// A plain image tiled across a quad: copies the image's pixel size
    /// times the unit on the tiled axis, the other axis as it is; atlases,
    /// turned or untiled quads are drawn whole.
    #[test]
    fn plain_tiled_quads_are_cut_into_copies() {
        let mut q = wowlua_engine::scene::Quad {
            widget: 0,
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: 50.0,
                h: 10.0,
            },
            image: Image::FileId(1),
            texcoord: [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0],
            atlas: None,
            atlas_texcoord: [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
            blend: Blend::Blend,
            desaturated: false,
            rotation: 0.0,
            tile: (true, false),
            wrap: (Wrap::Repeat, Wrap::Clamp),
            clip: None,
            masks: Vec::new(),
            unit: 1.0,
            snap: true,
            gradient: None,
            slice: None,
            trilinear: false,
        };
        let r = q.rect;
        let rects = |p: Option<Vec<(Rect, [f32; 4])>>| {
            p.expect("cut")
                .into_iter()
                .map(|(r, tc)| (r.x, r.w, tc))
                .collect::<Vec<_>>()
        };
        // 16 pixels wide at 2 pixels a pixel: 32 per copy.
        assert_eq!(
            rects(plain_tile_pieces(&q, r, 2.0, (16, 8))),
            [
                (0.0, 32.0, [0.0, 1.0, 0.0, 1.0]),
                (32.0, 18.0, [0.0, 0.5625, 0.0, 1.0])
            ]
        );
        q.wrap.0 = Wrap::Clamp;
        assert_eq!(
            rects(plain_tile_pieces(&q, r, 2.0, (16, 8))),
            [
                (0.0, 32.0, [0.0, 1.0, 0.0, 1.0]),
                (32.0, 18.0, [0.96875, 0.96875, 0.0, 1.0])
            ]
        );
        q.rotation = 1.0;
        assert!(plain_tile_pieces(&q, r, 2.0, (16, 8)).is_none());
        q.rotation = 0.0;
        q.tile = (false, false);
        assert!(plain_tile_pieces(&q, r, 2.0, (16, 8)).is_none());
    }

    /// Each level halves the one above (odd sizes round down, never below
    /// one) and averages its 2x2 texels.
    #[test]
    fn mipmaps_average_down_to_one_texel() {
        let img = Rgba {
            width: 4,
            height: 2,
            pixels: [
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [0, 0, 0, 0],
                [0, 0, 0, 0],
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [0, 0, 0, 0],
                [0, 0, 0, 0],
            ]
            .concat(),
        };
        let levels = mipmaps(&img);
        let sizes: Vec<(u32, u32)> = levels.iter().map(|l| (l.width, l.height)).collect();
        assert_eq!(sizes, [(4, 2), (2, 1), (1, 1)]);
        assert_eq!(levels[1].pixels, [128, 128, 128, 255, 0, 0, 0, 0]);
        assert_eq!(levels[2].pixels, [64, 64, 64, 128]);
    }
}

//! The one place that talks to the graphics driver. Every call there is `unsafe` in Rust's eyes, because the driver trusts what it is given; this layer
//! takes whole slices and typed handles, so the rest of the app cannot hand it a wrong length or a dangling pointer, and needs no `unsafe`
//! (the workspace denies it everywhere else).
//!
//! What is left to the caller: handles are used on the context that made them (there is only ever one), and a draw stays inside the buffer that is bound.

use glow::HasContext;

pub mod window;

/// Data made only of f32s with no gaps, so it can be sent to the card as bytes.
///
/// # Safety
/// The type is `repr(C)` (or a primitive), has no padding, and every field is plain numbers.
pub unsafe trait Plain: Copy {}
unsafe impl Plain for f32 {}
// repr(C), nine f32
unsafe impl Plain for pixbots_build::Vertex {}

fn bytes<T: Plain>(data: &[T]) -> &[u8] {
    // SAFETY: `Plain` promises no padding, and the slice's own length bounds the bytes
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(data)) }
}

type Loc<'a> = Option<&'a glow::UniformLocation>;

/// The graphics context.
pub struct Gfx(glow::Context);

/// Calls passed straight on: name(arguments) -> result.
macro_rules! pass {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
        // SAFETY: plain values and handles made by this same context; no pointers
        $(pub fn $name(&self, $($arg: $ty),*) $(-> $ret)? { unsafe { self.0.$name($($arg),*) } })*
    };
}

impl Gfx {
    pass! {
        active_texture(unit: u32);
        bind_buffer(target: u32, b: Option<glow::Buffer>);
        bind_framebuffer(target: u32, f: Option<glow::Framebuffer>);
        bind_renderbuffer(target: u32, r: Option<glow::Renderbuffer>);
        bind_texture(target: u32, t: Option<glow::Texture>);
        bind_vertex_array(v: Option<glow::VertexArray>);
        blend_equation(mode: u32);
        blend_func(src: u32, dst: u32);
        blit_framebuffer(x0: i32, y0: i32, x1: i32, y1: i32, u0: i32, v0: i32, u1: i32, v1: i32, mask: u32, filter: u32);
        check_framebuffer_status(target: u32) -> u32;
        clear(mask: u32);
        clear_buffer_f32_slice(target: u32, buffer: u32, values: &[f32]);
        clear_color(r: f32, g: f32, b: f32, a: f32);
        create_buffer() -> Result<glow::Buffer, String>;
        create_framebuffer() -> Result<glow::Framebuffer, String>;
        create_renderbuffer() -> Result<glow::Renderbuffer, String>;
        create_texture() -> Result<glow::Texture, String>;
        create_vertex_array() -> Result<glow::VertexArray, String>;
        delete_buffer(b: glow::Buffer);
        delete_framebuffer(f: glow::Framebuffer);
        delete_program(p: glow::Program);
        delete_renderbuffer(r: glow::Renderbuffer);
        delete_texture(t: glow::Texture);
        delete_vertex_array(v: glow::VertexArray);
        depth_mask(on: bool);
        disable(what: u32);
        draw_arrays(mode: u32, first: i32, count: i32);
        draw_buffers(buffers: &[u32]);
        enable(what: u32);
        enable_vertex_attrib_array(index: u32);
        framebuffer_renderbuffer(target: u32, at: u32, kind: u32, r: Option<glow::Renderbuffer>);
        framebuffer_texture_2d(target: u32, at: u32, kind: u32, t: Option<glow::Texture>, level: i32);
        get_error() -> u32;
        get_parameter_i32(what: u32) -> i32;
        get_parameter_string(what: u32) -> String;
        get_uniform_location(p: glow::Program, name: &str) -> Option<glow::UniformLocation>;
        read_buffer(what: u32);
        renderbuffer_storage_multisample(target: u32, samples: i32, format: u32, w: i32, h: i32);
        renderbuffer_storage(target: u32, format: u32, w: i32, h: i32);
        scissor(x: i32, y: i32, w: i32, h: i32);
        tex_parameter_i32(target: u32, what: u32, value: i32);
        uniform_1_f32(at: Loc, x: f32);
        uniform_1_f32_slice(at: Loc, v: &[f32]);
        uniform_1_i32(at: Loc, x: i32);
        uniform_2_f32(at: Loc, x: f32, y: f32);
        uniform_3_f32(at: Loc, x: f32, y: f32, z: f32);
        uniform_4_f32(at: Loc, x: f32, y: f32, z: f32, w: f32);
        uniform_4_f32_slice(at: Loc, v: &[f32]);
        uniform_matrix_4_f32_slice(at: Loc, transpose: bool, m: &[f32]);
        use_program(p: Option<glow::Program>);
        vertex_attrib_pointer_f32(index: u32, size: i32, kind: u32, normalized: bool, stride: i32, offset: i32);
        viewport(x: i32, y: i32, w: i32, h: i32);
    }

    /// Fill the bound buffer.
    pub fn buffer_data<T: Plain>(&self, target: u32, data: &[T], usage: u32) {
        // SAFETY: the driver copies the slice before returning
        unsafe { self.0.buffer_data_u8_slice(target, bytes(data), usage) }
    }

    /// Make room in the bound buffer for `n` of `T`.
    pub fn buffer_room<T: Plain>(&self, target: u32, n: usize, usage: u32) {
        // SAFETY: a size only
        unsafe { self.0.buffer_data_size(target, (n * std::mem::size_of::<T>()) as i32, usage) }
    }

    /// Overwrite the start of the bound buffer (the driver refuses more than there is room for).
    pub fn buffer_update<T: Plain>(&self, target: u32, data: &[T]) {
        // SAFETY: the driver copies the slice before returning
        unsafe { self.0.buffer_sub_data_u8_slice(target, 0, bytes(data)) }
    }

    /// An empty texture's storage.
    pub fn texture_storage(&self, w: i32, h: i32, internal: u32, format: u32, kind: u32) {
        // SAFETY: no pixels are read (None)
        unsafe { self.0.tex_image_2d(glow::TEXTURE_2D, 0, internal as i32, w, h, 0, format, kind, glow::PixelUnpackData::Slice(None)) }
    }

    /// The pixels of the framebuffer bound for reading, as RGBA, bottom row first.
    pub fn read_rgba(&self, w: u32, h: u32) -> Vec<u8> {
        let mut px = vec![0u8; w as usize * h as usize * 4];
        // SAFETY: rows are packed tightly, so w x h x 4 bytes is exactly what is written
        unsafe {
            self.0.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.0.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
        }
        px
    }

    /// The framebuffer bound now (the window's, or a screenshot's offscreen one), to draw the final picture back into.
    pub fn bound_framebuffer(&self) -> Option<glow::Framebuffer> {
        std::num::NonZeroU32::new(self.get_parameter_i32(glow::FRAMEBUFFER_BINDING) as u32).map(glow::NativeFramebuffer)
    }

    /// Compile and link a program, or say what the driver disliked.
    pub fn program(&self, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
        let gl = &self.0;
        // SAFETY: handles made here, on this context
        unsafe {
            let p = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                gl.attach_shader(p, s);
                shaders.push(s);
            }
            gl.link_program(p);
            if !gl.get_program_link_status(p) {
                return Err(gl.get_program_info_log(p));
            }
            for s in shaders {
                gl.delete_shader(s);
            }
            Ok(p)
        }
    }

    /// A vertex array over a new buffer of `Vertex` (place, normal, colour), both left bound.
    pub fn vertex_mesh(&self) -> Result<(glow::VertexArray, glow::Buffer), String> {
        let vao = self.create_vertex_array()?;
        let vbo = match self.create_buffer() {
            Ok(b) => b,
            Err(e) => {
                self.delete_vertex_array(vao);
                return Err(e);
            }
        };
        self.bind_vertex_array(Some(vao));
        self.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        for (at, offset) in [(0, 0), (1, 12), (2, 24)] {
            self.enable_vertex_attrib_array(at);
            self.vertex_attrib_pointer_f32(at, 3, glow::FLOAT, false, std::mem::size_of::<pixbots_build::Vertex>() as i32, offset);
        }
        Ok((vao, vbo))
    }
}

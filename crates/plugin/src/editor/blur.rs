//! A frosted-glass backdrop: blur what has been drawn under a rectangle so far.
//!
//! egui cannot read back what it has drawn, so this is an OpenGL paint callback. Where it runs,
//! the layers under it are already in the framebuffer: it copies that rectangle into a texture,
//! builds the texture's mipmaps, and draws it back through a few taps of a coarse mip level. That
//! is one small copy and one quad a frame, whatever the blur radius.
//!
//! If anything fails (no shaders, a framebuffer that cannot be copied), the callback stops
//! trying and [`Blur::works`] turns false, so the caller can draw a more opaque fill instead.

use egui_glow::glow::{self, HasContext};
use std::sync::{Arc, Mutex};

/// Say why the blur is off, in debug builds.
macro_rules! warn {
    ($($t:tt)*) => {
        if cfg!(debug_assertions) {
            eprintln!($($t)*);
        }
    };
}

#[derive(Default)]
struct Gl {
    program: Option<glow::Program>,
    texture: Option<glow::Texture>,
    buffer: Option<glow::Buffer>,
    vao: Option<glow::VertexArray>,
    size: (i32, i32),
    failed: bool,
}

/// The blur's GL objects, shared with the paint callbacks. Make a new one for each GL context.
#[derive(Clone, Default)]
pub struct Blur(Arc<Mutex<Gl>>);

impl Blur {
    /// False once the blur has failed; draw an opaque backdrop then.
    pub fn works(&self) -> bool {
        // iOS draws with Metal, where this OpenGL callback cannot run.
        if cfg!(target_os = "ios") {
            return false;
        }
        self.0.lock().map(|g| !g.failed).unwrap_or(false)
    }

    /// A shape that blurs what is under `rect` when painted. `strength` 1 is the usual frost;
    /// each doubling blurs twice as widely.
    pub fn shape(&self, rect: egui::Rect, strength: f32) -> egui::Shape {
        let gl = self.0.clone();
        egui::Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                if let Ok(mut g) = gl.lock()
                    && !g.failed
                {
                    // SAFETY: called by egui_glow on the thread that owns its context, which
                    // restores its own GL state afterwards.
                    let ok = unsafe { g.paint(painter.gl(), &info, strength) };
                    if !ok {
                        g.failed = true;
                    }
                }
            })),
        })
    }
}

const VERTEX: &str = r#"
#if NEW_SHADER_INTERFACE
    #define I in
    #define O out
#else
    #define I attribute
    #define O varying
#endif
I vec2 a_pos;
O vec2 v_uv;
void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAGMENT: &str = r#"
#ifdef GL_ES
    precision mediump float;
#endif
#if NEW_SHADER_INTERFACE
    #define I in
    #define TEX texture
    out vec4 out_color;
#else
    #define I varying
    #define TEX texture2D
    #define out_color gl_FragColor
#endif
uniform sampler2D u_tex;
uniform vec2 u_texel;
uniform float u_strength;
I vec2 v_uv;
void main() {
    // Seventeen taps of a mip level 8 pixels across, on two rings: wide and soft, but
    // still showing the shapes behind.
    // A coarser mip level and wider rings by the strength, so the whole blur widens.
    float BIAS = 3.0 + log2(u_strength);
    vec2 d = u_texel * 18.0 * u_strength;
    vec4 c = TEX(u_tex, v_uv, BIAS) * 0.12;
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.785398 + 0.392699;
        vec2 o = vec2(cos(a), sin(a)) * d;
        c += TEX(u_tex, v_uv + o * 0.5, BIAS) * 0.065;
        c += TEX(u_tex, v_uv + o, BIAS) * 0.045;
    }
    out_color = vec4(c.rgb, 1.0);
}
"#;

impl Gl {
    unsafe fn setup(&mut self, gl: &glow::Context) -> Option<()> {
        let version = egui_glow::ShaderVersion::get(gl);
        let header = format!(
            "{}\n#define NEW_SHADER_INTERFACE {}\n",
            version.version_declaration(),
            i32::from(version.is_new_shader_interface())
        );
        unsafe {
            let program = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            for (kind, src) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, FRAGMENT),
            ] {
                let s = gl.create_shader(kind).ok()?;
                gl.shader_source(s, &format!("{header}{src}"));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    warn!("blur shader: {}", gl.get_shader_info_log(s));
                    return None;
                }
                gl.attach_shader(program, s);
                shaders.push(s);
            }
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.link_program(program);
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            if !gl.get_program_link_status(program) {
                warn!("blur program: {}", gl.get_program_info_log(program));
                return None;
            }
            self.program = Some(program);

            let quad: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
            let buffer = gl.create_buffer().ok()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck_f32(&quad), glow::STATIC_DRAW);
            self.buffer = Some(buffer);
            if version.is_new_shader_interface() {
                self.vao = gl.create_vertex_array().ok();
            }

            let tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            self.texture = Some(tex);
        }
        Some(())
    }

    /// Returns false if the blur cannot work here.
    unsafe fn paint(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        strength: f32,
    ) -> bool {
        unsafe {
            if self.program.is_none() && self.setup(gl).is_none() {
                return false;
            }
            // The part of the rectangle that is on screen, in framebuffer pixels.
            let v = info.viewport_in_pixels();
            let [sw, sh] = info.screen_size_px.map(|s| s as i32);
            let x0 = v.left_px.max(0);
            let y0 = v.from_bottom_px.max(0);
            let x1 = (v.left_px + v.width_px).min(sw);
            let y1 = (v.from_bottom_px + v.height_px).min(sh);
            let (w, h) = (x1 - x0, y1 - y0);
            if w <= 0 || h <= 0 {
                return true;
            }
            while gl.get_error() != glow::NO_ERROR {}

            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, self.texture);
            if self.size != (w, h) {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                self.size = (w, h);
            }
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, x0, y0, w, h);
            gl.generate_mipmap(glow::TEXTURE_2D);
            if gl.get_error() != glow::NO_ERROR {
                warn!("blur: could not copy the framebuffer");
                return false;
            }

            gl.viewport(x0, y0, w, h);
            gl.disable(glow::BLEND);
            gl.use_program(self.program);
            if let Some(p) = self.program {
                let loc = gl.get_uniform_location(p, "u_tex");
                gl.uniform_1_i32(loc.as_ref(), 0);
                let loc = gl.get_uniform_location(p, "u_texel");
                gl.uniform_2_f32(loc.as_ref(), 1.0 / w as f32, 1.0 / h as f32);
                let loc = gl.get_uniform_location(p, "u_strength");
                gl.uniform_1_f32(loc.as_ref(), strength.max(0.25));
            }
            if let Some(vao) = self.vao {
                gl.bind_vertex_array(Some(vao));
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, self.buffer);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.disable_vertex_attrib_array(0);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
            gl.get_error() == glow::NO_ERROR
        }
    }
}

fn bytemuck_f32(v: &[f32]) -> &[u8] {
    // SAFETY: f32 has no padding and any byte pattern of it is valid to read as u8.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), std::mem::size_of_val(v)) }
}

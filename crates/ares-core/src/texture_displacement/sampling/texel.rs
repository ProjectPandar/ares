use super::super::{DecodedHeightTexture, TextureTileMethod};
use super::project::{Vec2f, Vec3f, add, scale};

const fn byte_lut() -> [f32; 256] {
    let mut table = [0.0f32; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = i as f32 / 255.0;
        i += 1;
    }
    table
}

static BYTE_TO_F32: [f32; 256] = byte_lut();

#[inline]
fn repeat01(mut x: f32) -> f32 {
    x %= 1.0;
    if x < 0.0 { x + 1.0 } else { x }
}

#[inline]
fn mirrored_repeat01(mut x: f32) -> f32 {
    x = x.abs() % 2.0;
    if x > 1.0 { 2.0 - x } else { x }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TexelTap {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub tx: f32,
    pub ty: f32,
}

impl DecodedHeightTexture {
    pub fn texel_tap(
        &self,
        uv: Vec2f,
        tile_enabled: bool,
        tile_method: TextureTileMethod,
    ) -> Option<TexelTap> {
        if self.empty() {
            return None;
        }
        if !tile_enabled && (uv[0] < 0.0 || uv[0] >= 1.0 || uv[1] < 0.0 || uv[1] >= 1.0) {
            return None;
        }
        let (u, v) = if !tile_enabled {
            (uv[0], uv[1])
        } else if tile_method == TextureTileMethod::MirroredRepeat {
            if uv[0] >= 0.0 && uv[0] < 1.0 && uv[1] >= 0.0 && uv[1] < 1.0 {
                (uv[0], uv[1])
            } else {
                (mirrored_repeat01(uv[0]), mirrored_repeat01(uv[1]))
            }
        } else if uv[0] >= 0.0 && uv[0] < 1.0 && uv[1] >= 0.0 && uv[1] < 1.0 {
            (uv[0], uv[1])
        } else {
            (repeat01(uv[0]), repeat01(uv[1]))
        };
        let fx = u * self.width as f32;
        let fy = v * self.height as f32;
        let fx_floor = fx.floor();
        let fy_floor = fy.floor();
        let x0 = (fx_floor as i32).clamp(0, self.width - 1);
        let y0 = (fy_floor as i32).clamp(0, self.height - 1);
        let x1 = if tile_enabled {
            (x0 + 1) % self.width
        } else {
            (x0 + 1).min(self.width - 1)
        };
        let y1 = if tile_enabled {
            (y0 + 1) % self.height
        } else {
            (y0 + 1).min(self.height - 1)
        };
        Some(TexelTap {
            x0,
            y0,
            x1,
            y1,
            tx: fx - fx_floor,
            ty: fy - fy_floor,
        })
    }

    pub fn sample(&self, uv: Vec2f, tile_enabled: bool, tile_method: TextureTileMethod) -> f32 {
        let Some(tap) = self.texel_tap(uv, tile_enabled, tile_method) else {
            return 0.0;
        };
        let at = |x: i32, y: i32| -> f32 {
            BYTE_TO_F32[self.pixels[y as usize * self.width as usize + x as usize] as usize]
        };
        let top = at(tap.x0, tap.y0) * (1.0 - tap.tx) + at(tap.x1, tap.y0) * tap.tx;
        let bottom = at(tap.x0, tap.y1) * (1.0 - tap.tx) + at(tap.x1, tap.y1) * tap.tx;
        top * (1.0 - tap.ty) + bottom * tap.ty
    }

    pub fn sample_color(
        &self,
        uv: Vec2f,
        tile_enabled: bool,
        tile_method: TextureTileMethod,
    ) -> Vec3f {
        if !self.has_color() {
            return [0.0; 3];
        }
        let Some(tap) = self.texel_tap(uv, tile_enabled, tile_method) else {
            return [0.0; 3];
        };
        let at = |x: i32, y: i32| -> Vec3f {
            let i = (y as usize * self.width as usize + x as usize) * 3;
            [
                BYTE_TO_F32[self.rgb[i] as usize],
                BYTE_TO_F32[self.rgb[i + 1] as usize],
                BYTE_TO_F32[self.rgb[i + 2] as usize],
            ]
        };
        let top = add(
            scale(at(tap.x0, tap.y0), 1.0 - tap.tx),
            scale(at(tap.x1, tap.y0), tap.tx),
        );
        let bottom = add(
            scale(at(tap.x0, tap.y1), 1.0 - tap.tx),
            scale(at(tap.x1, tap.y1), tap.tx),
        );
        add(scale(top, 1.0 - tap.ty), scale(bottom, tap.ty))
    }
}

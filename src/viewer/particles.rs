use std::collections::HashMap;
use std::f32::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const TEX_SIZE: usize = 128;

/// Built-in sculpted procedural particle textures keyed by Hanabi texture slot name.
#[derive(Resource)]
pub struct ParticleTextures
{
    builtins: HashMap<&'static str, Handle<Image>>,
    fallback: Handle<Image>,
}

impl ParticleTextures
{
    pub fn build(images: &mut Assets<Image>) -> Self
    {
        let mut builtins = HashMap::new();
        let generators: [(&'static str, fn(f32, f32) -> [f32; 4]); 9] = [
            ("soft_glow", sample_soft_glow),
            ("smoke_puff", sample_smoke_puff),
            ("magic_wisp", sample_magic_wisp),
            ("bubble", sample_bubble),
            ("streak", sample_streak),
            ("star_flare", sample_star_flare),
            ("flame_wisp", sample_flame_wisp),
            ("snowflake", sample_snowflake),
            ("ring_halo", sample_ring_halo),
        ];

        for (name, sample_fn) in generators {
            let handle = images.add(rasterize_sprite(sample_fn));
            builtins.insert(name, handle);
        }

        let fallback = builtins["soft_glow"].clone();
        Self { builtins, fallback }
    }

    /// Resolve a Hanabi `TextureSlot::name` to a built-in sculpted sprite or asset path.
    pub fn resolve(&self, slot_name: &str, asset_server: &AssetServer) -> Handle<Image>
    {
        if let Some(handle) = self.builtins.get(slot_name) {
            return handle.clone();
        }
        if slot_name.contains('.') || slot_name.contains('/') {
            return asset_server.load(slot_name.to_string());
        }
        self.fallback.clone()
    }
}

fn rasterize_sprite(sample: fn(f32, f32) -> [f32; 4]) -> Image
{
    let mut data = Vec::with_capacity(TEX_SIZE * TEX_SIZE * 4);
    for py in 0..TEX_SIZE {
        let v = (py as f32 + 0.5) / TEX_SIZE as f32;
        let y = v * 2.0 - 1.0;
        for px in 0..TEX_SIZE {
            let u = (px as f32 + 0.5) / TEX_SIZE as f32;
            let x = u * 2.0 - 1.0;
            let [r, g, b, a] = sample(x, y);
            data.push((r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            data.push((g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            data.push((b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            data.push((a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }

    let mut image = Image::new(
        Extent3d {
            width:                 TEX_SIZE as u32,
            height:                TEX_SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32
{
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash2(ix: i32, iy: i32) -> f32
{
    let mut n = ix
        .wrapping_mul(374_761_393)
        .wrapping_add(iy.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let u = (n ^ (n >> 16)) as u32;
    (u & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn value_noise(x: f32, y: f32) -> f32
{
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2(ix, iy);
    let b = hash2(ix + 1, iy);
    let c = hash2(ix, iy + 1);
    let d = hash2(ix + 1, iy + 1);
    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

fn fbm(mut x: f32, mut y: f32, octaves: usize) -> f32
{
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    for _ in 0..octaves {
        sum += value_noise(x, y) * amp;
        norm += amp;
        let nx = x * 1.62 - y * 1.18 + 11.7;
        let ny = x * 1.18 + y * 1.62 + 7.3;
        x = nx;
        y = ny;
        amp *= 0.5;
    }
    sum / norm
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32
{
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32
{
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-6 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (pax - bax * h).hypot(pay - bay * h)
}

/// Soft feathered glowing energy orb.
fn sample_soft_glow(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    let core = (-r * r * 11.0).exp();
    let halo = smoothstep(0.96, 0.0, r).powf(2.2) * 0.78;
    let alpha = (core * 0.95 + halo).clamp(0.0, 1.0) * smoothstep(1.0, 0.86, r);
    let shade = (0.78 + 0.22 * core).clamp(0.0, 1.0);
    [shade, shade, shade, alpha]
}

fn smoke_puff_sdf(x: f32, y: f32) -> f32
{
    const LOBES: [(f32, f32, f32); 7] = [
        (0.00, 0.02, 0.44),
        (-0.08, -0.32, 0.34),
        (0.28, -0.22, 0.32),
        (-0.33, -0.10, 0.30),
        (0.32, 0.18, 0.31),
        (-0.26, 0.26, 0.30),
        (0.05, 0.33, 0.29),
    ];

    let mut d = 10.0_f32;
    for &(cx, cy, rad) in &LOBES {
        let ld = (x - cx).hypot(y - cy) - rad;
        d = smin(d, ld, 0.16);
    }
    let detail = fbm(x * 3.1 + 4.2, y * 3.1 - 1.9, 4) - 0.5;
    d + detail * 0.16
}

/// Sculpted volumetric multi-lobe cloud puff with 3D directional lighting.
fn sample_smoke_puff(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    let d = smoke_puff_sdf(x, y);
    let alpha = smoothstep(0.08, -0.14, d) * smoothstep(0.98, 0.82, r);
    if alpha <= 0.001 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let eps = 0.03;
    let gx = (smoke_puff_sdf(x + eps, y) - smoke_puff_sdf(x - eps, y)) / (2.0 * eps);
    let gy = (smoke_puff_sdf(x, y + eps) - smoke_puff_sdf(x, y - eps)) / (2.0 * eps);
    let height = (-d).max(0.0).min(0.65);
    let nz = (0.35 + height * 1.4).max(0.2);
    let inv_len = 1.0 / (gx * gx + gy * gy + nz * nz).sqrt();
    let nx = gx * inv_len;
    let ny = gy * inv_len;
    let nz = nz * inv_len;

    // Key light from upper-left front (-x, -y, +z) for puffy 3D volume.
    let ndl = (nx * -0.48 + ny * -0.56 + nz * 0.68).max(0.0);
    let billow = fbm(x * 4.5 + 1.1, y * 4.5 + 6.4, 3);
    let rim = (1.0 - nz).powf(2.0) * 0.18;
    let shade = (0.42 + 0.54 * ndl + 0.14 * (billow - 0.5) + rim).clamp(0.32, 1.0);
    [shade, shade, shade, alpha]
}

/// Swirled ethereal magic energy cloud with luminous core and organic tendrils.
fn sample_magic_wisp(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    if r >= 0.99 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let theta = y.atan2(x);
    let twist = theta + 2.5 * (1.0 - r).max(0.0);
    let sx = twist.cos() * r * 2.8;
    let sy = twist.sin() * r * 2.8;

    let warp_x = fbm(sx + 2.1, sy - 1.3, 3) - 0.5;
    let warp_y = fbm(sx - 3.7, sy + 4.9, 3) - 0.5;
    let swirl = fbm(sx + warp_x * 1.8, sy + warp_y * 1.8, 4);

    let tendrils = (0.5 + 0.5 * (twist * 3.0 + swirl * 5.2).sin()).powf(1.3);
    let mask = smoothstep(0.95, 0.12, r);
    let core = (-r * r * 7.5).exp();
    let body = mask * (0.28 * swirl + 0.72 * swirl * tendrils);
    let alpha = (core * 0.92 + body * 1.25).clamp(0.0, 1.0) * smoothstep(0.98, 0.78, r);
    let lum = (0.68 + 0.32 * core + 0.18 * tendrils).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Glossy translucent bubble with Fresnel rim and curved specular highlight.
fn sample_bubble(x: f32, y: f32) -> [f32; 4]
{
    let radius = 0.84;
    let r = x.hypot(y);
    let edge = smoothstep(radius + 0.04, radius - 0.03, r);
    if edge <= 0.001 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let rn = (r / radius).min(1.0);
    let z = (1.0 - rn * rn).max(0.0).sqrt();
    let fresnel = (1.0 - z).powf(2.1);

    // Curved upper-left specular arc + secondary glint dot.
    let dx = x + 0.28;
    let dy = y + 0.30;
    let rot_u = (dx + dy) * 0.7071;
    let rot_v = (dx - dy) * 0.7071;
    let spec_arc = (-(rot_u * rot_u * 42.0 + rot_v * rot_v * 11.0)).exp();
    let spec_dot = (-((x + 0.06).powi(2) * 95.0 + (y + 0.50).powi(2) * 95.0)).exp();
    let bounce = (-((x - 0.28).powi(2) * 9.0 + (y - 0.30).powi(2) * 9.0)).exp() * 0.28;

    let body_alpha = 0.22 + 0.74 * fresnel;
    let alpha =
        edge * (body_alpha + spec_arc * 0.85 + spec_dot * 0.75 + bounce * 0.3).clamp(0.0, 1.0);
    let lum = (0.62 + 0.30 * fresnel + 0.95 * spec_arc + 0.85 * spec_dot + bounce).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Tapered luminous lance/comet streak aligned along +X for AlongVelocity particles.
fn sample_streak(x: f32, y: f32) -> [f32; 4]
{
    // Peak head near x = +0.68, sharp tip at +0.97, sleek feathered tail to -0.96.
    let along = if x > 0.68 {
        smoothstep(0.98, 0.68, x).powf(0.75)
    } else {
        smoothstep(-0.97, 0.68, x).powf(1.15)
    };
    if along <= 0.001 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let half_w = 0.05 + 0.30 * along.powf(0.65);
    let dy = y.abs() / half_w;
    let core = (-dy * dy * 4.6).exp();
    let halo = (-dy * dy * 1.25).exp() * 0.42;
    let head_glint = (-((x - 0.66).powi(2) * 16.0 + y * y * 22.0)).exp();

    let alpha = ((core * 0.90 + halo) * along + head_glint * 0.55).clamp(0.0, 1.0)
        * smoothstep(1.0, 0.86, y.abs());
    let lum = (0.72 + 0.28 * core + 0.25 * head_glint).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Crisp 4+4-ray sparkle starburst with blazing diamond core.
fn sample_star_flare(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    let border = smoothstep(0.99, 0.88, r);
    if border <= 0.001 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let ray_h = (-y.abs() * 17.0).exp() * smoothstep(0.98, 0.0, x.abs()).powf(1.3);
    let ray_v = (-x.abs() * 17.0).exp() * smoothstep(0.98, 0.0, y.abs()).powf(1.3);

    let rx = (x + y) * 0.7071;
    let ry = (x - y) * 0.7071;
    let diag1 = (-ry.abs() * 21.0).exp() * smoothstep(0.62, 0.0, rx.abs()).powf(1.65);
    let diag2 = (-rx.abs() * 21.0).exp() * smoothstep(0.62, 0.0, ry.abs()).powf(1.65);

    let core = (-r * r * 24.0).exp() * 1.15 + (-r * r * 5.2).exp() * 0.28;
    let intensity = core + (ray_h + ray_v) * 1.05 + (diag1 + diag2) * 0.56;
    let alpha = (intensity * border).clamp(0.0, 1.0);
    let lum = (0.75 + 0.25 * intensity.min(1.0)).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Organic rising teardrop flame tongue with fBM edge turbulence.
fn sample_flame_wisp(x: f32, y: f32) -> [f32; 4]
{
    // y = -1 is top tip, y = +1 is rounded hot base.
    let tip_factor = smoothstep(0.55, -0.88, y);
    let turb = fbm(x * 3.6 + 2.3, y * 3.6 - 5.1, 4) - 0.5;
    let sway = 0.11 * ((y + 0.3) * 4.4).sin() * tip_factor + turb * 0.24;
    let wx = x + sway;

    // Vertical envelope from y = -0.88 (tip) to y = +0.78 (base).
    let t = ((0.78 - y) / 1.66).clamp(0.0, 1.0);
    let half_w = 0.62 * t.powf(0.45) * (1.0 - t).powf(0.85) * 1.75;
    let v_mask = smoothstep(0.84, 0.58, y) * smoothstep(-0.92, -0.68, y);
    if half_w <= 0.005 || v_mask <= 0.001 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let nx = wx.abs() / half_w;
    let body = smoothstep(1.08, 0.22, nx) * v_mask;
    let core = (-((wx * 2.1).powi(2) + ((y - 0.18) * 2.0).powi(2))).exp();
    let alpha = (body * (0.78 + 0.35 * turb) + core * 0.55).clamp(0.0, 1.0)
        * smoothstep(0.98, 0.84, x.hypot(y));
    let lum = (0.64 + 0.36 * core + 0.16 * (1.0 - tip_factor)).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Intricate 6-fold symmetric crystalline snowflake with dendritic side branches.
fn sample_snowflake(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    if r >= 0.98 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    // Fold into a single 60-degree wedge symmetric around the +X spoke.
    let sector = PI / 3.0;
    let theta = (y.atan2(x) + PI).rem_euclid(sector) - sector * 0.5;
    let px = r * theta.cos();
    let py = (r * theta.sin()).abs();

    // Main spoke + two 60-degree dendritic branches + inner hexagonal core plate.
    let d_spine = segment_dist(px, py, 0.0, 0.0, 0.82, 0.0) - (0.044 - 0.018 * px);
    let c60 = 0.5_f32;
    let s60 = 0.866_025_4_f32;
    let d_b1 = segment_dist(px, py, 0.34, 0.0, 0.34 + 0.28 * c60, 0.28 * s60) - 0.026;
    let d_b2 = segment_dist(px, py, 0.58, 0.0, 0.58 + 0.20 * c60, 0.20 * s60) - 0.022;
    let d_hex = (px - 0.18).max(py - 0.18 * 0.577_35);
    let d_tip = (px - 0.78).abs() + py * 1.4 - 0.08;

    let d = d_spine.min(d_b1).min(d_b2).min(d_hex).min(d_tip);
    let crystal = smoothstep(0.032, -0.008, d);
    let frost_glow = (-d.max(0.0) * 14.0).exp() * 0.32 + (-r * r * 6.0).exp() * 0.20;
    let alpha = (crystal + frost_glow).clamp(0.0, 1.0) * smoothstep(0.98, 0.85, r);
    let lum = (0.76 + 0.24 * crystal).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

/// Glowing concentric energy ring with subtle azimuthal shimmer.
fn sample_ring_halo(x: f32, y: f32) -> [f32; 4]
{
    let r = x.hypot(y);
    let theta = y.atan2(x);
    let shimmer = 0.88 + 0.12 * (theta * 6.0).sin();
    let dr = (r - 0.66).abs();
    let ring = (-dr * dr * 75.0).exp() * shimmer;
    let wide = (-dr * dr * 16.0).exp() * 0.36;
    let inner_mist = smoothstep(0.68, 0.0, r).powf(2.0) * 0.16;
    let alpha = (ring + wide + inner_mist).clamp(0.0, 1.0) * smoothstep(0.98, 0.86, r);
    let lum = (0.74 + 0.26 * ring).clamp(0.0, 1.0);
    [lum, lum, lum, alpha]
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn builtin_sprites_have_transparent_corners_and_bright_core()
    {
        let generators: [(&str, fn(f32, f32) -> [f32; 4]); 9] = [
            ("soft_glow", sample_soft_glow),
            ("smoke_puff", sample_smoke_puff),
            ("magic_wisp", sample_magic_wisp),
            ("bubble", sample_bubble),
            ("streak", sample_streak),
            ("star_flare", sample_star_flare),
            ("flame_wisp", sample_flame_wisp),
            ("snowflake", sample_snowflake),
            ("ring_halo", sample_ring_halo),
        ];

        let mut tiles = Vec::new();
        for (name, sample_fn) in generators {
            let img = rasterize_sprite(sample_fn);
            let data = img.data.as_ref().expect("sprite pixels");
            assert_eq!(data.len(), TEX_SIZE * TEX_SIZE * 4);

            for (cx, cy) in [
                (0, 0),
                (TEX_SIZE - 1, 0),
                (0, TEX_SIZE - 1),
                (TEX_SIZE - 1, TEX_SIZE - 1),
            ] {
                let a = data[(cy * TEX_SIZE + cx) * 4 + 3];
                assert_eq!(
                    a, 0,
                    "sprite '{}' must have transparent corner ({},{})",
                    name, cx, cy
                );
            }

            let max_alpha = data.chunks_exact(4).map(|px| px[3]).max().unwrap_or(0);
            assert!(
                max_alpha >= 200,
                "sprite '{}' peak alpha too dim: {}",
                name,
                max_alpha
            );
            tiles.push(data.clone());
        }

        if let Ok(out_path) = std::env::var("DRAKKAR_DUMP_SPRITES") {
            use std::io::Write;
            let cols = 3;
            let rows = 3;
            let w = cols * TEX_SIZE;
            let h = rows * TEX_SIZE;
            let mut rgb = vec![0u8; w * h * 3];
            for (idx, tile) in tiles.iter().enumerate() {
                let gx = idx % cols;
                let gy = idx / cols;
                for y in 0..TEX_SIZE {
                    for x in 0..TEX_SIZE {
                        let si = (y * TEX_SIZE + x) * 4;
                        let a = tile[si + 3] as f32 / 255.0;
                        let checker = if ((x / 8) + (y / 8)) % 2 == 0 {
                            18.0
                        } else {
                            28.0
                        };
                        let di = ((gy * TEX_SIZE + y) * w + (gx * TEX_SIZE + x)) * 3;
                        for c in 0..3 {
                            let fg = tile[si + c] as f32;
                            rgb[di + c] = (fg * a + checker * (1.0 - a)).clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            let mut file = std::fs::File::create(&out_path).expect("create sprite sheet");
            write!(file, "P6\n{} {}\n255\n", w, h).expect("write ppm header");
            file.write_all(&rgb).expect("write ppm data");
        }
    }
}

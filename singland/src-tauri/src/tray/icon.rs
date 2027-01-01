#[allow(unused_imports)]
use super::*;

use std::f32::consts::TAU;
use std::sync::OnceLock;

pub(super) const BUSY_FRAME_COUNT: usize = 6;
pub(super) const BUSY_FRAME_INTERVAL_MS: u64 = 260;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum TrayIconState {
    #[default]
    Stopped,
    Running,
    Busy,
}

impl TrayIconState {
    pub(super) fn from_core_status(status: &str) -> Self {
        match status {
            "running" => Self::Running,
            "starting" | "installing" | "restarting" | "stopping" => Self::Busy,
            _ => Self::Stopped,
        }
    }
}

struct CachedRgba {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl CachedRgba {
    fn to_image(&self) -> Image<'static> {
        Image::new_owned(self.rgba.clone(), self.width, self.height)
    }
}

struct BaseIcon {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

static BASE_ICON: OnceLock<BaseIcon> = OnceLock::new();
static STOPPED_ICON: OnceLock<CachedRgba> = OnceLock::new();
static RUNNING_ICON: OnceLock<CachedRgba> = OnceLock::new();
static BUSY_ICONS: OnceLock<Vec<CachedRgba>> = OnceLock::new();

fn base_icon() -> &'static BaseIcon {
    BASE_ICON.get_or_init(|| {
        let base = Image::from_bytes(include_bytes!("../../../icons/logo-32.png"))
            .expect("embedded logo-32.png must be valid PNG");
        BaseIcon {
            width: base.width(),
            height: base.height(),
            rgba: base.rgba().to_vec(),
        }
    })
}

pub(super) fn tray_icon_for_state(state: TrayIconState, busy_frame: usize) -> Image<'static> {
    match state {
        TrayIconState::Stopped => STOPPED_ICON
            .get_or_init(|| {
                let base = base_icon();
                CachedRgba {
                    width: base.width,
                    height: base.height,
                    rgba: render_stopped_icon(&base.rgba, base.width, base.height),
                }
            })
            .to_image(),
        TrayIconState::Running => RUNNING_ICON
            .get_or_init(|| {
                let base = base_icon();
                CachedRgba {
                    width: base.width,
                    height: base.height,
                    rgba: render_running_icon(&base.rgba, base.width, base.height),
                }
            })
            .to_image(),
        TrayIconState::Busy => {
            let frames = BUSY_ICONS.get_or_init(|| {
                let base = base_icon();
                (0..BUSY_FRAME_COUNT)
                    .map(|frame_idx| CachedRgba {
                        width: base.width,
                        height: base.height,
                        rgba: render_busy_frame(&base.rgba, base.width, base.height, frame_idx),
                    })
                    .collect()
            });
            let idx = busy_frame % frames.len();
            frames[idx].to_image()
        }
    }
}

fn clamp_u8(val: f32) -> u8 {
    val.round().clamp(0.0, 255.0) as u8
}

/// Standard Porter-Duff `source over` blend of `(sr, sg, sb, sa)` onto `dst` pixel.
fn blend_over(dst: &mut [u8], sr: f32, sg: f32, sb: f32, sa: f32) {
    let sa = sa.clamp(0.0, 1.0);
    if sa <= 0.001 {
        return;
    }
    let da = f32::from(dst[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.001 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    let dr = f32::from(dst[0]);
    let dg = f32::from(dst[1]);
    let db = f32::from(dst[2]);
    let r = (sr * sa + dr * da * (1.0 - sa)) / out_a;
    let g = (sg * sa + dg * da * (1.0 - sa)) / out_a;
    let b = (sb * sa + db * da * (1.0 - sa)) / out_a;
    dst[0] = clamp_u8(r);
    dst[1] = clamp_u8(g);
    dst[2] = clamp_u8(b);
    dst[3] = clamp_u8(out_a * 255.0);
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn draw_corner_badge(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    dot_rgb: (f32, f32, f32),
    highlight_rgb: Option<(f32, f32, f32)>,
    dot_alpha: f32,
) {
    let w = width as f32;
    let h = height as f32;
    let cx = w * 0.78;
    let cy = h * 0.78;
    let dot_r = w * 0.135;
    let ring_r = dot_r + (w * 0.055);
    let hl_cx = cx - dot_r * 0.30;
    let hl_cy = cy - dot_r * 0.30;
    let hl_r = dot_r * 0.48;

    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dist = (px - cx).hypot(py - cy);
            if dist > ring_r + 1.2 {
                continue;
            }
            let offset = ((y * width + x) * 4) as usize;
            let pixel = &mut rgba[offset..offset + 4];

            // Soft dark contrast cutout ring around the corner badge for clarity on light & dark taskbars.
            let ring_cov = 1.0 - smoothstep(ring_r - 0.8, ring_r + 0.8, dist);
            if ring_cov > 0.0 {
                blend_over(pixel, 17.0, 24.0, 39.0, ring_cov * 0.82 * dot_alpha);
            }

            // Main colored status dot.
            let dot_cov = 1.0 - smoothstep(dot_r - 0.7, dot_r + 0.7, dist);
            if dot_cov > 0.0 {
                blend_over(pixel, dot_rgb.0, dot_rgb.1, dot_rgb.2, dot_cov * dot_alpha);
                if let Some((hr, hg, hb)) = highlight_rgb {
                    let hl_dist = (px - hl_cx).hypot(py - hl_cy);
                    let hl_cov = (1.0 - smoothstep(0.0, hl_r, hl_dist)) * dot_cov;
                    if hl_cov > 0.0 {
                        blend_over(pixel, hr, hg, hb, hl_cov * 0.55 * dot_alpha);
                    }
                }
            }
        }
    }
}

fn render_stopped_icon(base: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = base.to_vec();
    // Gently desaturate and soften the resting icon so stopped vs running is instantly clear.
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = f32::from(px[0]);
        let g = f32::from(px[1]);
        let b = f32::from(px[2]);
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        px[0] = clamp_u8(r * 0.58 + luma * 0.42);
        px[1] = clamp_u8(g * 0.58 + luma * 0.42);
        px[2] = clamp_u8(b * 0.58 + luma * 0.42);
        px[3] = clamp_u8(f32::from(px[3]) * 0.86);
    }
    draw_corner_badge(&mut out, width, height, (148.0, 163.0, 184.0), None, 0.92);
    out
}

fn render_running_icon(base: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = base.to_vec();
    draw_corner_badge(
        &mut out,
        width,
        height,
        (34.0, 197.0, 94.0),
        Some((187.0, 247.0, 208.0)),
        1.0,
    );
    out
}

fn render_busy_frame(base: &[u8], width: u32, height: u32, frame_idx: usize) -> Vec<u8> {
    let mut out = base.to_vec();
    let phase = (frame_idx as f32 / BUSY_FRAME_COUNT as f32) * TAU;
    let pulse = 0.55 + 0.45 * (phase.sin() * 0.5 + 0.5);
    draw_corner_badge(
        &mut out,
        width,
        height,
        (59.0, 130.0, 246.0),
        Some((191.0, 219.0, 254.0)),
        pulse,
    );
    out
}

//! The repository's social preview: the logo and tagline beside the main
//! screenshot, at the 1280×640 GitHub asks for.

use std::path::Path;

use anyhow::{anyhow, Context, Result};
use fontdue::{Font, FontSettings};
use image::imageops::{self, FilterType};
use image::RgbaImage;

use crate::ansi::Rgb;
use crate::render::{blend, fill, rgba, rounded_coverage, PAGE};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 640;
/// GitHub may crop the edges, so text keeps clear of them.
const LEFT: u32 = 72;

const BRAND: Rgb = Rgb(0xf0, 0x19, 0x3d);
const WHITE: Rgb = Rgb(0xf7, 0xf7, 0xf7);
const TEXT: Rgb = Rgb(0xcc, 0xcc, 0xcc);
const MUTED: Rgb = Rgb(0x85, 0x85, 0x85);

/// The layers of `website/public/logo.svg`, in its 64×64 box.
const LOGO: [(Rgb, &[(f32, f32)]); 3] = [
    (Rgb(0xff, 0x5a, 0x72), &[(20., 8.), (58., 8.), (46., 20.), (25., 20.), (22., 23.), (5., 23.)]),
    (
        Rgb(0xf0, 0x19, 0x3d),
        &[(5., 23.), (22., 23.), (25., 26.), (44., 26.), (59., 41.), (42., 41.), (39., 38.), (20., 38.)],
    ),
    (Rgb(0xb0, 0x10, 0x30), &[(59., 41.), (44., 56.), (6., 56.), (18., 44.), (39., 44.), (42., 41.)]),
];

pub fn draw(root: &Path) -> Result<()> {
    let font = |name: &str| -> Result<Font> {
        let path = root.join("target/fonts").join(name);
        let bytes = std::fs::read(&path)
            .with_context(|| format!("reading {} (run `make fonts` to download it)", path.display()))?;
        Font::from_bytes(bytes, FontSettings::default()).map_err(|e| anyhow!("{name}: {e}"))
    };
    let regular = font("JetBrainsMonoNerdFontMono-Regular.ttf")?;
    let bold = font("JetBrainsMonoNerdFontMono-Bold.ttf")?;
    let shot = root.join("website/public/media/main.png");
    let shot = image::open(&shot).with_context(|| format!("opening {}", shot.display()))?.into_rgba8();

    let mut img = RgbaImage::from_pixel(WIDTH, HEIGHT, rgba(PAGE));
    glow(&mut img, (WIDTH as f32 * 0.78, HEIGHT as f32 * 0.45), 620.0);
    screenshot(&mut img, &shot, (570, 92), 0.8);

    logo(&mut img, LEFT - 8, 128, 112);
    text(&mut img, &bold, "strata", (LEFT, 330), 76.0, WHITE);
    fill(&mut img, LEFT, 354, 56, 4, BRAND);
    text(&mut img, &regular, "A fast, extensible", (LEFT, 406), 28.0, TEXT);
    text(&mut img, &regular, "terminal file explorer", (LEFT, 444), 28.0, TEXT);
    text(&mut img, &regular, "Rust · Linux, macOS, Windows", (LEFT, 508), 20.0, MUTED);

    let out = root.join(".github/social-preview.png");
    // GitHub refuses pictures over 1 MB; without alpha this is far below.
    image::DynamicImage::ImageRgba8(img).into_rgb8().save(&out)?;
    println!("wrote {}", out.display());
    Ok(())
}

/// A soft light in the brand colour behind the screenshot.
fn glow(img: &mut RgbaImage, (cx, cy): (f32, f32), radius: f32) {
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / radius;
            if d < 1.0 {
                blend(img, x, y, BRAND, 0.22 * (1.0 - d).powi(2));
            }
        }
    }
}

/// The screenshot at `scale`, running off the right and bottom edges.
fn screenshot(img: &mut RgbaImage, shot: &RgbaImage, (left, top): (u32, u32), scale: f32) {
    let (w, h) = ((shot.width() as f32 * scale) as u32, (shot.height() as f32 * scale) as u32);
    let shot = imageops::resize(shot, w, h, FilterType::Lanczos3);
    for y in 0..h.min(HEIGHT - top) {
        for x in 0..w.min(WIDTH - left) {
            let p = shot.get_pixel(x, y).0;
            blend(img, left + x, top + y, Rgb(p[0], p[1], p[2]), rounded_coverage(x, y, 0, 0, w, h, 12.0 * scale));
        }
    }
}

fn logo(img: &mut RgbaImage, left: u32, top: u32, size: u32) {
    const SAMPLES: u32 = 4;
    let unit = 64.0 / (size * SAMPLES) as f32;
    for (color, points) in LOGO {
        for y in 0..size {
            for x in 0..size {
                let hits = (0..SAMPLES * SAMPLES)
                    .filter(|s| {
                        let sx = (x * SAMPLES + s % SAMPLES) as f32 + 0.5;
                        let sy = (y * SAMPLES + s / SAMPLES) as f32 + 0.5;
                        contains(points, sx * unit, sy * unit)
                    })
                    .count();
                blend(img, left + x, top + y, color, hits as f32 / (SAMPLES * SAMPLES) as f32);
            }
        }
    }
}

/// Whether the polygon holds the point (even-odd rule).
fn contains(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    let next = points.iter().cycle().skip(1);
    let crossings = points
        .iter()
        .zip(next)
        .filter(|((x1, y1), (x2, y2))| (*y1 > y) != (*y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1);
    crossings.count() % 2 == 1
}

/// Draws `line` with its baseline at `baseline`.
fn text(img: &mut RgbaImage, font: &Font, line: &str, (left, baseline): (u32, u32), px: f32, color: Rgb) {
    let mut pen = left as f32;
    for ch in line.chars() {
        let (m, bitmap) = font.rasterize(ch, px);
        let (gx, gy) = (pen.round() as i32 + m.xmin, baseline as i32 - m.height as i32 - m.ymin);
        for (i, a) in bitmap.iter().enumerate() {
            let (x, y) = (gx + (i % m.width) as i32, gy + (i / m.width) as i32);
            if *a > 0 && x >= 0 && y >= 0 {
                blend(img, x as u32, y as u32, color, *a as f32 / 255.0);
            }
        }
        pen += m.advance_width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_inside_or_outside_a_polygon() {
        let square = [(0., 0.), (4., 0.), (4., 4.), (0., 4.)];
        assert!(contains(&square, 2., 2.));
        assert!(!contains(&square, 5., 2.) && !contains(&square, 2., -1.));
    }
}

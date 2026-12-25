use crate::core::paths;
use image::imageops::FilterType;
use image::{ImageFormat, Rgba, Rgba32FImage, RgbaImage};
use md5::{Digest, Md5};
use std::fs;
use std::path::{Path, PathBuf};

pub fn sized_icon_path(src: &Path, px: u32) -> PathBuf {
    let raw_stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("icon");
    let mut stem: String = raw_stem
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if stem.chars().count() > 40 {
        stem = stem.chars().take(40).collect();
    }

    let key = src.to_string_lossy().to_lowercase();
    let hash_hex = hex::encode(Md5::digest(key.as_bytes()));
    let hash8 = &hash_hex[..8];

    paths::icon_dir()
        .join("sized")
        .join(format!("{stem}_{hash8}_{px}.png"))
}

pub fn resample_rgba(src: &RgbaImage, px: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    if px == 0 || sw == 0 || sh == 0 {
        return RgbaImage::new(px.max(1), px.max(1));
    }

    let mut premul = Rgba32FImage::new(sw, sh);
    for (x, y, p) in src.enumerate_pixels() {
        let a = p[3] as f32 / 255.0;
        let r = (p[0] as f32 / 255.0) * a;
        let g = (p[1] as f32 / 255.0) * a;
        let b = (p[2] as f32 / 255.0) * a;
        premul.put_pixel(x, y, Rgba([r, g, b, a]));
    }

    let resized_f32 = if sw == sh {
        image::imageops::resize(&premul, px, px, FilterType::Lanczos3)
    } else {
        let scale = (px as f32 / sw as f32).min(px as f32 / sh as f32);
        let nw = (sw as f32 * scale).round().max(1.0).min(px as f32) as u32;
        let nh = (sh as f32 * scale).round().max(1.0).min(px as f32) as u32;
        let fitted = image::imageops::resize(&premul, nw, nh, FilterType::Lanczos3);
        let mut canvas = Rgba32FImage::new(px, px);
        let ox = (px - nw) / 2;
        let oy = (px - nh) / 2;
        for (x, y, p) in fitted.enumerate_pixels() {
            canvas.put_pixel(ox + x, oy + y, *p);
        }
        canvas
    };

    let mut out = RgbaImage::new(px, px);
    for (x, y, p) in resized_f32.enumerate_pixels() {
        let a = p[3].clamp(0.0, 1.0);
        let (r, g, b) = if a > 1e-4 {
            (
                (p[0] / a).clamp(0.0, 1.0),
                (p[1] / a).clamp(0.0, 1.0),
                (p[2] / a).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        out.put_pixel(
            x,
            y,
            Rgba([
                (r * 255.0).round() as u8,
                (g * 255.0).round() as u8,
                (b * 255.0).round() as u8,
                (a * 255.0).round() as u8,
            ]),
        );
    }
    out
}

pub fn ensure_sized_icon(src: &Path, px: u32) -> Option<PathBuf> {
    if px == 0 || !src.is_file() {
        return None;
    }

    let src_meta = fs::metadata(src).ok()?;
    let dst = sized_icon_path(src, px);
    if let Ok(dst_meta) = fs::metadata(&dst)
        && dst_meta.len() > 0
        && let (Ok(src_mtime), Ok(dst_mtime)) = (src_meta.modified(), dst_meta.modified())
        && dst_mtime >= src_mtime
    {
        return Some(dst);
    }

    let parent = dst.parent()?;
    fs::create_dir_all(parent).ok()?;

    let img = image::open(src).ok()?.to_rgba8();
    let resampled = resample_rgba(&img, px);
    resampled.save_with_format(&dst, ImageFormat::Png).ok()?;
    Some(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_circle_cleanly_without_dark_halo() {
        let mut src = RgbaImage::from_pixel(256, 256, Rgba([0, 0, 0, 0]));
        let cx = 128.0_f32;
        let cy = 128.0_f32;
        let radius_sq = 110.0_f32 * 110.0_f32;
        for y in 0..256 {
            for x in 0..256 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= radius_sq {
                    src.put_pixel(x, y, Rgba([255, 0, 0, 255]));
                }
            }
        }

        let tmp = std::env::temp_dir().join(format!(
            "icon_resample_test_{}.png",
            uuid::Uuid::new_v4().simple()
        ));
        src.save_with_format(&tmp, ImageFormat::Png).unwrap();
        let loaded = image::open(&tmp).unwrap().to_rgba8();
        let _ = fs::remove_file(&tmp);

        let out = resample_rgba(&loaded, 92);
        assert_eq!(out.dimensions(), (92, 92));

        let center = out.get_pixel(46, 46);
        assert!(center[0] > 240 && center[3] > 250, "center={center:?}");

        let corner = out.get_pixel(0, 0);
        assert_eq!(corner[3], 0, "corner={corner:?}");

        for (_, _, p) in out.enumerate_pixels() {
            if p[3] > 0 {
                assert!(p[0] >= 200, "dark halo pixel detected: {p:?}");
            }
        }
    }
}

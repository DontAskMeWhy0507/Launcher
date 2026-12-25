use crate::core::paths;
use crate::platform::lnk_parser;
use image::{ImageFormat, RgbaImage};
use md5::{Digest, Md5};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[cfg(windows)]
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, SIZE};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP,
};
#[cfg(windows)]
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
#[cfg(windows)]
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
#[cfg(windows)]
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SHFILEINFOW,
    SHGFI_SYSICONINDEX, SHGetFileInfoW, SHGetImageList, SHIL_JUMBO, SIIGBF_BIGGERSIZEOK,
    SIIGBF_ICONONLY, SIIGBF_SCALEUP,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
#[cfg(windows)]
use windows::core::PCWSTR;

pub fn get_icon_path(file_path: &str) -> String {
    let trimmed = file_path.trim();
    if trimmed.is_empty() {
        return paths::default_icon_path().to_string_lossy().to_string();
    }

    let _ = paths::ensure_data_directories();
    let icon_dir = paths::icon_dir();

    let normalized_key = Path::new(trimmed)
        .canonicalize()
        .unwrap_or_else(|_| Path::new(trimmed).to_path_buf())
        .to_string_lossy()
        .to_lowercase();

    let last_write = fs::metadata(trimmed)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let hash_input = format!("{normalized_key}_{last_write}");
    let digest = Md5::digest(hash_input.as_bytes());
    let hash_hex = hex::encode(digest);

    let stem = Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");
    let mut safe_name: String = stem
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if safe_name.chars().count() > 24 {
        safe_name = safe_name.chars().take(24).collect();
    }

    let icon_path = icon_dir.join(format!("{safe_name}_{hash_hex}_v2.png"));
    if let Ok(meta) = fs::metadata(&icon_path)
        && meta.len() > 0
    {
        return icon_path.to_string_lossy().to_string();
    }

    #[cfg(windows)]
    {
        let init_hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let should_uninit = init_hr.is_ok() && init_hr != RPC_E_CHANGED_MODE;

        let ok = try_extract_all_tiers(trimmed, &icon_path);

        if should_uninit {
            unsafe { CoUninitialize() };
        }

        if ok && icon_path.exists() {
            return icon_path.to_string_lossy().to_string();
        }
    }

    paths::default_icon_path().to_string_lossy().to_string()
}

#[cfg(windows)]
fn try_extract_all_tiers(file_path: &str, output_path: &Path) -> bool {
    if try_extract_modern(file_path, output_path) {
        return true;
    }

    let target = lnk_parser::resolve_shortcut(file_path);
    if Path::new(&target.file_name).exists() && try_extract_modern(&target.file_name, output_path)
    {
        return true;
    }

    if try_extract_legacy(file_path, output_path) {
        return true;
    }

    if Path::new(&target.file_name).exists() && try_extract_legacy(&target.file_name, output_path)
    {
        return true;
    }

    false
}

#[cfg(windows)]
fn try_extract_modern(path: &str, output_path: &Path) -> bool {
    let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let factory: Result<IShellItemImageFactory, _> =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide_path.as_ptr()), None) };
    let Ok(factory) = factory else {
        return false;
    };

    let flags = SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY | SIIGBF_SCALEUP;
    let Ok(hbitmap) = (unsafe { factory.GetImage(SIZE { cx: 256, cy: 256 }, flags) }) else {
        return false;
    };
    if hbitmap.is_invalid() {
        return false;
    }

    let saved = save_hbitmap_to_png(hbitmap, output_path);
    unsafe {
        let _ = DeleteObject(hbitmap.into());
    }
    saved
}

#[cfg(windows)]
fn try_extract_legacy(path: &str, output_path: &Path) -> bool {
    let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut shinfo = SHFILEINFOW::default();
    let mut hicon = HICON::default();

    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide_path.as_ptr()),
            Default::default(),
            Some(&mut shinfo),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        )
    };
    if res != 0
        && let Ok(iml) = unsafe { SHGetImageList::<IImageList>(SHIL_JUMBO as i32) }
        && let Ok(icon) = unsafe { iml.GetIcon(shinfo.iIcon, ILD_TRANSPARENT.0) }
    {
        hicon = icon;
    }

    if hicon.is_invalid() {
        let mut large = HICON::default();
        let mut small = HICON::default();
        let count = unsafe {
            ExtractIconExW(
                PCWSTR(wide_path.as_ptr()),
                0,
                Some(&mut large),
                Some(&mut small),
                1,
            )
        };
        if !small.is_invalid() {
            unsafe {
                let _ = DestroyIcon(small);
            }
        }
        if count > 0 && !large.is_invalid() {
            hicon = large;
        }
    }

    if hicon.is_invalid() {
        return false;
    }

    let saved = save_hicon_to_png(hicon, output_path);
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    saved
}

#[cfg(windows)]
fn save_hicon_to_png(hicon: HICON, output_path: &Path) -> bool {
    let mut icon_info = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &mut icon_info) }.is_err() {
        return false;
    }

    let has_color = !icon_info.hbmColor.is_invalid();
    let target_bmp = if has_color {
        icon_info.hbmColor
    } else {
        icon_info.hbmMask
    };
    let mask_bmp = if has_color && !icon_info.hbmMask.is_invalid() {
        Some(icon_info.hbmMask)
    } else {
        None
    };

    let saved = if !target_bmp.is_invalid() {
        save_hbitmap_with_mask_to_png(target_bmp, mask_bmp, output_path)
    } else {
        false
    };

    if !icon_info.hbmColor.is_invalid() {
        unsafe {
            let _ = DeleteObject(icon_info.hbmColor.into());
        }
    }
    if !icon_info.hbmMask.is_invalid() {
        unsafe {
            let _ = DeleteObject(icon_info.hbmMask.into());
        }
    }
    saved
}

#[cfg(windows)]
fn read_bitmap_bgra(hbitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut bmp = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            hbitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        )
    };
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return None;
    }

    let width = bmp.bmWidth as u32;
    let height = bmp.bmHeight as u32;

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let hdc = unsafe { CreateCompatibleDC(None) };
    if hdc.is_invalid() {
        return None;
    }
    let scanlines = unsafe {
        GetDIBits(
            hdc,
            hbitmap,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        let _ = DeleteDC(hdc);
    }

    if scanlines == 0 {
        return None;
    }
    Some((width, height, pixels))
}

#[cfg(windows)]
fn save_hbitmap_to_png(hbitmap: HBITMAP, output_path: &Path) -> bool {
    save_hbitmap_with_mask_to_png(hbitmap, None, output_path)
}

#[cfg(windows)]
fn save_hbitmap_with_mask_to_png(
    hbitmap: HBITMAP,
    mask_bitmap: Option<HBITMAP>,
    output_path: &Path,
) -> bool {
    let Some((width, height, mut pixels)) = read_bitmap_bgra(hbitmap) else {
        return false;
    };

    let mut has_nonzero_alpha = false;
    for chunk in pixels.as_chunks_mut::<4>().0 {
        // BGRA -> RGBA
        chunk.swap(0, 2);
        if chunk[3] != 0 {
            has_nonzero_alpha = true;
        }
    }

    if !has_nonzero_alpha {
        let mask_pixels = mask_bitmap
            .and_then(read_bitmap_bgra)
            .filter(|(mw, mh, _)| *mw == width && *mh == height)
            .map(|(_, _, data)| data);

        if let Some(mask) = mask_pixels {
            for (idx, chunk) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let mask_r = mask[idx * 4 + 2];
                chunk[3] = if mask_r > 128 { 0 } else { 255 };
            }
        } else {
            for chunk in pixels.as_chunks_mut::<4>().0 {
                chunk[3] = 255;
            }
            strip_opaque_black_corner_bg(width, height, &mut pixels);
        }
    }

    let Some(img) = RgbaImage::from_raw(width, height, pixels) else {
        return false;
    };
    img.save_with_format(output_path, ImageFormat::Png).is_ok()
}

fn is_near_black_opaque(rgba: &[u8]) -> bool {
    rgba[0] <= 4 && rgba[1] <= 4 && rgba[2] <= 4 && rgba[3] >= 250
}

fn strip_opaque_black_corner_bg(width: u32, height: u32, pixels: &mut [u8]) {
    if width < 4 || height < 4 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
    if !corners
        .iter()
        .all(|&(x, y)| is_near_black_opaque(&pixels[(y * w + x) * 4..(y * w + x) * 4 + 4]))
    {
        return;
    }

    let mut visited = vec![false; w * h];
    let mut queue = VecDeque::new();
    for (cx, cy) in corners {
        let idx = cy * w + cx;
        if !visited[idx] {
            visited[idx] = true;
            queue.push_back((cx, cy));
        }
    }

    while let Some((x, y)) = queue.pop_front() {
        let off = (y * w + x) * 4;
        pixels[off + 3] = 0;

        let neighbors = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < w).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < h).then_some((x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let nidx = ny * w + nx;
            if !visited[nidx] && is_near_black_opaque(&pixels[nidx * 4..nidx * 4 + 4]) {
                visited[nidx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
}

pub fn has_opaque_black_corners(path: &Path) -> bool {
    let Ok(img) = image::open(path) else {
        return false;
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w < 4 || h < 4 {
        return false;
    }
    let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
    corners
        .iter()
        .all(|&(x, y)| is_near_black_opaque(&rgba.get_pixel(x, y).0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_opaque_black_corners_on_png() {
        let dir = std::env::temp_dir();
        let black_path = dir.join(format!("test_black_{}.png", uuid::Uuid::new_v4().simple()));
        let trans_path = dir.join(format!("test_trans_{}.png", uuid::Uuid::new_v4().simple()));
        let orange_path = dir.join(format!("test_orange_{}.png", uuid::Uuid::new_v4().simple()));

        let black = RgbaImage::from_pixel(16, 16, image::Rgba([0, 0, 0, 255]));
        black.save(&black_path).unwrap();
        assert!(has_opaque_black_corners(&black_path));

        let trans = RgbaImage::from_pixel(16, 16, image::Rgba([0, 0, 0, 0]));
        trans.save(&trans_path).unwrap();
        assert!(!has_opaque_black_corners(&trans_path));

        let orange = RgbaImage::from_pixel(16, 16, image::Rgba([249, 115, 22, 255]));
        orange.save(&orange_path).unwrap();
        assert!(!has_opaque_black_corners(&orange_path));

        let _ = fs::remove_file(&black_path);
        let _ = fs::remove_file(&trans_path);
        let _ = fs::remove_file(&orange_path);
    }
}

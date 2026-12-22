//! Small copies of pictures, for whoever shows them: the website's tiles and the map panel.

use std::path::{Path, PathBuf};

/// Write a copy of `image` no wider or taller than `max` to `out` as JPEG, and give its size.
/// A picture already small enough is copied as it is.
pub fn shrink(image: &Path, out: &Path, max: u32) -> Result<(u32, u32), String> {
    let (w, h) = image::image_dimensions(image).map_err(|e| format!("{}: {e}", image.display()))?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if w.max(h) <= max {
        std::fs::copy(image, out).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok((w, h));
    }
    let img = image::open(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let small = img.resize(max, max, image::imageops::FilterType::Triangle);
    small
        .to_rgb8()
        .save_with_format(out, image::ImageFormat::Jpeg)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((small.width(), small.height()))
}

/// Largest side of a picture put on screen: some graphics cards take no larger texture.
pub const SCREEN: u32 = 4096;

/// Whether a picture is too large to be put on screen as it is. Reads only its header.
pub fn too_large(image: &Path) -> bool {
    image::image_dimensions(image).is_ok_and(|(w, h)| w.max(h) > SCREEN)
}

/// A copy of `image` no larger than [`SCREEN`], kept in the user's cache folder, and its size. Made
/// once for each time the picture changes.
pub fn for_screen(image: &Path) -> Result<(PathBuf, (u32, u32)), String> {
    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("maps");
    kept_in(&dir, image)
}

fn kept_in(dir: &Path, image: &Path) -> Result<(PathBuf, (u32, u32)), String> {
    let meta = std::fs::metadata(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = image
        .to_string_lossy()
        .bytes()
        .fold(1469598103934665603u64, |h, b| {
            (h ^ b as u64).wrapping_mul(1099511628211)
        });
    let out = dir.join(format!("{key:x}-{stamp}.jpg"));
    if let Ok(size) = image::image_dimensions(&out) {
        return Ok((out, size));
    }
    // Written beside it first, as another panel may be about to read it.
    let part = dir.join(format!("{key:x}-{stamp}-{}.part", std::process::id()));
    let size = shrink(image, &part, SCREEN)?;
    std::fs::rename(&part, &out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((out, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_too_large_for_the_screen_gets_one_smaller_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (large, fine) = (dir.path().join("large.png"), dir.path().join("fine.png"));
        image::GrayImage::new(SCREEN + 904, 1000).save(&large).unwrap();
        image::GrayImage::new(SCREEN, 10).save(&fine).unwrap();
        assert!(too_large(&large) && !too_large(&fine) && !too_large(&dir.path().join("none.png")));

        let cache = dir.path().join("cache");
        let (copy, size) = kept_in(&cache, &large).unwrap();
        assert_eq!(size, (SCREEN, 819));
        assert_eq!(image::image_dimensions(&copy).unwrap(), size);
        assert_eq!(kept_in(&cache, &large).unwrap(), (copy, size));
        assert_eq!(
            std::fs::read_dir(&cache).unwrap().count(),
            1,
            "no half-made file is left"
        );
    }
}

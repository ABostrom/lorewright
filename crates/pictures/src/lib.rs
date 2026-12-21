//! Small copies of pictures, for whoever shows them: the website's tiles and the map panel.

use std::path::Path;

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

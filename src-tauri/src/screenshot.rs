//! 屏幕截图：复用 xcap crate（Windows 上走 DXGI），支持多显示器拼接为一张虚拟屏幕图。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{ImageFormat, RgbaImage};

use crate::error::{AppError, AppResult};

/// 一张覆盖所有显示器的截图
pub struct ScreenCapture {
    pub image: RgbaImage,
    /// 虚拟屏幕左上角在物理屏幕坐标中的位置（可能是负数）
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
}

fn xerr<T>(r: xcap::XCapResult<T>) -> AppResult<T> {
    r.map_err(|e| AppError::msg(format!("屏幕信息读取失败: {}", e)))
}

fn capture_all() -> AppResult<ScreenCapture> {
    let monitors = xcap::Monitor::all().map_err(|e| AppError::msg(format!("枚举显示器失败: {}", e)))?;
    if monitors.is_empty() {
        return Err(AppError::msg("未找到显示器"));
    }
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for m in &monitors {
        let x = xerr(m.x())?;
        let y = xerr(m.y())?;
        let w = xerr(m.width())? as i32;
        let h = xerr(m.height())? as i32;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + w);
        max_y = max_y.max(y + h);
    }
    let (w, h) = ((max_x - min_x).max(1) as u32, (max_y - min_y).max(1) as u32);
    let mut canvas = RgbaImage::new(w, h);
    for m in &monitors {
        let img = m.capture_image().map_err(|e| AppError::msg(format!("截图失败: {}", e)))?;
        let x = (xerr(m.x())? - min_x).max(0) as u32;
        let y = (xerr(m.y())? - min_y).max(0) as u32;
        image::imageops::replace(&mut canvas, &img, x as i64, y as i64);
    }
    Ok(ScreenCapture { image: canvas, origin_x: min_x, origin_y: min_y, width: w, height: h })
}

/// 截取整屏（阻塞调用，应放在 spawn_blocking 中）
pub fn capture_screen() -> AppResult<ScreenCapture> {
    capture_all()
}

impl ScreenCapture {
    pub fn to_png_base64(&self) -> AppResult<String> {
        encode_png_base64(&self.image)
    }

    /// 裁剪物理像素区域（相对虚拟屏幕左上角）
    pub fn crop_png(&self, x: i32, y: i32, w: i32, h: i32) -> AppResult<Vec<u8>> {
        let x = x.clamp(0, self.width as i32 - 1).max(0) as u32;
        let y = y.clamp(0, self.height as i32 - 1).max(0) as u32;
        let w = w.clamp(1, (self.width - x) as i32) as u32;
        let h = h.clamp(1, (self.height - y) as i32) as u32;
        let cropped = image::imageops::crop_imm(&self.image, x, y, w, h).to_image();
        encode_png(&cropped)
    }
}

fn encode_png_base64(img: &RgbaImage) -> AppResult<String> {
    Ok(STANDARD.encode(encode_png(img)?))
}

fn encode_png(img: &RgbaImage) -> AppResult<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).map_err(|e| AppError::msg(format!("PNG 编码失败: {}", e)))?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_preserves_pixels_and_dimensions() {
        let mut canvas = RgbaImage::from_pixel(10, 8, image::Rgba([0, 0, 0, 255]));
        canvas.put_pixel(4, 5, image::Rgba([1, 2, 3, 255]));
        let captured = ScreenCapture { image: canvas, origin_x: -16, origin_y: -16, width: 10, height: 8 };
        let png = captured.crop_png(3, 4, 5, 4).unwrap();
        let cropped = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(cropped.dimensions(), (5, 4));
        assert_eq!(cropped.get_pixel(1, 1), &image::Rgba([1, 2, 3, 255]));
    }

    #[test]
    fn png_roundtrip() {
        let img = RgbaImage::from_pixel(4, 3, image::Rgba([1, 2, 3, 255]));
        let s = encode_png_base64(&img).unwrap();
        assert!(s.starts_with("iVBORw0KGgo"));
    }
}

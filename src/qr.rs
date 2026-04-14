use image::Luma;
use qrcode::QrCode;

pub fn generate_qr(data: &str, output_path: &str, size: u32) -> Result<(), String> {
    let code = QrCode::new(data.as_bytes()).map_err(|e| format!("QR encoding failed: {e}"))?;

    let img = code
        .render::<Luma<u8>>()
        .quiet_zone(true)
        .min_dimensions(size, size)
        .build();

    img.save(output_path)
        .map_err(|e| format!("Failed to save image: {e}"))?;

    Ok(())
}

/// Returns (width, height, rgba_pixels) for displaying in the GUI.
pub fn generate_qr_rgba(data: &str, size: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let code = QrCode::new(data.as_bytes()).map_err(|e| format!("QR encoding failed: {e}"))?;

    let img = code
        .render::<Luma<u8>>()
        .quiet_zone(true)
        .min_dimensions(size, size)
        .build();

    let w = img.width();
    let h = img.height();
    let rgba: Vec<u8> = img
        .pixels()
        .flat_map(|p| {
            let v = p.0[0];
            [v, v, v, 255]
        })
        .collect();

    Ok((w, h, rgba))
}

pub fn save_qr_png(data: &str, path: &str, size: u32) -> Result<(), String> {
    generate_qr(data, path, size)
}

//! Decodificación de imágenes y GIF, texto bitmap y conversión BMP.

use super::*;

pub(super) fn image_file_to_bmp(path: &str) -> Result<Vec<u8>, String> {
    image_file_frames(path, 1)?
        .into_iter()
        .next()
        .map(|(image, _)| image)
        .ok_or_else(|| "La imagen no contiene cuadros para mostrar.".to_owned())
}

pub(super) fn is_gif_path(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("gif"))
}

pub(super) fn image_file_frames(
    path: &str,
    frame_limit: u32,
) -> Result<Vec<(Vec<u8>, Duration)>, String> {
    if is_gif_path(path) {
        return crate::platform::gif::decode_gif_frames(path, frame_limit, rgb_image_to_bmp);
    }
    let reader = image::ImageReader::open(path)
        .map_err(|error| format!("No se pudo abrir la imagen: {error}"))?
        .with_guessed_format()
        .map_err(|error| format!("No se pudo identificar la imagen: {error}"))?;
    let decoded = reader
        .decode()
        .map_err(|error| format!("Formato de imagen no válido: {error}"))?;
    let fitted = fit_image_to_lcd(&decoded.into_rgba8());
    Ok(vec![(rgb_image_to_bmp(&fitted), Duration::from_secs(1))])
}

pub(super) fn draw_bitmap_text(
    image: &mut image::RgbImage,
    text: &str,
    x: u32,
    y: u32,
    scale: u32,
    color: [u8; 3],
) {
    draw_bitmap_text_percent(image, text, x, y, scale * 100, color);
}

pub(super) fn draw_bitmap_text_percent(
    image: &mut image::RgbImage,
    text: &str,
    x: u32,
    y: u32,
    percent: u32,
    color: [u8; 3],
) {
    let pixel = |value| scale_lcd_pixels(value, percent);
    for (character_index, character) in text.chars().enumerate() {
        let rows = match character.to_ascii_uppercase() {
            '0' => [14, 17, 19, 21, 25, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 16, 30, 1, 1, 30],
            '6' => [14, 16, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 8, 8, 8],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 1, 14],
            'B' => [30, 17, 17, 30, 17, 17, 30],
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'T' => [31, 4, 4, 4, 4, 4, 4],
            'C' => [14, 17, 16, 16, 16, 17, 14],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'U' => [17, 17, 17, 17, 17, 17, 14],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'M' => [17, 27, 21, 21, 17, 17, 17],
            'Z' => [31, 1, 2, 4, 8, 16, 31],
            'O' => [14, 17, 17, 17, 17, 17, 14],
            'N' => [17, 25, 21, 19, 17, 17, 17],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'R' => [30, 17, 17, 30, 20, 18, 17],
            'I' => [14, 4, 4, 4, 4, 4, 14],
            'J' => [1, 1, 1, 1, 17, 17, 14],
            'V' => [17, 17, 17, 17, 17, 10, 4],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'D' => [30, 17, 17, 17, 17, 17, 30],
            'F' => [31, 16, 16, 30, 16, 16, 16],
            'G' => [14, 16, 16, 23, 17, 17, 15],
            'H' => [17, 17, 17, 31, 17, 17, 17],
            'K' => [17, 18, 20, 24, 20, 18, 17],
            'Q' => [14, 17, 17, 17, 21, 18, 13],
            'W' => [17, 17, 17, 21, 21, 21, 10],
            'X' => [17, 17, 10, 4, 10, 17, 17],
            'Y' => [17, 17, 10, 4, 4, 4, 4],
            '°' => [12, 18, 18, 12, 0, 0, 0],
            ':' => [0, 4, 4, 0, 4, 4, 0],
            '%' => [17, 2, 4, 8, 17, 0, 0],
            '-' => [0, 0, 0, 31, 0, 0, 0],
            '/' => [1, 2, 2, 4, 8, 8, 16],
            '.' => [0, 0, 0, 0, 0, 12, 12],
            '+' => [0, 4, 4, 31, 4, 4, 0],
            '?' => [14, 17, 1, 2, 4, 0, 4],
            ' ' => [0; 7],
            _ => [0; 7],
        };
        for (row, bits) in rows.into_iter().enumerate() {
            for column in 0..5_u32 {
                if bits & (1 << (4 - column)) == 0 {
                    continue;
                }
                let column = character_index as u32 * 6 + column;
                let row = row as u32;
                let (left, top) = (pixel(column), pixel(row));
                fill_rect(
                    image,
                    x + left,
                    y + top,
                    pixel(column + 1) - left,
                    pixel(row + 1) - top,
                    color,
                );
            }
        }
    }
}

pub(super) fn fit_image_to_lcd(source: &image::RgbaImage) -> image::RgbImage {
    let target_width = u32::from(DISPLAY_WIDTH);
    let target_height = u32::from(DISPLAY_HEIGHT);
    let scale = (f64::from(target_width) / f64::from(source.width()))
        .min(f64::from(target_height) / f64::from(source.height()));
    let fitted_width = (f64::from(source.width()) * scale)
        .round()
        .clamp(1.0, f64::from(target_width)) as u32;
    let fitted_height = (f64::from(source.height()) * scale)
        .round()
        .clamp(1.0, f64::from(target_height)) as u32;
    let resized = image::imageops::resize(
        source,
        fitted_width,
        fitted_height,
        image::imageops::FilterType::Lanczos3,
    );
    let mut canvas =
        image::RgbImage::from_pixel(target_width, target_height, image::Rgb([0, 0, 0]));
    let offset_x = (target_width - fitted_width) / 2;
    let offset_y = (target_height - fitted_height) / 2;
    for (x, y, rgba) in resized.enumerate_pixels() {
        let alpha = u16::from(rgba[3]);
        let mut pixel = image::Rgb([0, 0, 0]);
        for channel in 0..3 {
            pixel[channel] = ((u16::from(rgba[channel]) * alpha) / 255) as u8;
        }
        canvas.put_pixel(offset_x + x, offset_y + y, pixel);
    }
    canvas
}

pub(super) fn rgb_image_to_bmp(image: &image::RgbImage) -> Vec<u8> {
    let width = usize::from(DISPLAY_WIDTH);
    let height = usize::from(DISPLAY_HEIGHT);
    let row_size = width * 3;
    let mut bmp = vec![0; BMP_SIZE];
    bmp[0..2].copy_from_slice(b"BM");
    bmp[2..6].copy_from_slice(&(BMP_SIZE as u32).to_le_bytes());
    bmp[10..14].copy_from_slice(&54_u32.to_le_bytes());
    bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&(DISPLAY_WIDTH as u32).to_le_bytes());
    bmp[22..26].copy_from_slice(&i32::from(DISPLAY_HEIGHT).to_le_bytes());
    bmp[26..28].copy_from_slice(&1_u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&24_u16.to_le_bytes());
    bmp[34..38].copy_from_slice(&((width * height * 3) as u32).to_le_bytes());

    for y in 0..height {
        let stored_y = height - y - 1;
        for x in 0..width {
            let rgb = image.get_pixel(x as u32, y as u32);
            let offset = 54 + stored_y * row_size + x * 3;
            bmp[offset..offset + 3].copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
        }
    }
    bmp
}

pub(super) fn test_pattern_bmp() -> Vec<u8> {
    let width = usize::from(DISPLAY_WIDTH);
    let height = usize::from(DISPLAY_HEIGHT);
    let row_size = width * 3;
    let mut bmp = vec![0; BMP_SIZE];
    bmp[0..2].copy_from_slice(b"BM");
    bmp[2..6].copy_from_slice(&(BMP_SIZE as u32).to_le_bytes());
    bmp[10..14].copy_from_slice(&54_u32.to_le_bytes());
    bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&(DISPLAY_WIDTH as u32).to_le_bytes());
    bmp[22..26].copy_from_slice(&i32::from(DISPLAY_HEIGHT).to_le_bytes());
    bmp[26..28].copy_from_slice(&1_u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&24_u16.to_le_bytes());
    bmp[34..38].copy_from_slice(&((width * height * 3) as u32).to_le_bytes());

    for y in 0..height {
        let stored_y = height - y - 1;
        for x in 0..width {
            let rgb = match (x < width / 2, y < height / 2) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [255, 255, 255],
            };
            let offset = 54 + stored_y * row_size + x * 3;
            bmp[offset..offset + 3].copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
        }
    }
    bmp
}

pub(super) fn bmp_color_image(bmp: &[u8]) -> Result<egui::ColorImage, String> {
    let rgb = bmp_to_rgb(bmp)?;
    Ok(egui::ColorImage::from_rgb(
        [usize::from(DISPLAY_WIDTH), usize::from(DISPLAY_HEIGHT)],
        &rgb,
    ))
}

pub(super) fn bmp_to_rgb(bmp: &[u8]) -> Result<Vec<u8>, String> {
    validate_bmp(bmp).map_err(|error| error.to_string())?;
    let width = usize::from(DISPLAY_WIDTH);
    let height = usize::from(DISPLAY_HEIGHT);
    let row_size = width * 3;
    let source_height = i32::from_le_bytes(
        bmp[22..26]
            .try_into()
            .map_err(|_| "Cabecera BMP incompleta".to_owned())?,
    );
    let top_down = source_height < 0;
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let source_y = if top_down { y } else { height - y - 1 };
        let row_start = 54 + source_y * row_size;
        for bgr in bmp[row_start..row_start + row_size].as_chunks::<3>().0 {
            rgb.extend_from_slice(&[bgr[2], bgr[1], bgr[0]]);
        }
    }
    Ok(rgb)
}

pub(super) fn move_lcd_page_to(
    pages: &mut Vec<LcdPage>,
    active: &mut usize,
    source: usize,
    target: usize,
) {
    if pages.len() < 2 || source >= pages.len() || target >= pages.len() || source == target {
        return;
    }
    let page = pages.remove(source);
    pages.insert(target, page);
    if *active == source {
        *active = target;
    } else if (*active > source && *active <= target) || (*active < source && *active >= target) {
        if *active > source {
            *active -= 1;
        } else {
            *active += 1;
        }
    }
}

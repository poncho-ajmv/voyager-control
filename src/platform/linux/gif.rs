//! Cuadros GIF con el mismo límite, tiempos y ajuste a la LCD que en Windows.
use image::{AnimationDecoder, codecs::gif::GifDecoder};
use std::{fs::File, io::BufReader, time::Duration};

const MAX_GIF_FRAMES: usize = 300;

pub(crate) fn decode_gif_frames(
    path: &str,
    frame_limit: u32,
    encode: fn(&image::RgbImage) -> Vec<u8>,
) -> Result<Vec<(Vec<u8>, Duration)>, String> {
    let failed = |error: String| format!("No se pudo abrir el GIF ({error}).");
    let file = File::open(path).map_err(|error| failed(error.to_string()))?;
    let decoder =
        GifDecoder::new(BufReader::new(file)).map_err(|error| failed(error.to_string()))?;
    let mut frames = Vec::new();
    for frame in decoder.into_frames().take(frame_limit as usize) {
        if frames.len() == MAX_GIF_FRAMES {
            return Err("El GIF debe tener entre 1 y 300 cuadros.".to_owned());
        }
        let frame = match frame {
            Ok(frame) => frame,
            // Un archivo cortado conserva los cuadros completos, igual que en Windows.
            Err(_) if !frames.is_empty() => break,
            Err(error) => return Err(failed(error.to_string())),
        };
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let milliseconds = (numerator / denominator.max(1)).clamp(20, 5000);
        let fitted = crate::gui::fit_image_to_lcd(frame.buffer());
        frames.push((
            encode(&fitted),
            Duration::from_millis(u64::from(milliseconds)),
        ));
    }
    if frames.is_empty() {
        return Err("El GIF debe tener entre 1 y 300 cuadros.".to_owned());
    }
    Ok(frames)
}

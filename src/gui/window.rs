//! Posición y tamaño de la ventana principal y su recuperación entre monitores.

use super::*;

pub(super) const WINDOW_STATE_MAGIC: &[u8; 5] = b"VWIN\x01";
pub(super) const WINDOW_CHECK_INTERVAL: Duration = Duration::from_millis(500);
pub(super) const WINDOW_SAVE_DELAY: Duration = Duration::from_millis(750);
pub(super) const MIN_WINDOW_SIZE: [f32; 2] = [1040.0, 720.0];

pub(super) fn window_state_path() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    Ok(crate::app_data_directory()?.join("window.bin"))
}

pub(super) fn encode_window_state(rect: WindowRect) -> Vec<u8> {
    let mut data = WINDOW_STATE_MAGIC.to_vec();
    data.extend_from_slice(&rect.x.to_le_bytes());
    data.extend_from_slice(&rect.y.to_le_bytes());
    data.extend_from_slice(&rect.width.to_le_bytes());
    data.extend_from_slice(&rect.height.to_le_bytes());
    data
}

pub(super) fn decode_window_state(data: &[u8]) -> Option<WindowRect> {
    if data.len() != WINDOW_STATE_MAGIC.len() + 16 || &data[..5] != WINDOW_STATE_MAGIC {
        return None;
    }
    let read_i32 = |offset| -> Option<i32> {
        Some(i32::from_le_bytes(
            data[offset..offset + 4].try_into().ok()?,
        ))
    };
    let read_u32 = |offset| -> Option<u32> {
        Some(u32::from_le_bytes(
            data[offset..offset + 4].try_into().ok()?,
        ))
    };
    let rect = WindowRect {
        x: read_i32(5)?,
        y: read_i32(9)?,
        width: read_u32(13)?,
        height: read_u32(17)?,
    };
    let coordinate_is_valid = |value: i32| (-131_072..=131_072).contains(&value);
    let size_is_valid = |value: u32| (1..=131_072).contains(&value);
    (coordinate_is_valid(rect.x)
        && coordinate_is_valid(rect.y)
        && size_is_valid(rect.width)
        && size_is_valid(rect.height))
    .then_some(rect)
}

pub(super) fn load_window_state() -> Option<WindowRect> {
    let data = std::fs::read(window_state_path().ok()?).ok()?;
    decode_window_state(&data)
}

pub(super) fn save_window_state(rect: WindowRect) {
    let Ok(path) = window_state_path() else {
        return;
    };
    if let Err(error) = crate::write_atomic(&path, &encode_window_state(rect)) {
        eprintln!("No se pudo guardar la posición de la ventana: {error}");
    }
}

pub(super) fn window_size_is_usable(width: u32, height: u32, scale_factor: f64) -> bool {
    let minimum = winit::dpi::LogicalSize::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1])
        .to_physical::<u32>(scale_factor);
    width >= minimum.width && height >= minimum.height
}

pub(super) fn current_window_rect(window: &winit::window::Window) -> Option<WindowRect> {
    if window.is_minimized() == Some(true) || window.is_maximized() {
        return None;
    }
    let position = window.outer_position().ok()?;
    let size = window.inner_size();
    if !window_size_is_usable(size.width, size.height, window.scale_factor()) {
        return None;
    }
    Some(WindowRect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

pub(super) fn clamp_window_rect(mut rect: WindowRect, work: WorkArea) -> WindowRect {
    let work_width = (work.right - work.left).max(1) as u32;
    let work_height = (work.bottom - work.top).max(1) as u32;
    rect.width = rect.width.clamp(1, work_width.saturating_sub(16).max(1));
    rect.height = rect.height.clamp(1, work_height.saturating_sub(39).max(1));
    let min_x = i64::from(work.left) + 8;
    let min_y = i64::from(work.top) + 8;
    let max_x = (i64::from(work.right) - i64::from(rect.width) - 8).max(min_x);
    let max_y = (i64::from(work.bottom) - i64::from(rect.height) - 39 - 8).max(min_y);
    rect.x = i64::from(rect.x).clamp(min_x, max_x) as i32;
    rect.y = i64::from(rect.y).clamp(min_y, max_y) as i32;
    rect
}

pub(super) fn window_needs_recovery(rect: WindowRect, work: WorkArea) -> bool {
    let center_x = i64::from(rect.x) + i64::from(rect.width) / 2;
    let center_y = i64::from(rect.y) + i64::from(rect.height) / 2;
    center_x < i64::from(work.left)
        || center_x >= i64::from(work.right)
        || center_y < i64::from(work.top)
        || center_y >= i64::from(work.bottom)
}

pub(super) fn apply_window_rect(window: &winit::window::Window, rect: WindowRect) {
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    let _ = window.request_inner_size(PhysicalSize::new(rect.width, rect.height));
    window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
}

pub(super) fn restore_window_state(window: &winit::window::Window) {
    let Some(state) = load_window_state() else {
        return;
    };
    if !window_size_is_usable(state.width, state.height, window.scale_factor()) {
        return;
    }
    let Some(work) = work_area_for_rect(state) else {
        return;
    };
    apply_window_rect(window, clamp_window_rect(state, work));
}

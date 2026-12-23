//! GDI+ frame decoding. The caller supplies the LCD pixel encoder.
use crate::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use std::time::Duration;
pub(crate) fn decode_gif_frames(
    path: &str,
    frame_limit: u32,
    encode: fn(&image::RgbImage) -> Vec<u8>,
) -> Result<Vec<(Vec<u8>, Duration)>, String> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt};

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }
    #[repr(C)]
    struct GdiplusStartupInput {
        version: u32,
        debug_event_callback: *mut std::ffi::c_void,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }
    #[repr(C)]
    struct PropertyItem {
        id: u32,
        length: u32,
        property_type: u16,
        value: *mut std::ffi::c_void,
    }

    const FRAME_DIMENSION_TIME: Guid = Guid {
        data1: 0x6AED_BD6D,
        data2: 0x3FB5,
        data3: 0x418A,
        data4: [0x83, 0xA6, 0x7F, 0x45, 0x22, 0x9D, 0xC8, 0x72],
    };
    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
    const FRAME_DELAY_PROPERTY: u32 = 0x5100;
    const MAX_GIF_FRAMES: u32 = 300;

    #[link(name = "gdiplus")]
    unsafe extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut std::ffi::c_void,
        ) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipLoadImageFromFile(path: *const u16, image: *mut *mut std::ffi::c_void) -> i32;
        fn GdipDisposeImage(image: *mut std::ffi::c_void) -> i32;
        fn GdipGetImageWidth(image: *mut std::ffi::c_void, width: *mut u32) -> i32;
        fn GdipGetImageHeight(image: *mut std::ffi::c_void, height: *mut u32) -> i32;
        fn GdipImageGetFrameDimensionsCount(image: *mut std::ffi::c_void, count: *mut u32) -> i32;
        fn GdipImageGetFrameDimensionsList(
            image: *mut std::ffi::c_void,
            dimensions: *mut Guid,
            count: u32,
        ) -> i32;
        fn GdipImageGetFrameCount(
            image: *mut std::ffi::c_void,
            dimension: *const Guid,
            count: *mut u32,
        ) -> i32;
        fn GdipImageSelectActiveFrame(
            image: *mut std::ffi::c_void,
            dimension: *const Guid,
            frame_index: u32,
        ) -> i32;
        fn GdipGetPropertyItemSize(
            image: *mut std::ffi::c_void,
            property_id: u32,
            size: *mut u32,
        ) -> i32;
        fn GdipGetPropertyItem(
            image: *mut std::ffi::c_void,
            property_id: u32,
            size: u32,
            item: *mut std::ffi::c_void,
        ) -> i32;
        fn GdipCreateBitmapFromScan0(
            width: i32,
            height: i32,
            stride: i32,
            pixel_format: i32,
            scan0: *mut u8,
            bitmap: *mut *mut std::ffi::c_void,
        ) -> i32;
        fn GdipGetImageGraphicsContext(
            image: *mut std::ffi::c_void,
            graphics: *mut *mut std::ffi::c_void,
        ) -> i32;
        fn GdipDrawImageRectI(
            graphics: *mut std::ffi::c_void,
            image: *mut std::ffi::c_void,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) -> i32;
        fn GdipDeleteGraphics(graphics: *mut std::ffi::c_void) -> i32;
    }

    let wide_path: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    let input = GdiplusStartupInput {
        version: 1,
        debug_event_callback: std::ptr::null_mut(),
        suppress_background_thread: 0,
        suppress_external_codecs: 0,
    };
    let mut token = 0_usize;
    let startup_status = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
    if startup_status != 0 {
        return Err(format!(
            "No se pudo iniciar GDI+ para leer el GIF ({startup_status})."
        ));
    }

    let mut source = std::ptr::null_mut();
    let load_status = unsafe { GdipLoadImageFromFile(wide_path.as_ptr(), &mut source) };
    if load_status != 0 || source.is_null() {
        unsafe { GdiplusShutdown(token) };
        return Err(format!("Windows no pudo abrir el GIF ({load_status})."));
    }

    let result = (|| {
        let mut width = 0_u32;
        let mut height = 0_u32;
        if unsafe { GdipGetImageWidth(source, &mut width) } != 0
            || unsafe { GdipGetImageHeight(source, &mut height) } != 0
            || width == 0
            || height == 0
        {
            return Err("El GIF tiene dimensiones no válidas.".to_owned());
        }

        let mut dimension_count = 0_u32;
        if unsafe { GdipImageGetFrameDimensionsCount(source, &mut dimension_count) } != 0 {
            return Err("No se pudieron consultar los cuadros del GIF.".to_owned());
        }
        let mut dimensions = vec![
            Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            };
            dimension_count as usize
        ];
        if dimension_count > 0
            && unsafe {
                GdipImageGetFrameDimensionsList(source, dimensions.as_mut_ptr(), dimension_count)
            } != 0
        {
            return Err("No se pudo leer la secuencia del GIF.".to_owned());
        }
        let has_time_dimension = dimensions.contains(&FRAME_DIMENSION_TIME);
        let frame_count = if has_time_dimension {
            let mut count = 0_u32;
            if unsafe { GdipImageGetFrameCount(source, &FRAME_DIMENSION_TIME, &mut count) } != 0 {
                return Err("No se pudo contar los cuadros del GIF.".to_owned());
            }
            count
        } else {
            1
        };
        if frame_count == 0 || frame_count > MAX_GIF_FRAMES {
            return Err("El GIF debe tener entre 1 y 300 cuadros.".to_owned());
        }

        let frame_count = frame_count.min(frame_limit);
        let mut delays = vec![100_u32; frame_count as usize];
        let mut property_size = 0_u32;
        if unsafe { GdipGetPropertyItemSize(source, FRAME_DELAY_PROPERTY, &mut property_size) } == 0
            && property_size > 0
        {
            let mut property_storage = vec![0_u64; (property_size as usize).div_ceil(8)];
            if unsafe {
                GdipGetPropertyItem(
                    source,
                    FRAME_DELAY_PROPERTY,
                    property_size,
                    property_storage.as_mut_ptr().cast(),
                )
            } == 0
            {
                let property = unsafe { &*property_storage.as_ptr().cast::<PropertyItem>() };
                if property.property_type == 4 && !property.value.is_null() {
                    let available = (property.length as usize / 4).min(delays.len());
                    let values = unsafe {
                        std::slice::from_raw_parts(property.value.cast::<u32>(), available)
                    };
                    for (delay, value) in delays.iter_mut().zip(values) {
                        *delay = (*value).clamp(2, 500);
                    }
                }
            }
        }

        let mut frames = Vec::with_capacity(frame_count as usize);
        for index in 0..frame_count {
            if has_time_dimension
                && unsafe { GdipImageSelectActiveFrame(source, &FRAME_DIMENSION_TIME, index) } != 0
            {
                return Err(format!("No se pudo leer el cuadro {} del GIF.", index + 1));
            }
            let mut pixels =
                vec![0xFF00_0000_u32; usize::from(DISPLAY_WIDTH) * usize::from(DISPLAY_HEIGHT)];
            let mut bitmap = std::ptr::null_mut();
            let create_status = unsafe {
                GdipCreateBitmapFromScan0(
                    i32::from(DISPLAY_WIDTH),
                    i32::from(DISPLAY_HEIGHT),
                    i32::from(DISPLAY_WIDTH) * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    pixels.as_mut_ptr().cast::<u8>(),
                    &mut bitmap,
                )
            };
            if create_status != 0 || bitmap.is_null() {
                return Err(format!(
                    "No se pudo preparar el cuadro {} del GIF.",
                    index + 1
                ));
            }
            let mut graphics = std::ptr::null_mut();
            let graphics_status = unsafe { GdipGetImageGraphicsContext(bitmap, &mut graphics) };
            let draw_status = if graphics_status == 0 {
                let scale = (f64::from(DISPLAY_WIDTH) / f64::from(width))
                    .min(f64::from(DISPLAY_HEIGHT) / f64::from(height));
                let draw_width = (f64::from(width) * scale)
                    .round()
                    .clamp(1.0, f64::from(DISPLAY_WIDTH)) as i32;
                let draw_height = (f64::from(height) * scale)
                    .round()
                    .clamp(1.0, f64::from(DISPLAY_HEIGHT)) as i32;
                unsafe {
                    GdipDrawImageRectI(
                        graphics,
                        source,
                        (i32::from(DISPLAY_WIDTH) - draw_width) / 2,
                        (i32::from(DISPLAY_HEIGHT) - draw_height) / 2,
                        draw_width,
                        draw_height,
                    )
                }
            } else {
                graphics_status
            };
            if !graphics.is_null() {
                unsafe { GdipDeleteGraphics(graphics) };
            }
            unsafe { GdipDisposeImage(bitmap) };
            if draw_status != 0 {
                return Err(format!(
                    "No se pudo convertir el cuadro {} del GIF.",
                    index + 1
                ));
            }

            let rgb = image::RgbImage::from_fn(
                u32::from(DISPLAY_WIDTH),
                u32::from(DISPLAY_HEIGHT),
                |x, y| {
                    let pixel =
                        pixels[y as usize * usize::from(DISPLAY_WIDTH) + x as usize].to_le_bytes();
                    image::Rgb([pixel[2], pixel[1], pixel[0]])
                },
            );
            frames.push((
                encode(&rgb),
                Duration::from_millis(u64::from(delays[index as usize]) * 10),
            ));
        }
        Ok(frames)
    })();

    unsafe {
        GdipDisposeImage(source);
        GdiplusShutdown(token);
    }
    result
}

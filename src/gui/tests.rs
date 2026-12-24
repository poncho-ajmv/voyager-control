use super::*;

#[test]
fn lcd_animation_keeps_only_the_latest_frame_while_the_writer_is_busy() {
    let pending = LcdAnimationFrame::default();
    pending.replace(vec![0]);
    let in_progress = pending.take();
    for sequence in 1..=200 {
        pending.replace(vec![sequence]);
    }
    assert_eq!(in_progress, Some(vec![0]));
    assert_eq!(pending.take(), Some(vec![200]));
    assert!(pending.take().is_none());
}

#[test]
fn lcd_frame_wakeups_are_silent_while_the_bar_is_disconnected() {
    let (commands, command_rx) = mpsc::channel();
    let (messages, message_rx) = mpsc::channel();
    commands.send(WorkerCommand::LcdFrameReady).unwrap();
    commands.send(WorkerCommand::Stop).unwrap();
    let mut keyboard = KeyboardWriter {
        device: None,
        software_mode: false,
    };
    assert!(wait_before_reconnect(
        &hidapi::HidApi::new().unwrap(),
        &mut keyboard,
        &command_rx,
        &messages,
        &AtomicBool::new(false),
    ));
    assert!(message_rx.try_recv().is_err());
}

#[test]
fn window_state_round_trips_and_rejects_invalid_data() {
    let rect = WindowRect {
        x: -1920,
        y: 377,
        width: 1200,
        height: 820,
    };
    assert_eq!(decode_window_state(&encode_window_state(rect)), Some(rect));
    assert_eq!(decode_window_state(b"VWIN\x01"), None);
    let mut invalid = encode_window_state(rect);
    invalid[13] = 0;
    invalid[14] = 0;
    invalid[15] = 0;
    invalid[16] = 0;
    assert_eq!(decode_window_state(&invalid), None);
}

#[test]
fn window_geometry_rejects_small_restored_sizes_at_each_dpi() {
    assert!(!window_size_is_usable(314, 215, 1.0));
    assert!(!window_size_is_usable(1040, 600, 1.0));
    assert!(window_size_is_usable(1040, 720, 1.0));
    assert!(!window_size_is_usable(1200, 820, 1.25));
    assert!(window_size_is_usable(1300, 900, 1.25));
}

#[test]
fn window_rect_is_clamped_to_the_monitor_work_area() {
    let work = WorkArea {
        left: -1920,
        top: 377,
        right: -384,
        bottom: 1289,
    };
    let clamped = clamp_window_rect(
        WindowRect {
            x: -4000,
            y: -500,
            width: 5000,
            height: 4000,
        },
        work,
    );
    assert_eq!(clamped.x, -1912);
    assert_eq!(clamped.y, 385);
    assert_eq!(clamped.width, 1520);
    assert_eq!(clamped.height, 873);
}

#[test]
fn lcd_page_reorder_preserves_the_active_page() {
    let mut pages = vec![LcdPage::default(), LcdPage::default(), LcdPage::default()];
    pages[0].color = [1, 0, 0];
    pages[1].color = [2, 0, 0];
    pages[2].color = [3, 0, 0];
    let mut active = 1;
    move_lcd_page_to(&mut pages, &mut active, 1, 2);
    assert_eq!(
        pages.iter().map(|page| page.color[0]).collect::<Vec<_>>(),
        [1, 3, 2]
    );
    assert_eq!(active, 2);
    move_lcd_page_to(&mut pages, &mut active, 2, 0);
    assert_eq!(
        pages.iter().map(|page| page.color[0]).collect::<Vec<_>>(),
        [2, 1, 3]
    );
    assert_eq!(active, 0);
    move_lcd_page_to(&mut pages, &mut active, 1, 1);
    assert_eq!(
        pages.iter().map(|page| page.color[0]).collect::<Vec<_>>(),
        [2, 1, 3]
    );
    assert_eq!(active, 0);
}

#[test]
fn profile_display_translates_only_the_builtin_default() {
    let previous = UI_LANGUAGE.swap(Language::English.to_u8(), Ordering::Relaxed);
    assert_eq!(profile_name_text("Teclado").text(), "Teclado");
    assert_eq!(profile_name_text("Predeterminado").text(), "Default");
    UI_LANGUAGE.store(previous, Ordering::Relaxed);
}

#[test]
fn profile_search_ignores_case_and_empty_queries() {
    assert!(profile_matches_search("Trabajo", ""));
    assert!(profile_matches_search("Trabajo", "  "));
    assert!(profile_matches_search("Trabajo", "tra"));
    assert!(profile_matches_search("Juegos", "JUEG"));
    assert!(!profile_matches_search("Noche", "juegos"));
}

#[test]
fn blank_profile_snapshot_uses_factory_values() {
    let snapshot = VoyagerApp::blank_profile_snapshot().unwrap();
    assert_eq!(snapshot.mode, None);

    let bindings = decode_key_bindings(&snapshot.keys).unwrap();
    assert!(bindings.iter().all(|binding| binding.action == 0));
    assert!(bindings.iter().all(|binding| binding.signature_len == 0));
    assert!(
        decode_app_targets(&snapshot.apps)
            .unwrap()
            .iter()
            .all(String::is_empty)
    );
    assert_eq!(
        decode_key_extras(&snapshot.extras).unwrap(),
        std::array::from_fn(|_| KeyExtra::default())
    );
    assert_eq!(
        decode_lcd_profile(&snapshot.screen).unwrap(),
        LcdProfile::default()
    );
    assert_eq!(
        decode_keyboard_settings(&snapshot.keyboard),
        Some(KeyboardSettings::default())
    );
}

#[cfg(windows)]
#[test]
fn autostart_entry_quotes_the_executable_path() {
    let exe = Path::new(r"C:\Program Files\Voyager Control\voyager-control.exe");
    assert_eq!(
        crate::platform::desktop::autostart_entry(exe, true),
        r#""C:\Program Files\Voyager Control\voyager-control.exe" --minimized"#
    );
    assert_eq!(
        crate::platform::desktop::autostart_entry(exe, false),
        r#""C:\Program Files\Voyager Control\voyager-control.exe""#
    );
}

#[test]
fn hidden_startup_requires_a_working_tray() {
    assert!(!initial_window_visible(true, true));
    assert!(initial_window_visible(true, false));
    assert!(initial_window_visible(false, true));
    assert!(initial_window_visible(false, false));
}

#[test]
fn first_launch_ignores_the_start_in_tray_preference() {
    assert!(!window_starts_hidden(false, true, true));
    assert!(window_starts_hidden(false, true, false));
    assert!(!window_starts_hidden(false, false, true));
    assert!(!window_starts_hidden(false, false, false));
    assert!(window_starts_hidden(true, true, true));
}

#[test]
fn reads_all_known_performance_modes_including_user_mode() {
    assert!(matches!(
        mode_from_value(0x80),
        Some(PerformanceMode::Quiet)
    ));
    assert!(matches!(
        mode_from_value(0x00),
        Some(PerformanceMode::Balanced)
    ));
    assert!(matches!(
        mode_from_value(0x10),
        Some(PerformanceMode::Extreme)
    ));
    assert!(matches!(mode_from_value(0xA0), Some(PerformanceMode::User)));
    assert!(mode_from_value(0xFF).is_none());
}

#[test]
fn cpu_load_from_counters_reports_busy_share() {
    // Cuatro ticks de reloj: uno en reposo y tres ocupados.
    assert_eq!(cpu_load_from_counters((100, 40), (104, 41)), Some(75));
    assert_eq!(cpu_load_from_counters((100, 40), (101, 41)), Some(0));
    assert_eq!(cpu_load_from_counters((100, 40), (100, 40)), None);
}

fn bmp_with_row_colors(top_down: bool) -> Vec<u8> {
    let width = usize::from(DISPLAY_WIDTH);
    let height = usize::from(DISPLAY_HEIGHT);
    let row_size = width * 3;
    let mut bmp = vec![0; BMP_SIZE];
    bmp[0..2].copy_from_slice(b"BM");
    bmp[2..6].copy_from_slice(&(BMP_SIZE as u32).to_le_bytes());
    bmp[10..14].copy_from_slice(&54_u32.to_le_bytes());
    bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&(DISPLAY_WIDTH as u32).to_le_bytes());
    let signed_height = if top_down {
        -i32::from(DISPLAY_HEIGHT)
    } else {
        i32::from(DISPLAY_HEIGHT)
    };
    bmp[22..26].copy_from_slice(&signed_height.to_le_bytes());
    bmp[26..28].copy_from_slice(&1_u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&24_u16.to_le_bytes());

    for y in 0..height {
        let stored_y = if top_down { y } else { height - y - 1 };
        let color = if y == 0 { [0, 0, 255] } else { [255, 0, 0] };
        let row_start = 54 + stored_y * row_size;
        let (pixels, _) = bmp[row_start..row_start + row_size].as_chunks_mut::<3>();
        pixels.fill(color);
    }
    bmp
}

fn device_pixel_rgb(bmp: &[u8], x: usize, y: usize) -> [u8; 3] {
    let width = usize::from(DISPLAY_HEIGHT);
    let height = usize::from(DISPLAY_WIDTH);
    let row = height - y - 1;
    let offset = 54 + row * width * 3 + x * 3;
    [bmp[offset + 2], bmp[offset + 1], bmp[offset]]
}

#[test]
fn bmp_preview_converts_bottom_up_bgr_rows_to_top_down_rgb() {
    let rgb = bmp_to_rgb(&bmp_with_row_colors(false)).expect("BMP válido");
    assert_eq!(&rgb[0..3], &[255, 0, 0]);
    let last_row = (usize::from(DISPLAY_HEIGHT) - 1) * usize::from(DISPLAY_WIDTH) * 3;
    assert_eq!(&rgb[last_row..last_row + 3], &[0, 0, 255]);
}

#[test]
fn bmp_preview_preserves_top_down_rgb_rows() {
    let rgb = bmp_to_rgb(&bmp_with_row_colors(true)).expect("BMP válido");
    assert_eq!(&rgb[0..3], &[255, 0, 0]);
    let last_row = (usize::from(DISPLAY_HEIGHT) - 1) * usize::from(DISPLAY_WIDTH) * 3;
    assert_eq!(&rgb[last_row..last_row + 3], &[0, 0, 255]);
}

#[test]
fn device_bmp_matches_bs010_transposed_landscape_layout() {
    let output = convert_bmp_for_device(&bmp_with_row_colors(false)).expect("BMP válido");
    assert_eq!(u32::from_le_bytes(output[18..22].try_into().unwrap()), 80);
    assert_eq!(u32::from_le_bytes(output[22..26].try_into().unwrap()), 160);
    assert_eq!(device_pixel_rgb(&output, 0, 0), [255, 0, 0]);
    assert_eq!(device_pixel_rgb(&output, 79, 0), [0, 0, 255]);
    assert_eq!(device_pixel_rgb(&output, 0, 159), [255, 0, 0]);
}

#[test]
fn device_bmp_handles_top_down_source_rows() {
    let output = convert_bmp_for_device(&bmp_with_row_colors(true)).expect("BMP válido");
    assert_eq!(device_pixel_rgb(&output, 79, 0), [255, 0, 0]);
    assert_eq!(device_pixel_rgb(&output, 0, 0), [0, 0, 255]);
}

#[test]
fn keyboard_effects_respect_mode_brightness_and_off() {
    let settings = KeyboardSettings {
        mode: 0,
        color: [200, 100, 50],
        second: [0, 255, 128],
        brightness: 100,
        speed: 100,
        direction: KeyboardDirection::Right,
    };
    assert_eq!(keyboard_frame_color(&settings, 0.0), [200, 100, 50]);
    let dimmed = KeyboardSettings {
        brightness: 20,
        ..settings
    };
    assert_eq!(keyboard_frame_color(&dimmed, 0.0), [40, 20, 10]);
    let off = KeyboardSettings {
        mode: 4,
        ..settings
    };
    assert_eq!(keyboard_frame_color(&off, 3.7), [0, 0, 0]);
}

#[test]
fn keyboard_brightness_scales_each_effect_and_its_wire_colors() {
    let mut presses = [None; KEYBOARD_LED_COUNT];
    // Keep reactive effects at the beginning of the pulse for each comparison.
    presses[50] = Some(Instant::now() + Duration::from_secs(10));
    for effect in KEYBOARD_EFFECTS {
        let settings = KeyboardSettings {
            mode: effect.mode,
            color: [240, 180, 120],
            second: [110, 140, 210],
            ..KeyboardSettings::default()
        };
        for phase in [0.0, 0.31, 1.25] {
            let full = keyboard_frame_colors(&settings, phase, &presses);
            if effect.mode != 4 {
                assert!(full.iter().any(|&rgb| rgb != [0; 3]), "{}", effect.name);
            }
            for brightness in [0, 5, 20, 50, 100] {
                let dimmed = keyboard_frame_colors(
                    &KeyboardSettings {
                        brightness,
                        ..settings
                    },
                    phase,
                    &presses,
                );
                let expected: Vec<_> = full
                    .iter()
                    .map(|rgb| scale_color(*rgb, f32::from(brightness) / 100.0))
                    .collect();
                assert_eq!(dimmed, expected, "{} a {brightness} %", effect.name);
                let wire = keyboard_color_payload(&dimmed);
                for (&slot, rgb) in crate::keyboard::VOYAGER_LED_SLOTS.iter().zip(&expected) {
                    for channel in 0..3 {
                        assert_eq!(wire[channel * KEYBOARD_LED_COUNT + slot], rgb[channel]);
                    }
                }
            }
        }
    }
}

#[test]
fn keyboard_animation_modes_change_over_time() {
    let breath = KeyboardSettings {
        mode: 1,
        ..KeyboardSettings::default()
    };
    assert_ne!(
        keyboard_frame_color(&breath, 0.0),
        keyboard_frame_color(&breath, 1.4)
    );

    let cycle = KeyboardSettings {
        mode: 2,
        ..KeyboardSettings::default()
    };
    assert_ne!(
        keyboard_frame_color(&cycle, 0.0),
        keyboard_frame_color(&cycle, 2.0)
    );

    let two = KeyboardSettings {
        mode: 3,
        color: [255, 0, 0],
        second: [0, 0, 255],
        brightness: 100,
        speed: 100,
        direction: KeyboardDirection::Right,
    };
    assert_eq!(keyboard_frame_color(&two, 0.0), [255, 0, 0]);
    let half = keyboard_frame_color(&two, 1.8);
    assert!(half[2] > half[0]);

    let blink = KeyboardSettings {
        mode: 5,
        color: [200, 100, 50],
        brightness: 100,
        speed: 100,
        ..KeyboardSettings::default()
    };
    assert_eq!(keyboard_frame_color(&blink, 0.0), [200, 100, 50]);
    assert_eq!(keyboard_frame_color(&blink, 0.35), [100, 50, 25]);
    assert_eq!(keyboard_frame_color(&blink, 0.7), [0, 0, 0]);
    assert_eq!(keyboard_frame_color(&blink, 1.4), [200, 100, 50]);
}

#[test]
fn keyboard_frames_cover_each_led_and_spatial_effects_differ() {
    let settings = KeyboardSettings {
        mode: 6,
        color: [200, 100, 50],
        brightness: 100,
        speed: 100,
        ..KeyboardSettings::default()
    };
    let frame = keyboard_frame_colors(&settings, 0.35, &[None; KEYBOARD_LED_COUNT]);
    assert_eq!(frame.len(), KEYBOARD_LED_COUNT);
    assert_ne!(frame[0], frame[17]);
    assert_ne!(frame[0], frame[80]);
}

#[test]
fn reactive_frame_lights_only_the_pressed_led() {
    let settings = KeyboardSettings {
        mode: 9,
        color: [200, 100, 50],
        brightness: 100,
        speed: 100,
        ..KeyboardSettings::default()
    };
    let mut presses = [None; KEYBOARD_LED_COUNT];
    let off = vec![[0, 0, 0]; KEYBOARD_LED_COUNT];
    assert_eq!(keyboard_frame_colors(&settings, 0.0, &presses), off);
    presses[45] = Some(Instant::now());
    let frame = keyboard_frame_colors(&settings, 0.0, &presses);
    assert!(frame[45][0] > 190);
    assert_eq!(frame.iter().filter(|&&color| color != [0, 0, 0]).count(), 1);
    presses[45] = Some(Instant::now() - KEYBOARD_REACTIVE_FADE);
    assert_eq!(keyboard_frame_colors(&settings, 0.0, &presses), off);
}

#[test]
fn keyboard_spatial_variants_follow_direction_and_animation() {
    let presses = [None; KEYBOARD_LED_COUNT];
    let settings = KeyboardSettings {
        mode: KEYBOARD_GRADIENT,
        color: [255, 0, 0],
        second: [0, 0, 255],
        ..KeyboardSettings::default()
    };
    let right = keyboard_frame_colors(&settings, 0.0, &presses);
    let left = keyboard_frame_colors(
        &KeyboardSettings {
            direction: KeyboardDirection::Left,
            ..settings
        },
        0.0,
        &presses,
    );
    let down = keyboard_frame_colors(
        &KeyboardSettings {
            direction: KeyboardDirection::Down,
            ..settings
        },
        0.0,
        &presses,
    );
    assert!(right[0][0] > right[15][0]);
    assert!(left[0][0] < left[15][0]);
    assert_eq!(down[0], down[15]);
    assert_ne!(down[0], down[79]);
    assert_eq!(right, keyboard_frame_colors(&settings, 1.5, &presses));
    for mode in [KEYBOARD_AURORA, KEYBOARD_COMET] {
        let settings = KeyboardSettings { mode, ..settings };
        let first = keyboard_frame_colors(&settings, 0.0, &presses);
        let later = keyboard_frame_colors(&settings, 1.5, &presses);
        assert_ne!(first, later);
        assert_ne!(first[0], first[10]);
    }
}

#[test]
fn keyboard_ripple_moves_from_the_pressed_key_and_fades() {
    let now = Instant::now();
    let settings = KeyboardSettings {
        mode: KEYBOARD_RIPPLE,
        color: [240, 0, 0],
        ..KeyboardSettings::default()
    };
    let mut presses = [None; KEYBOARD_LED_COUNT];
    let idle = keyboard_frame_colors(&settings, 0.0, &presses);
    assert!(idle.iter().all(|&rgb| rgb == [0, 0, 0]));
    assert_eq!(idle.len(), KEYBOARD_LED_COUNT);
    presses[50] = Some(now);
    assert_eq!(
        keyboard_ripple_frame(&settings, &presses, now)[50],
        [240, 0, 0]
    );
    let later = keyboard_ripple_frame(&settings, &presses, now + Duration::from_millis(300));
    assert_eq!(later[50], idle[50]);
    assert!(
        later
            .iter()
            .zip(&idle)
            .any(|(active, idle)| active[0] > idle[0])
    );
    assert_eq!(
        keyboard_ripple_frame(&settings, &presses, now + KEYBOARD_RIPPLE_DURATION),
        idle
    );
    assert_eq!(
        decode_keyboard_settings(&encode_keyboard_settings(&settings)),
        Some(settings)
    );
}

#[test]
fn keyboard_rain_travels_in_rows_or_columns() {
    let from = 0;
    let [x, y] = keyboard_light_coordinates(from);
    for (direction, neighbor, axis, origin) in [
        (KeyboardDirection::Right, 1, 0, x),
        (KeyboardDirection::Down, 16, 1, y),
    ] {
        let settings = KeyboardSettings {
            mode: KEYBOARD_RAIN,
            direction,
            ..KeyboardSettings::default()
        };
        let next = keyboard_light_coordinates(neighbor)[axis];
        let first_head = (origin + 0.12) / KEYBOARD_RAIN_SPEED;
        let second_head = (next + 0.12) / KEYBOARD_RAIN_SPEED;
        let first = keyboard_effect_color(&settings, first_head, from, None);
        let before = keyboard_effect_color(&settings, first_head, neighbor, None);
        let arrived = keyboard_effect_color(&settings, second_head, neighbor, None);
        assert_eq!(first, settings.color);
        assert!(before[0] < first[0]);
        assert_eq!(arrived, first);
        assert_eq!(
            decode_keyboard_settings(&encode_keyboard_settings(&settings)),
            Some(settings)
        );
    }
}

#[test]
fn keyboard_breath_never_cuts_to_black() {
    let breath = KeyboardSettings {
        mode: 1,
        color: [200, 100, 50],
        brightness: 100,
        speed: 100,
        ..KeyboardSettings::default()
    };
    let lowest = (0..=100)
        .map(|step| keyboard_frame_color(&breath, step as f32 * 0.05)[0])
        .min()
        .unwrap();
    assert!(lowest >= 35, "la respiración se apaga al fondo ({lowest})");
}

#[test]
fn keyboard_pulse_fades_between_frames_instead_of_toggling() {
    let pulse = KeyboardSettings {
        mode: 5,
        color: [200, 100, 50],
        brightness: 100,
        speed: 100,
        ..KeyboardSettings::default()
    };
    let mut previous = keyboard_frame_color(&pulse, 0.0)[0];
    let mut distinct = 1;
    for step in 1..=28 {
        let value = keyboard_frame_color(&pulse, step as f32 * 0.05)[0];
        assert!(
            previous.abs_diff(value) <= 45,
            "salto de {previous} a {value} en un cuadro de 50 ms"
        );
        if value != previous {
            distinct += 1;
        }
        previous = value;
    }
    assert!(
        distinct >= 20,
        "el pulso no es una curva ({distinct} niveles)"
    );
}

#[test]
fn large_clock_widget_uses_a_bigger_scale() {
    assert_eq!(widget_scale(2, 1), 2);
    assert_eq!(widget_scale(2, 4), 5);
    assert_eq!(widget_scale(1, 4), 4);
    assert_eq!(widget_scale(9, 0), 1);
}

#[test]
fn clock_text_honors_seconds_and_twelve_hour_format() {
    assert_eq!(clock_text(13, 4, 5, false, false), "13:04");
    assert_eq!(clock_text(13, 4, 5, true, false), "13:04:05");
    assert_eq!(clock_text(0, 7, 9, false, true), "12:07");
    assert_eq!(clock_text(13, 4, 5, true, true), "01:04:05");
    assert_eq!(clock_text(12, 30, 0, false, true), "12:30");
    assert_eq!(meridiem_suffix(0), "AM");
    assert_eq!(meridiem_suffix(11), "AM");
    assert_eq!(meridiem_suffix(12), "PM");
    assert_eq!(meridiem_suffix(23), "PM");
}

#[test]
fn temperature_graph_chip_shows_degrees() {
    for kind in [21, 26] {
        let mut widget = LcdWidget::new(kind);
        widget.option = true;
        assert_eq!(chip_text(&widget, &[55, 60]).as_deref(), Some("60°C"));
        widget.opts |= WIDGET_OPT_STATS;
        assert_eq!(chip_text(&widget, &[55, 60]).as_deref(), Some("60°C"));
        widget.option = false;
        assert_eq!(chip_text(&widget, &[55, 60]), None);
        let mut frame = image::RgbImage::new(DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into());
        draw_graph(&mut frame, &widget, &[55, 60], 100);
        assert!((6..80).any(|x| frame.get_pixel(x, 72).0 == GRAPH_SOFT));
        assert!(text_width("60/55°C", 1) <= 152);
    }
}

#[test]
fn graph_bounds_handle_values_near_the_u8_limit() {
    let widget = LcdWidget {
        opts: WIDGET_OPT_AUTO,
        ..LcdWidget::new(26)
    };
    let values = [247];
    assert_eq!(graph_bounds(&widget, &[&values]), (240.0, 250.0));
    let values = [255];
    assert_eq!(graph_bounds(&widget, &[&values]), (250.0, 260.0));
    assert_eq!(graph_bounds(&widget, &[]), (0.0, 100.0));
}

#[test]
fn graph_header_clips_long_values_at_large_scale() {
    let mut frame = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([0, 0, 0]),
    );
    draw_graph_header(
        &mut frame,
        "TEMP",
        Some("1234567890123456789012345678901234567890"),
        4,
    );
    assert_eq!(text_width("", 4), 0);
    assert_eq!(text_width("A", 4), 20);
    assert_eq!(text_width("AB", 4), 44);
    assert_eq!(
        frame.dimensions(),
        (DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into())
    );
}

#[test]
fn temperature_graph_uses_the_ec_history() {
    let mut history = SensorHistory::default();
    for value in [50, 55, 60] {
        history.push(SensorSample {
            temp: Some(value),
            ..SensorSample::default()
        });
    }
    let context = WidgetContext {
        temperature: Some(60.0),
        mode: None,
        managed: None,
        connected: true,
        history: &history,
    };
    let widget = LcdWidget::new(26);
    let mut frame = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([0, 0, 0]),
    );
    draw_widget_overlay(&mut frame, &widget, &context);
    assert!(frame.pixels().any(|pixel| pixel.0 != [0, 0, 0]));
    assert_eq!(graph_label(26), "TEMP");
    assert_eq!(value_suffix(26), "°C");
    assert_eq!(widget_width(&widget, 100), u32::from(DISPLAY_WIDTH));
}

#[test]
fn dual_clock_second_zone_defaults_to_utc_and_roundtrips() {
    let widget = LcdWidget::new(10);
    assert_eq!(zone_offset_minutes(&widget), 0);
    for minutes in [-720, -180, 0, 60, 330, 840] {
        let mut widget = LcdWidget::new(10);
        widget.param = zone_param(minutes);
        assert_eq!(zone_offset_minutes(&widget), minutes);
    }
    let mut legacy = LcdWidget::new(10);
    legacy.param = 80;
    assert_eq!(zone_offset_minutes(&legacy), 0);
    assert_eq!(zone_hour(23, 45, -180), (20, 45));
    assert_eq!(zone_hour(1, 0, 60), (2, 0));
    assert_eq!(zone_hour(1, 0, 840), (15, 0));
    assert_eq!(zone_hour(0, 0, -720), (12, 0));
}

#[test]
fn dual_clock_applies_minute_offsets_across_day_boundaries() {
    assert_eq!(zone_hour(20, 15, 330), (1, 45));
    assert_eq!(zone_hour(23, 45, 330), (5, 15));
    assert_eq!(zone_hour(0, 15, -330), (18, 45));
    assert_eq!(zone_hour(0, 0, -60), (23, 0));
}

#[test]
fn widget_palette_exposes_one_local_clock_and_keeps_the_other_kinds() {
    let mut kinds: Vec<u8> = WIDGET_PALETTE_GROUPS
        .iter()
        .flat_map(|(group, _)| widget_palette_kinds(*group))
        .copied()
        .collect();
    kinds.sort_unstable();
    let expected: Vec<u8> = (1..=LCD_WIDGET_KIND_MAX)
        .filter(|&kind| kind != 2)
        .collect();
    assert_eq!(kinds, expected);
    assert_eq!(widget_name(1), widget_name(2));
    assert_eq!(widget_name(24), "Medidor CPU");
    assert_eq!(widget_name(25), "Batería grande");
    for (group, _) in WIDGET_PALETTE_GROUPS {
        for &kind in widget_palette_kinds(group) {
            assert!(
                !widget_palette_hint(kind).is_empty(),
                "widget {kind} sin pista"
            );
        }
    }
    assert!(
        widget_palette_kinds(2)
            .iter()
            .any(|&kind| !widget_available(kind, false))
    );
    assert!(
        widget_palette_kinds(2)
            .iter()
            .all(|&kind| widget_available(kind, true))
    );
}

#[test]
fn lcd_smart_guides_snap_to_nearest_center_or_matching_edge() {
    let lcd = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(200.0, 100.0));
    let sibling = egui::Rect::from_min_max(egui::pos2(20.0, 72.0), egui::pos2(80.0, 93.0));
    let moving = egui::Rect::from_min_max(egui::pos2(24.0, 30.0), egui::pos2(86.0, 47.0));
    assert_eq!(
        lcd_snap_axis(moving, [lcd, sibling].into_iter(), 0),
        Some((-4.0, 20.0))
    );
    assert_eq!(lcd_snap_axis(moving, [lcd, sibling].into_iter(), 1), None);
    let near_center = moving.translate(egui::vec2(41.0, 9.0));
    assert_eq!(
        lcd_snap_axis(near_center, [lcd, sibling].into_iter(), 0),
        Some((4.0, 100.0))
    );
    assert_eq!(
        lcd_snap_axis(near_center, [lcd, sibling].into_iter(), 1),
        Some((2.5, 50.0))
    );
}
#[test]
fn rotate_interval_labels_are_readable() {
    assert_eq!(format_secs(3), "3 s");
    assert_eq!(format_secs(60), "1 min");
    assert_eq!(format_secs(90), "1 min 30 s");
    assert_eq!(format_secs(321), "5 min 21 s");
    assert_eq!(format_secs(600), "10 min");
    assert_eq!(format_secs(3600), "1 h");
    assert_eq!(format_secs(3720), "1 h 2 min");
    assert_eq!(format_secs(u16::MAX), "18 h 12 min");
    assert_eq!(countdown_text(7), "0:07");
    assert_eq!(countdown_text(600), "10:00");
    assert_eq!(countdown_text(3600), "1:00:00");
    assert_eq!(rotate_value(0.0), 3);
    assert_eq!(rotate_value(1.0), u16::MAX);
    assert_eq!(rotate_value(rotate_fraction(321)), 321);
    assert!(rotate_is_custom(45));
    assert!(!rotate_is_custom(300));
    assert!(!rotate_is_custom(600));
}

#[test]
fn clock_percent_preserves_legacy_size_and_fits_seconds_and_meridiem() {
    let mut clock = LcdWidget::new(2);
    clock.scale = 2;
    assert_eq!(widget_percent(&clock), 400);
    clock.size_percent = Some(245);
    let geometry = clock_geometry(&clock);
    assert_eq!(geometry.0, 74);
    let mut fractional = image::RgbImage::new(DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into());
    draw_local_clock(&mut fractional, &clock, (80, 40), (21, 45, 32));
    clock.size_percent = Some(200);
    let mut integer = image::RgbImage::new(DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into());
    draw_local_clock(&mut integer, &clock, (80, 40), (21, 45, 32));
    assert_ne!(fractional, integer);
    clock.size_percent = Some(475);
    clock.seconds = true;
    clock.option = true;
    clock.meridiem = true;
    clock.style = 1;
    let (width, suffix, height, padding) = clock_geometry(&clock);
    assert!(width + suffix + 2 * padding <= u32::from(DISPLAY_WIDTH));
    assert!(height + 2 * padding <= u32::from(DISPLAY_HEIGHT));
    clock.seconds = false;
    clock.style = 0;
    assert_eq!(widget_percent(&clock), 474);
    assert_eq!(clock.size_percent, Some(475));
}

#[test]
fn every_lcd_widget_draws_at_a_fractional_size() {
    let mut history = SensorHistory::default();
    for value in [53, 56, 63] {
        history.push(SensorSample {
            cpu: Some(value),
            ram: Some(value),
            battery: Some(value),
            temp: Some(value),
            gpu: Some(value),
            gpu_temp: Some(value),
            net_rx: Some(f32::from(value) / 100.0),
            net_tx: Some(f32::from(value) / 200.0),
            disk: Some(value),
        });
    }
    let context = WidgetContext {
        temperature: Some(58.0),
        mode: Some(PerformanceMode::Quiet),
        managed: None,
        connected: true,
        history: &history,
    };
    for kind in 1..=LCD_WIDGET_KIND_MAX {
        let mut widget = LcdWidget::new(kind);
        let draw = |widget: &LcdWidget| {
            let mut frame = image::RgbImage::new(DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into());
            draw_widget_overlay(&mut frame, widget, &context);
            frame
        };
        widget.size_percent = Some(100);
        let base = draw(&widget);
        widget.size_percent = Some(175);
        assert_eq!(widget_percent(&widget), 175);
        assert_ne!(draw(&widget), base, "widget kind {kind}");
    }
}

#[test]
fn widget_scale_cap_keeps_content_inside_the_lcd() {
    let mut clock = LcdWidget::new(1);
    assert_eq!(max_widget_scale(&clock), 4);
    clock.option = true;
    assert_eq!(max_widget_scale(&clock), 4);
    clock.meridiem = true;
    assert_eq!(max_widget_scale(&clock), 4);
    clock.seconds = true;
    assert_eq!(max_widget_scale(&clock), 2);
    let mut big = LcdWidget::new(2);
    assert_eq!(max_widget_scale(&big), 4);
    big.option = true;
    assert_eq!(max_widget_scale(&big), 4);
    big.meridiem = true;
    assert_eq!(max_widget_scale(&big), 2);
    big.seconds = true;
    assert_eq!(max_widget_scale(&big), 1);
    let mut ram = LcdWidget::new(7);
    ram.option = true;
    assert_eq!(max_widget_scale(&ram), 3);
}

#[test]
fn v3_profile_widgets_get_default_options() {
    let mut data = b"VLCD\x03".to_vec();
    data.push(1); // páginas
    data.push(0); // sin rotación
    data.extend_from_slice(&10_u16.to_le_bytes());
    data.extend_from_slice(&[1, 2, 3]);
    data.push(2); // widgets
    data.extend_from_slice(&[1, 50, 50, 2]);
    data.extend_from_slice(&[4, 50, 20, 2]);
    data.extend_from_slice(&0_u32.to_le_bytes());
    let decoded = decode_lcd_profile(&data).expect("perfil v3 legible");
    let widgets = &decoded.pages[0].widgets;
    assert_eq!((widgets[0].seconds, widgets[0].option), (false, false));
    assert_eq!((widgets[1].seconds, widgets[1].option), (false, true));
}

#[test]
fn v4_profile_keeps_its_combined_twelve_hour_meridiem() {
    let mut data = b"VLCD\x04".to_vec();
    data.push(1); // páginas
    data.push(0); // sin rotación
    data.extend_from_slice(&10_u16.to_le_bytes());
    data.extend_from_slice(&[1, 2, 3]);
    data.push(2); // widgets
    data.extend_from_slice(&[1, 50, 50, 2]);
    data.push(0b10); // reloj en 12 h con AM/PM en V4
    data.extend_from_slice(&[6, 50, 20, 2]);
    data.push(0b10); // temperatura con etiqueta
    data.extend_from_slice(&0_u32.to_le_bytes());
    let decoded = decode_lcd_profile(&data).expect("perfil v4 legible");
    let widgets = &decoded.pages[0].widgets;
    assert_eq!(
        (widgets[0].option, widgets[0].meridiem),
        (true, true),
        "un reloj V4 en 12 h mostraba AM/PM y debe conservarlo"
    );
    assert_eq!(
        (widgets[1].option, widgets[1].meridiem),
        (true, false),
        "la etiqueta de un valor no es AM/PM"
    );
}

#[test]
fn new_widgets_draw_content_on_the_frame() {
    let history = SensorHistory::default();
    let context = WidgetContext {
        temperature: None,
        mode: None,
        managed: None,
        connected: false,
        history: &history,
    };
    for kind in 1..=LCD_WIDGET_KIND_MAX {
        let mut frame = image::RgbImage::from_pixel(
            u32::from(DISPLAY_WIDTH),
            u32::from(DISPLAY_HEIGHT),
            image::Rgb([0, 0, 0]),
        );
        let mut widget = LcdWidget::new(kind);
        if matches!(kind, 15..=23 | 26) {
            widget.option = true;
        }
        draw_widget_overlay(&mut frame, &widget, &context);
        assert!(
            frame.pixels().any(|pixel| pixel.0 != [0, 0, 0]),
            "widget {kind} no dibuja nada"
        );
    }
}

#[test]
fn sensor_styles_draw_distinct_content_inside_the_lcd() {
    let history = SensorHistory::default();
    let context = WidgetContext {
        temperature: Some(58.0),
        mode: None,
        managed: None,
        connected: true,
        history: &history,
    };
    for kind in 4..=7 {
        let mut frames = Vec::new();
        for style in 0..=sensor_style(kind, WIDGET_STYLE_MAX) {
            let mut widget = LcdWidget::new(kind);
            widget.style = style;
            let mut frame = image::RgbImage::from_pixel(
                u32::from(DISPLAY_WIDTH),
                u32::from(DISPLAY_HEIGHT),
                image::Rgb([0, 0, 0]),
            );
            draw_widget_overlay(&mut frame, &widget, &context);
            assert!(
                frame.pixels().any(|pixel| pixel.0 != [0, 0, 0]),
                "sensor {kind} estilo {style} no dibuja nada"
            );
            let percent = u32::from(max_widget_percent(&widget));
            assert!(
                widget_width(&widget, percent) <= u32::from(DISPLAY_WIDTH),
                "sensor {kind} estilo {style} no entra a lo ancho"
            );
            assert!(
                widget_height(&widget, u32::from(widget_percent(&widget)))
                    <= u32::from(DISPLAY_HEIGHT),
                "sensor {kind} estilo {style} no entra a lo alto"
            );
            frames.push(frame);
        }
        for left in 0..frames.len() {
            for right in left + 1..frames.len() {
                assert_ne!(
                    frames[left].as_raw(),
                    frames[right].as_raw(),
                    "sensor {kind}: estilos {left} y {right} idénticos"
                );
            }
        }
    }
    for mode in [
        PerformanceMode::Quiet,
        PerformanceMode::Balanced,
        PerformanceMode::Extreme,
        PerformanceMode::User,
    ] {
        let context = WidgetContext {
            temperature: None,
            mode: Some(mode),
            managed: None,
            connected: true,
            history: &history,
        };
        let mut frames = Vec::new();
        for style in 0..=6 {
            let mut widget = LcdWidget::new(12);
            widget.style = style;
            let mut frame = image::RgbImage::from_pixel(
                u32::from(DISPLAY_WIDTH),
                u32::from(DISPLAY_HEIGHT),
                image::Rgb([0, 0, 0]),
            );
            draw_widget_overlay(&mut frame, &widget, &context);
            assert!(
                frame.pixels().any(|pixel| pixel.0 != [0, 0, 0]),
                "perfil estilo {style} no dibuja nada"
            );
            let percent = u32::from(max_widget_percent(&widget));
            assert!(
                widget_width(&widget, percent) <= u32::from(DISPLAY_WIDTH),
                "perfil estilo {style} no entra a lo ancho"
            );
            assert!(
                widget_height(&widget, u32::from(widget_percent(&widget)))
                    <= u32::from(DISPLAY_HEIGHT),
                "perfil estilo {style} no entra a lo alto"
            );
            frames.push(frame);
        }
        for left in 0..frames.len() {
            for right in left + 1..frames.len() {
                assert_ne!(
                    frames[left].as_raw(),
                    frames[right].as_raw(),
                    "perfil: estilos {left} y {right} idénticos"
                );
            }
        }
    }
    assert_eq!(profile_mode_text(None, false), "--");
    assert_eq!(
        profile_mode_text(Some(PerformanceMode::Balanced), true),
        "EQUILIBRADO"
    );
    assert_eq!(
        profile_mode_text(Some(PerformanceMode::Quiet), false),
        "SIL"
    );
    let mut named = LcdWidget::new(12);
    named.style = 3;
    assert_eq!(max_widget_scale(&named), 2);
    let mut clock = LcdWidget::new(1);
    clock.style = 1;
    let mut frame = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([0, 0, 0]),
    );
    draw_widget_overlay(&mut frame, &clock, &context);
    let white = frame
        .pixels()
        .filter(|pixel| pixel.0 == [255, 255, 255])
        .count();
    assert!(white > 20, "invertido sin recuadro blanco: {white}");
}

#[test]
fn graph_styles_draw_distinct_patterns() {
    let samples = [10.0, 90.0, 30.0, 70.0, 20.0, 80.0, 40.0, 60.0];
    let plot = graph_plot((DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into()), 100);
    let mut counts = Vec::new();
    let mut frames = Vec::new();
    for style in 0..=WIDGET_STYLE_MAX {
        let mut frame = image::RgbImage::from_pixel(
            u32::from(DISPLAY_WIDTH),
            u32::from(DISPLAY_HEIGHT),
            image::Rgb([0, 0, 0]),
        );
        draw_series(
            &mut frame,
            &samples,
            style,
            &plot,
            (0.0, 100.0),
            SeriesPen::primary(None),
        );
        counts.push(frame.pixels().filter(|pixel| pixel.0 != [0, 0, 0]).count());
        frames.push(frame);
    }
    assert!(
        counts.iter().all(|count| *count > 0),
        "estilo vacío: {counts:?}"
    );
    assert!(
        counts[1] > counts[0],
        "el área tramada debe cubrir más que la línea"
    );
    assert!(
        counts[2] > counts[0],
        "las barras deben cubrir más que la línea"
    );
    for left in 0..frames.len() {
        for right in left + 1..frames.len() {
            assert_ne!(
                frames[left].as_raw(),
                frames[right].as_raw(),
                "los estilos {left} y {right} se ven iguales"
            );
        }
    }
}

#[test]
fn lcd_copy_preserves_settings_and_respects_destination_capacity() {
    let mut widget = LcdWidget::new(26);
    set_lcd_widget_rect(&mut widget, [20, 12, 116, 54]);
    widget.size_percent = Some(180);
    widget.style = 4;
    widget.opts |= WIDGET_OPT_STATS;
    let page = |widgets| LcdPage {
        color: [20, 25, 29],
        image_path: String::new(),
        widgets,
    };
    let mut pages = [page(vec![widget.clone()]), page(Vec::new())];
    assert_eq!(clone_lcd_widget(&mut pages, 0, 0, 1), Some(0));
    assert_eq!(pages[1].widgets[0], widget);
    assert_eq!(clone_lcd_widget(&mut pages, 0, 0, 0), Some(1));
    let copy = &pages[0].widgets[1];
    assert_eq!(
        (copy.canvas_size, copy.style, copy.opts),
        (widget.canvas_size, widget.style, widget.opts)
    );
    assert_ne!((copy.x, copy.y), (widget.x, widget.y));
    pages[1].widgets.resize(LCD_MAX_WIDGETS, widget.clone());
    assert_eq!(clone_lcd_widget(&mut pages, 0, 0, 1), None);
    assert_eq!(pages[1].widgets.len(), LCD_MAX_WIDGETS);
}

#[test]
fn non_graph_widgets_resize_independently_and_keep_the_background() {
    let history = SensorHistory::default();
    let context = WidgetContext {
        temperature: Some(63.0),
        mode: Some(PerformanceMode::Balanced),
        managed: None,
        connected: true,
        history: &history,
    };
    let width = u32::from(DISPLAY_WIDTH);
    let height = u32::from(DISPLAY_HEIGHT);
    let background = image::Rgb([36, 40, 53]);
    let empty = image::RgbImage::from_pixel(width, height, background);

    for kind in 1..15 {
        let mut widget = LcdWidget::new(kind);
        let [x, y, w, h] = lcd_widget_rect(&widget);
        let wider = resized_lcd_widget(
            [x, y, w, h],
            [1, 0],
            egui::vec2(9.0, 5.0),
            LCD_WIDGET_MIN_SIZE,
        );
        assert_eq!(wider[3], h);
        assert_eq!(wider[0..2], [x, y]);
        assert!(wider[2] > w, "kind {kind}");
        set_lcd_widget_rect(&mut widget, [110, 49, 41, 25]);
        assert_eq!(lcd_widget_rect(&widget), [110, 49, 41, 25]);
        let mut resized = empty.clone();
        draw_widget_overlay(&mut resized, &widget, &context);
        assert_ne!(resized, empty, "kind {kind}");
        assert_eq!(resized.get_pixel(110, 73), &background, "kind {kind}");
        for (px, py, pixel) in resized.enumerate_pixels() {
            if !(110..151).contains(&px) || !(49..74).contains(&py) {
                assert_eq!(*pixel, background, "kind {kind}");
            }
        }
    }
}

#[test]
fn graph_resize_anchors_edges_and_scales_corners() {
    let origin = [20, 10, 100, 50];
    assert_eq!(
        resized_lcd_widget(origin, [1, 0], egui::vec2(18.0, 20.0), LCD_GRAPH_MIN_SIZE),
        [20, 10, 118, 50]
    );
    assert_eq!(
        resized_lcd_widget(origin, [0, -1], egui::vec2(18.0, -7.0), LCD_GRAPH_MIN_SIZE),
        [20, 3, 100, 57]
    );
    assert_eq!(
        resized_lcd_widget(
            origin,
            [-1, -1],
            egui::vec2(-12.0, -6.0),
            LCD_GRAPH_MIN_SIZE
        ),
        [8, 4, 112, 56]
    );
    assert_eq!(
        resized_lcd_widget(origin, [1, 1], egui::vec2(-85.0, -55.0), LCD_GRAPH_MIN_SIZE),
        [20, 10, 88, 44]
    );
    assert_eq!(
        resized_lcd_widget(
            origin,
            [-1, -1],
            egui::vec2(-160.0, -80.0),
            LCD_GRAPH_MIN_SIZE
        ),
        [0, 0, 120, 60]
    );

    let full = [0, 0, u32::from(DISPLAY_WIDTH), u32::from(DISPLAY_HEIGHT)];
    let compact = resized_lcd_widget(full, [1, 1], egui::vec2(-44.0, -22.0), LCD_GRAPH_MIN_SIZE);
    let mut graph = LcdWidget::new(26);
    set_lcd_widget_rect(&mut graph, compact);
    assert!(lcd_graph_is_compact(&graph));
    assert_eq!(lcd_graph_rect(&graph), compact);
    assert_eq!(compact_graph_dimensions(&graph), [116, 58]);
    set_lcd_widget_rect(&mut graph, full);
    assert!(lcd_graph_fills_page(&graph));
    assert_eq!(lcd_graph_rect(&graph), full);
}

#[test]
fn all_graph_widgets_render_in_their_moved_selection_bounds() {
    let mut history = SensorHistory::default();
    for value in [28, 51, 48, 71, 66, 41] {
        history.push(SensorSample {
            cpu: Some(value),
            ram: Some(value),
            battery: Some(value),
            temp: Some(value),
            gpu: Some(value),
            gpu_temp: Some(value),
            net_rx: Some(f32::from(value) / 10.0),
            net_tx: Some(f32::from(value) / 30.0),
            disk: Some(value),
        });
    }
    let context = WidgetContext {
        temperature: None,
        mode: None,
        managed: None,
        connected: true,
        history: &history,
    };
    let width = u32::from(DISPLAY_WIDTH);
    let height = u32::from(DISPLAY_HEIGHT);
    let preview = egui::Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        egui::vec2(width as f32, height as f32),
    );
    let empty = image::RgbImage::from_pixel(width, height, image::Rgb([9, 12, 15]));
    for kind in 15..=26 {
        let mut widget = LcdWidget::new(kind);
        assert_eq!(widget_block_rect(preview, &widget), preview);
        widget.opts |= WIDGET_OPT_COMPACT | WIDGET_OPT_STATS;
        widget.canvas_size = Some(LCD_GRAPH_MIN_SIZE);
        widget.size_percent = Some(400);
        let [[left, right], [top, bottom]] = lcd_widget_position_limits(&widget);
        let [graph_width, graph_height] = compact_graph_dimensions(&widget);
        for (x, y, expected) in [
            (left, top, [0, 0, graph_width, graph_height]),
            (
                right,
                bottom,
                [
                    width - graph_width,
                    height - graph_height,
                    graph_width,
                    graph_height,
                ],
            ),
        ] {
            (widget.x, widget.y) = (x, y);
            for style in 0..=WIDGET_STYLE_MAX {
                widget.style = style;
                let mut image = empty.clone();
                draw_widget_overlay(&mut image, &widget, &context);
                let bounds = widget_block_rect(preview, &widget);
                assert_eq!(lcd_graph_rect(&widget), expected);
                assert_ne!(image, empty, "kind {kind}, style {style}");
                for (x, y, color) in image.enumerate_pixels() {
                    if !bounds.contains(egui::pos2(x as f32 + 0.5, y as f32 + 0.5)) {
                        assert_eq!(color, empty.get_pixel(x, y), "kind {kind}, style {style}");
                    }
                }
            }
        }
    }
}

#[test]
fn graph_card_uses_the_mockup_geometry() {
    let samples = vec![20_u8; HISTORY_SECS];
    let plot = graph_plot((DISPLAY_WIDTH.into(), DISPLAY_HEIGHT.into()), 100);
    assert_eq!((plot.gx, plot.gw, plot.gh, plot.bottom), (4, 152, 56, 71));
    let mut frame = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([0, 0, 0]),
    );
    let mut widget = LcdWidget::new(15);
    assert_eq!(
        (widget.scale, widget.style, widget.option),
        (1, 1, true),
        "una gráfica nueva arranca en Cinta con valores"
    );
    widget.style = 0;
    draw_graph(&mut frame, &widget, &samples, 100);
    let pixel = |x: u32, y: u32| frame.get_pixel(x, y).0;
    assert_eq!(
        &pixel(5, 5),
        &GRAPH_SOFT,
        "rótulo CPU apagado arriba a la izquierda"
    );
    assert_eq!(
        &pixel(156, 5),
        &[0, 0, 0],
        "el valor conserva margen derecho"
    );
    assert_eq!(
        &pixel(140, 5),
        &GRAPH_PEN,
        "valor claro arriba a la derecha"
    );
    // Umbral 80 % punteado y rejilla 50 %: 71 - 0.8 * 54 = 28 y 71 - 0.5 * 54 = 44.
    assert_eq!(&pixel(4, 28), &GRAPH_THRESH);
    assert_eq!(&pixel(6, 28), &[0, 0, 0]);
    assert_eq!(&pixel(4, 44), &GRAPH_GRID);
    assert_eq!(&pixel(5, 44), &[0, 0, 0]);
    assert_eq!(&pixel(4, 71), &GRAPH_BASE);
    assert_eq!(&pixel(155, 71), &GRAPH_BASE);
    // Serie plana al 20 %: y = 71 - round(0.2 * 54) = 60, con punto final de 3 x 3.
    assert_eq!(&pixel(10, 60), &GRAPH_PEN);
    assert_eq!(&pixel(154, 59), &GRAPH_PEN);

    let mut bars = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([0, 0, 0]),
    );
    widget.style = 2;
    draw_graph(&mut bars, &widget, &samples, 100);
    assert_eq!(&bars.get_pixel(6, 70).0, &GRAPH_PEN, "barra ancha de 3 px");
    assert_eq!(&bars.get_pixel(8, 70).0, &GRAPH_PEN);
    assert_eq!(
        &bars.get_pixel(9, 70).0,
        &[0, 0, 0],
        "aire de 2 px entre barras"
    );
    assert_eq!(&bars.get_pixel(11, 70).0, &GRAPH_PEN);
}

#[test]
fn sensor_history_keeps_fifteen_minutes_and_skips_gaps() {
    let mut history = SensorHistory::default();
    history.push(SensorSample::default());
    for value in 0..HISTORY_SECS {
        let value = (value % 100) as u8;
        history.push(SensorSample {
            cpu: Some(value),
            ram: Some(50),
            battery: Some(80),
            gpu: Some(value),
            ..SensorSample::default()
        });
    }
    assert_eq!(history.cpu.len(), HISTORY_SECS);
    let cpu = history.cpu.values();
    assert_eq!(cpu.first(), Some(&0));
    let last = ((HISTORY_SECS - 1) % 100) as u8;
    assert_eq!(cpu.last(), Some(&last));
    assert_eq!(history.ram.len(), HISTORY_SECS);
    assert_eq!(history.battery.len(), HISTORY_SECS);
    assert_eq!(history.gpu.len(), HISTORY_SECS);
    assert!(
        history.gpu_temp.is_empty() && history.net_rx.is_empty() && history.disk.is_empty(),
        "un sensor sin lectura no alarga el historial"
    );
}

#[test]
fn sensor_graph_window_covers_real_time_across_gaps() {
    let start = Instant::now();
    let mut history = SensorHistory::default();
    // 30 s con GPU, 120 s sin lectura y otros 10 s con GPU.
    for second in 0..160_u64 {
        let gpu = (!(30..150).contains(&second)).then_some(second as u8);
        history.push_at(
            start + Duration::from_secs(second),
            SensorSample {
                cpu: Some(1),
                gpu,
                ..SensorSample::default()
            },
        );
    }
    let now = start + Duration::from_secs(159);
    let last_minute = history.gpu.window(now, 60);
    assert_eq!(last_minute, (150..160).map(|s| s as u8).collect::<Vec<_>>());
    assert_eq!(history.cpu.window(now, 60).len(), 60);
    assert_eq!(history.gpu.window(now, 300).len(), 40);
}

#[test]
fn sensor_series_without_recent_samples_is_stale() {
    let start = Instant::now();
    let mut ring = SensorRing::<u8>::default();
    assert!(ring.is_stale(start));
    ring.push(start, Some(40));
    assert!(!ring.is_stale(start + Duration::from_secs(1)));
    ring.push(start + Duration::from_secs(1), None);
    assert!(ring.is_stale(start + SENSOR_STALE_AFTER));
}

#[test]
fn sensor_ring_drops_samples_older_than_the_history() {
    let start = Instant::now();
    let mut ring = SensorRing::<u8>::default();
    ring.push(start, Some(1));
    ring.push(start + Duration::from_secs(HISTORY_SECS as u64), None);
    assert!(ring.is_empty());
}

#[test]
fn worker_join_waits_for_finished_threads_and_respects_the_deadline() {
    let quick = thread::spawn(|| {});
    let (release, wait) = mpsc::channel::<()>();
    let stuck = thread::spawn(move || {
        let _ = wait.recv();
    });
    let started = Instant::now();
    let remaining = join_workers_with_deadline(vec![quick, stuck], Duration::from_millis(100));
    assert_eq!(remaining, 1);
    assert!(started.elapsed() < Duration::from_secs(2));
    release.send(()).unwrap();
    let done = thread::spawn(|| {});
    assert_eq!(
        join_workers_with_deadline(vec![done], Duration::from_secs(2)),
        0
    );
}

#[test]
fn image_reports_match_bs010_payload_size_and_terminal_flag() {
    let image = vec![0xA5; BMP_SIZE];
    let reports: Vec<_> = image_reports(&image).collect();
    assert_eq!(reports.len(), 39);
    assert_eq!(&reports[0][0..2], &[IMAGE_REPORT_ID, IMAGE_COMMAND]);
    assert_eq!(reports[0][3], 0);
    assert_eq!(
        u16::from_le_bytes(reports[0][6..8].try_into().unwrap()),
        1008
    );
    assert_eq!(&reports[0][8..1016], vec![0xA5; 1008]);
    assert_eq!(reports[38][3], 1);
    assert_eq!(
        u16::from_le_bytes(reports[38][4..6].try_into().unwrap()),
        38
    );
    assert_eq!(
        u16::from_le_bytes(reports[38][6..8].try_into().unwrap()),
        150
    );
    assert_eq!(&reports[38][8..158], vec![0xA5; 150]);
    assert_eq!(&reports[38][158..], &[0; REPORT_SIZE - 158]);
}

#[test]
fn all_ten_key_actions_and_signatures_roundtrip() {
    let mut bindings = default_key_bindings();
    for (index, binding) in bindings.iter_mut().enumerate() {
        binding.action = (index % 4) as u8;
        binding.signature_len = 64;
        binding.signature.copy_from_slice(&[index as u8 + 1; 64]);
    }
    let encoded = encode_key_bindings(&bindings);
    assert_eq!(encoded.len(), KEY_MAP_SIZE);
    assert_eq!(
        decode_key_bindings(&encoded).expect("mapa válido"),
        bindings
    );
}

#[test]
fn keyboard_color_payload_uses_hardware_slots_in_separate_rgb_blocks() {
    let colors: Vec<[u8; 3]> = (0..KEYBOARD_LED_COUNT)
        .map(|index| {
            let value = index as u8;
            [value, value.wrapping_add(1), value.wrapping_add(2)]
        })
        .collect();
    let data = keyboard_color_payload(&colors);
    assert_eq!(data.len(), KEYBOARD_LED_COUNT * 3);
    let mut assigned = [false; KEYBOARD_LED_COUNT];
    for (&slot, color) in crate::keyboard::VOYAGER_LED_SLOTS.iter().zip(&colors) {
        assert!(!assigned[slot]);
        assigned[slot] = true;
        for channel in 0..3 {
            assert_eq!(data[channel * KEYBOARD_LED_COUNT + slot], color[channel]);
        }
    }
    for (scan, extended, slot) in [
        (0x01, false, 41),
        (0x1E, false, 4),
        (0x11, false, 26),
        (0x39, false, 44),
        (0x57, false, 68),
        (0x4B, true, 80),
        (0x49, true, 82),
        (0x50, true, 81),
        (0x4D, true, 79),
    ] {
        let key = crate::keyboard::key_index_for_scan_code(scan, extended).unwrap();
        let mut frame = [[0, 0, 0]; KEYBOARD_LED_COUNT];
        frame[key] = [23, 67, 109];
        let data = keyboard_color_payload(&frame);
        for (channel, value) in [23, 67, 109].into_iter().enumerate() {
            let block = &data[channel * KEYBOARD_LED_COUNT..(channel + 1) * KEYBOARD_LED_COUNT];
            assert_eq!(block[slot], value);
            assert_eq!(block.iter().filter(|&&value| value != 0).count(), 1);
        }
    }
    assert_eq!(data[50], data[49]);
    assert_eq!(data[122], colors[70][0]);
    assert!(
        keyboard_color_payload(&[[0; 3]; KEYBOARD_LED_COUNT])
            .iter()
            .all(|&value| value == 0)
    );
}

#[test]
fn keyboard_color_chunks_split_without_losing_bytes() {
    let colors = vec![[10, 20, 30]; KEYBOARD_LED_COUNT];
    let data = keyboard_color_payload(&colors);
    let chunks = keyboard_data_chunks(&data);

    assert_eq!(chunks[0].len(), KEYBOARD_PACKET_SIZE - 8);
    assert!(
        chunks[1..chunks.len() - 1]
            .iter()
            .all(|chunk| chunk.len() == KEYBOARD_PACKET_SIZE - 4)
    );
    let joined: Vec<u8> = chunks
        .iter()
        .flat_map(|chunk| chunk.iter().copied())
        .collect();
    assert_eq!(joined, data);
}

#[test]
fn fixed_signatures_use_the_real_first_and_second_rows() {
    let mut bindings = default_key_bindings();
    ensure_default_key_signatures(&mut bindings);

    for (index, binding) in bindings.iter().enumerate() {
        let expected = bar_key_signature(index);
        assert_eq!(usize::from(binding.signature_len), expected.len());
        assert_eq!(&binding.signature[..expected.len()], expected.as_slice());
    }
    assert_eq!(bindings[0].action, 1);
    assert_eq!(bindings[2].action, 3);
}

#[test]
fn key_extras_roundtrip_keeps_custom_colors() {
    let mut extras = std::array::from_fn(|_| KeyExtra::default());
    extras[0].color = [12, 34, 56];
    extras[0].color_custom = true;
    extras[9].color = [200, 100, 50];

    let encoded = encode_key_extras(&extras).expect("colores codificados");
    let decoded = decode_key_extras(&encoded).expect("colores leídos");
    assert_eq!(decoded, extras);
}

#[test]
fn s_key_color_packets_keep_both_arrows_independent_between_s5_and_s6() {
    let colors: [[u8; 3]; KEY_COUNT] =
        std::array::from_fn(|index| [index as u8, index as u8 + 10, index as u8 + 20]);
    let arrows = [[90, 91, 92], [93, 94, 95]];
    let (first, second) = s_key_color_payloads(&colors, arrows);
    let first_packet = s_key_color_packet(0, &first);
    let second_packet = s_key_color_packet(1, &second);

    assert_eq!(&first_packet[..4], &[0x03, 0x06, 0x00, 18]);
    assert_eq!(
        &first_packet[4..19],
        colors[..5]
            .iter()
            .flat_map(|color| color.iter().copied())
            .collect::<Vec<_>>()
    );
    assert_eq!(&first_packet[19..22], &[90, 91, 92]);
    assert_eq!(&second_packet[..4], &[0x03, 0x06, 0x01, 18]);
    assert_eq!(&second_packet[4..7], &[93, 94, 95]);
    assert_eq!(
        &second_packet[7..22],
        colors[5..]
            .iter()
            .flat_map(|color| color.iter().copied())
            .collect::<Vec<_>>()
    );
}

#[test]
fn s_key_defaults_use_full_brightness_and_keep_custom_colors() {
    let mut extra = KeyExtra::default();
    for action in 0..=18 {
        let auto = effective_s_key_color(&extra, action);
        assert_eq!(auto.into_iter().max(), Some(255));
    }
    assert_eq!(effective_s_key_color(&extra, 1), [116, 255, 175]);
    for preset in COLOR_PRESETS {
        assert_eq!(s_key_default_color(preset).into_iter().max(), Some(255));
    }

    extra.color = [12, 34, 56];
    extra.color_custom = true;
    assert_eq!(effective_s_key_color(&extra, 3), [12, 34, 56]);
}

#[test]
fn bar_preview_brackets_stay_inside_the_key_rect() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(40.0, 46.0));
    let brackets = bar_key_outline(rect.center(), rect.width() / 2.0, rect.height() / 2.0, 0.0);
    assert_eq!(brackets[0].len(), 4);
    assert_eq!(brackets[1].len(), 4);
    for point in brackets.iter().flatten() {
        assert!(rect.contains(*point));
    }
    assert!(brackets[0][0].x > rect.left() && brackets[0][0].x < rect.center().x);
    assert!((brackets[0][0].y - rect.top()).abs() < 0.01);
    assert!((brackets[0][1].x - rect.left()).abs() < 0.01);
    assert!((brackets[0][1].y - rect.top()).abs() > 5.0);
    assert!((brackets[1][2].x - rect.right()).abs() < 0.01);
}

#[test]
fn legacy_key_extras_keep_colors_and_discard_removed_fields() {
    let mut extras = std::array::from_fn(|_| KeyExtra::default());
    extras[0].color = [1, 2, 3];
    extras[0].color_custom = true;
    let mut legacy = b"VEXT".to_vec();
    for extra in &extras {
        legacy.extend_from_slice(&extra.color);
        legacy.push(u8::from(extra.color_custom));
        legacy.push(14);
        legacy.extend_from_slice(&0_u16.to_le_bytes());
        legacy.extend_from_slice(&0_u16.to_le_bytes());
        legacy.extend_from_slice(&0_u32.to_le_bytes());
        legacy.extend_from_slice(&0_u16.to_le_bytes());
        legacy.extend_from_slice(&[0; 9]);
        legacy.extend_from_slice(&0_u16.to_le_bytes());
        legacy.extend_from_slice(&0_u16.to_le_bytes());
    }

    assert_eq!(
        decode_key_extras(&legacy).expect("formato anterior"),
        extras
    );
}

fn bar_test_values(indices: &[u16]) -> Vec<HidControlValue> {
    let mut values = vec![HidControlValue {
        data_index: 0,
        raw_value: 7,
    }];
    values.extend(indices.iter().map(|index| HidControlValue {
        data_index: *index,
        raw_value: 1,
    }));
    values
}

#[test]
fn bar_positions_cover_all_ten_s_keys() {
    for index in 0..KEY_COUNT {
        let (second_row, position) = bar_key_position(index);
        assert_eq!(bar_key_for_position(second_row, position), Some(index));
        assert_eq!(
            bar_key_signature(index).len(),
            if second_row { 16 } else { 8 }
        );
    }
}

#[test]
fn bar_press_decodes_first_and_second_row() {
    let idle = bar_test_values(&[]);
    for (position, index) in [(3_u16, 0_usize), (4, 1), (5, 2), (6, 3), (7, 4)] {
        assert_eq!(
            decode_bar_press(Some(&idle), &bar_test_values(&[position])),
            Some(BarInput::Key(index))
        );
    }
    let row_held = bar_test_values(&[BAR_ROW_INDEX]);
    for (position, index) in [(4_u16, 5_usize), (5, 6), (6, 7), (7, 8), (8, 9)] {
        assert_eq!(
            decode_bar_press(Some(&row_held), &bar_test_values(&[2, position])),
            Some(BarInput::Key(index))
        );
    }
    assert_eq!(
        decode_bar_press(Some(&row_held), &bar_test_values(&[3])),
        Some(BarInput::Key(0))
    );
}

#[test]
fn bar_press_decodes_physical_arrows() {
    let idle = bar_test_values(&[]);
    assert_eq!(
        decode_bar_press(Some(&idle), &bar_test_values(&[8])),
        Some(BarInput::PreviousPage)
    );
    assert_eq!(
        decode_bar_press(Some(&idle), &bar_test_values(&[2, 3])),
        Some(BarInput::NextPage)
    );
}

#[test]
fn bar_press_needs_a_single_rising_position_after_the_baseline() {
    assert_eq!(decode_bar_press(None, &bar_test_values(&[3])), None);
    let idle = bar_test_values(&[]);
    assert_eq!(
        decode_bar_press(Some(&idle), &bar_test_values(&[4, 5])),
        None
    );
    assert_eq!(
        decode_bar_press(Some(&bar_test_values(&[4])), &bar_test_values(&[4])),
        None
    );
}

#[test]
fn lcd_profile_roundtrips_pages_widgets_and_rotation() {
    let profile = LcdProfile {
        pages: vec![
            LcdPage {
                color: [16, 48, 96],
                image_path: r"C:\fondos\voyager.png".to_owned(),
                widgets: vec![
                    LcdWidget {
                        kind: 3,
                        x: 30,
                        y: 70,
                        scale: 3,
                        size_percent: None,
                        canvas_size: None,
                        seconds: false,
                        option: false,
                        meridiem: false,
                        style: 0,
                        opts: 0,
                        param: 80,
                        text: String::new(),
                    },
                    LcdWidget {
                        kind: 1,
                        x: 50,
                        y: 20,
                        scale: 2,
                        size_percent: None,
                        canvas_size: None,
                        seconds: true,
                        option: true,
                        meridiem: true,
                        style: 0,
                        opts: 0,
                        param: 80,
                        text: String::new(),
                    },
                ],
            },
            LcdPage::default(),
        ],
        rotate: true,
        rotate_secs: 15,
    };
    let encoded = encode_lcd_profile(&profile).expect("perfil válido");
    assert_eq!(decode_lcd_profile(&encoded).expect("perfil leído"), profile);
}

#[test]
fn lcd_profile_legacy_v1_migrates_to_default_layout() {
    let path = r"C:\viejo.bmp";
    let mut data = b"VLCD\x01".to_vec();
    data.push(2);
    data.extend_from_slice(&[10, 20, 30]);
    data.extend_from_slice(&(path.len() as u32).to_le_bytes());
    data.extend_from_slice(path.as_bytes());
    let decoded = decode_lcd_profile(&data).expect("perfil v1 legible");
    assert_eq!(decoded.pages.len(), 1);
    let page = &decoded.pages[0];
    assert_eq!(page.color, [10, 20, 30]);
    assert_eq!(
        page.widgets,
        vec![LcdWidget {
            kind: 4,
            x: 50,
            y: 50,
            scale: 2,
            size_percent: None,
            canvas_size: None,
            seconds: false,
            option: true,
            meridiem: false,
            style: 0,
            opts: 0,
            param: 80,
            text: String::new(),
        }]
    );
    assert_eq!(page.image_path, path);
    assert_eq!(
        (decoded.rotate, decoded.rotate_secs),
        (false, LcdProfile::default().rotate_secs)
    );
}

#[test]
fn lcd_profile_rejects_invalid_widget_layout_and_corrupt_path_length() {
    let mut profile = LcdProfile::default();
    profile.pages[0].widgets.push(LcdWidget {
        kind: LCD_WIDGET_KIND_MAX + 1,
        x: 50,
        y: 50,
        scale: 2,
        size_percent: None,
        canvas_size: None,
        seconds: false,
        option: false,
        meridiem: false,
        style: 0,
        opts: 0,
        param: 80,
        text: String::new(),
    });
    assert!(encode_lcd_profile(&profile).is_err());

    profile.pages[0].widgets[0].kind = 1;
    profile.pages[0].widgets[0].scale = 0;
    assert!(encode_lcd_profile(&profile).is_err());
    profile.pages[0].widgets[0].scale = 2;

    let mut encoded = encode_lcd_profile(&profile).expect("perfil válido");
    let path_offset = encoded.len() - 4; // la ruta va al final de la página
    encoded[path_offset] = 0xFF; // largo de ruta de la imagen
    assert!(decode_lcd_profile(&encoded).is_err());

    let mut encoded = encode_lcd_profile(&profile).expect("perfil válido");
    encoded[12] = LCD_MAX_WIDGETS as u8 + 1;
    assert!(decode_lcd_profile(&encoded).is_err());
}

#[test]
fn indexed_hid_signature_survives_save_and_reload() {
    let mut bindings = default_key_bindings();
    for binding in &mut bindings {
        binding.signature_len = 0;
        binding.signature = [0; 64];
    }
    let signature = encode_hid_data_signal(1, 8, 1);
    bindings[0].signature_len = signature.len() as u8;
    bindings[0].signature[..signature.len()].copy_from_slice(&signature);
    let loaded =
        decode_key_bindings(&encode_key_bindings(&bindings)).expect("firma indexada válida");
    assert_eq!(loaded[0].signature_len, signature.len() as u8);
    assert_eq!(&loaded[0].signature[..signature.len()], &signature);

    bindings[0].signature_len = 1;
    let loaded = decode_key_bindings(&encode_key_bindings(&bindings))
        .expect("una firma inválida no descarta la acción");
    assert_eq!(loaded[0].action, bindings[0].action);
    assert_eq!(loaded[0].signature_len, 0);
    assert_eq!(loaded[0].signature, [0; 64]);
}

#[test]
fn previous_eight_key_map_migrates_without_losing_assignments() {
    let mut previous = default_key_bindings();
    for (index, binding) in previous[..8].iter_mut().enumerate() {
        binding.signature_len = 2;
        binding.signature[..2].copy_from_slice(&[0x01, index as u8 + 1]);
    }
    let previous_map = encode_key_bindings(&previous)[..8 * KEY_BINDING_SIZE].to_vec();
    let migrated = decode_key_bindings(&previous_map).expect("mapa S1–S8 válido");
    assert_eq!(&migrated[..8], &previous[..8]);
    assert!(
        migrated[8..]
            .iter()
            .all(|binding| binding.action == 0 && binding.signature_len == 0)
    );
}

#[test]
fn legacy_three_key_map_migrates_and_keeps_s4_to_s10_defaults() {
    let mut legacy = vec![0; 3 * 65];
    for index in 0..3 {
        let start = index * 65;
        legacy[start] = 4;
        legacy[start + 1..start + 5].copy_from_slice(&[1, index as u8, 3, 4]);
    }
    let migrated = decode_key_bindings(&legacy).expect("mapa anterior válido");
    assert_eq!(migrated[0].action, 1);
    assert_eq!(migrated[1].action, 2);
    assert_eq!(migrated[2].action, 3);
    assert_eq!(migrated[3].action, ACTION_COOLING);
    assert_eq!(migrated[4].action, 11);
    assert!(migrated[5..].iter().all(|binding| binding.action == 0));
    assert!(
        migrated[..3]
            .iter()
            .all(|binding| binding.signature_len == 4)
    );
}

#[test]
fn key_map_rejects_invalid_actions_and_keeps_duplicate_signatures() {
    let mut bindings = default_key_bindings();
    let mut encoded = encode_key_bindings(&bindings);
    encoded[0] = ACTION_CHILL + 1;
    assert!(decode_key_bindings(&encoded).is_err());

    bindings[0].signature_len = 4;
    bindings[1].signature_len = 4;
    bindings[0].signature[..4].copy_from_slice(&[1, 2, 3, 4]);
    bindings[1].signature[..4].copy_from_slice(&[1, 2, 3, 4]);
    let decoded = decode_key_bindings(&encode_key_bindings(&bindings))
        .expect("las firmas duplicadas no descartan las acciones");
    assert_eq!(decoded[0].action, bindings[0].action);
    assert_eq!(decoded[1].action, bindings[1].action);
    assert_eq!(decoded[0].signature[..4], bindings[0].signature[..4]);
    assert_eq!(decoded[1].signature[..4], bindings[1].signature[..4]);
}

#[test]
fn default_s1_to_s3_actions_select_quiet_balanced_and_extreme() {
    let bindings = default_key_bindings();
    let selected = bindings[..3]
        .iter()
        .map(|binding| mode_for_action(binding.action).map(PerformanceMode::value))
        .collect::<Vec<_>>();
    assert_eq!(selected, [Some(0x80), Some(0x00), Some(0x10)]);
    assert_eq!(mode_for_action(11).map(PerformanceMode::value), Some(0xA0));
    // S4 activa Enfriamiento, que no es un modo directo del EC, y S5 el perfil Extra.
    assert_eq!(bindings[3].action, ACTION_COOLING);
    assert!(mode_for_action(ACTION_COOLING).is_none());
    assert_eq!(bindings[4].action, 11);
    assert!(bindings[5..].iter().all(|binding| binding.action == 0));
    assert!(bindings.iter().all(|binding| binding.signature_len == 0));
}

#[test]
fn default_actions_do_not_assume_physical_hid_codes() {
    let bindings = default_key_bindings();
    assert!(bindings.iter().all(|binding| binding.signature_len == 0));
}

#[test]
fn hid_data_signature_encodes_report_id_index_and_value() {
    assert_eq!(
        encode_hid_data_signal(1, 0x1234, 0xA1B2_C3D4),
        [0xD1, 1, 0x34, 0x12, 0xD4, 0xC3, 0xB2, 0xA1]
    );
}

#[cfg(windows)]
#[test]
fn raw_input_consumer_reports_preserve_unknown_data_for_diagnostics() {
    let data_offset = 24;
    let mut raw = vec![0_u8; data_offset + 8 + 2 * 64];
    raw[data_offset..data_offset + 4].copy_from_slice(&64_u32.to_le_bytes());
    raw[data_offset + 4..data_offset + 8].copy_from_slice(&2_u32.to_le_bytes());
    raw[data_offset + 8] = 0x01;
    raw[data_offset + 9] = 0x03;
    raw[data_offset + 8 + 64] = 0x01;
    raw[data_offset + 9 + 64] = 0x00;

    let reports = raw_hid_reports(&raw, data_offset).expect("dos reportes RAW HID");
    assert_eq!(reports.len(), 2);
    assert_eq!(&reports[0][..2], &[0x01, 0x03]);
    assert_eq!(&reports[1][..2], &[0x01, 0x00]);
    assert_eq!(raw_hid_reports(&raw[..raw.len() - 1], data_offset), None);
}

#[cfg(windows)]
#[test]
fn raw_keyboard_event_decodes_extended_press_and_release() {
    let offset = std::mem::size_of::<RawInputHeader>();
    let mut raw = vec![0_u8; offset + std::mem::size_of::<RawKeyboard>()];
    raw[..4].copy_from_slice(&1_u32.to_le_bytes());
    let mut keyboard = RawKeyboard {
        make_code: 0x4B,
        flags: 2,
        reserved: 0,
        virtual_key: 0x25,
        message: 0x0100,
        extra_information: 0,
    };
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (&keyboard as *const RawKeyboard).cast::<u8>(),
            std::mem::size_of::<RawKeyboard>(),
        )
    };
    raw[offset..].copy_from_slice(bytes);
    assert_eq!(raw_keyboard_event(&raw, offset), Some((0x4B, true, true)));
    keyboard.flags |= 1;
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (&keyboard as *const RawKeyboard).cast::<u8>(),
            std::mem::size_of::<RawKeyboard>(),
        )
    };
    raw[offset..].copy_from_slice(bytes);
    assert_eq!(raw_keyboard_event(&raw, offset), Some((0x4B, true, false)));
}

#[cfg(windows)]
#[test]
fn raw_keyboard_press_ignores_repeat_until_release() {
    assert!(raw_keyboard_pressed(usize::MAX, 0x1E, false, true));
    assert!(!raw_keyboard_pressed(usize::MAX, 0x1E, false, true));
    assert!(!raw_keyboard_pressed(usize::MAX, 0x1E, false, false));
    assert!(raw_keyboard_pressed(usize::MAX, 0x1E, false, true));
    assert!(!raw_keyboard_pressed(usize::MAX, 0x1E, false, false));
}

#[cfg(windows)]
#[test]
fn raw_hid_reports_use_the_report_size_supplied_by_windows() {
    let data_offset = 24;
    let report_size = 32;
    let mut raw = vec![0_u8; data_offset + 8 + 2 * report_size];
    raw[data_offset..data_offset + 4].copy_from_slice(&(report_size as u32).to_le_bytes());
    raw[data_offset + 4..data_offset + 8].copy_from_slice(&2_u32.to_le_bytes());
    raw[data_offset + 8] = 0xA1;
    raw[data_offset + 8 + report_size] = 0xB2;

    let reports = raw_hid_reports(&raw, data_offset).expect("dos informes de 32 bytes");

    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0].len(), report_size);
    assert_eq!(reports[0][0], 0xA1);
    assert_eq!(reports[1][0], 0xB2);
}

#[test]
fn lcd_test_pattern_is_a_valid_bmp_with_four_oriented_quadrants() {
    let bmp = test_pattern_bmp();
    validate_bmp(&bmp).expect("patrón BMP válido");
    let rgb = bmp_to_rgb(&bmp).expect("patrón BMP previsualizable");
    let pixel = |x: usize, y: usize| {
        let offset = (y * usize::from(DISPLAY_WIDTH) + x) * 3;
        [rgb[offset], rgb[offset + 1], rgb[offset + 2]]
    };
    assert_eq!(pixel(20, 20), [255, 0, 0]);
    assert_eq!(pixel(140, 20), [0, 255, 0]);
    assert_eq!(pixel(20, 60), [0, 0, 255]);
    assert_eq!(pixel(140, 60), [255, 255, 255]);
}

#[test]
fn image_fitting_preserves_aspect_ratio_and_centers_on_black() {
    let mut source = image::RgbaImage::from_pixel(10, 20, image::Rgba([255, 0, 0, 255]));
    for y in 10..20 {
        for x in 0..10 {
            source.put_pixel(x, y, image::Rgba([0, 0, 255, 255]));
        }
    }
    let fitted = fit_image_to_lcd(&source);
    assert_eq!(fitted.dimensions(), (160, 80));
    assert_eq!(fitted.get_pixel(20, 40).0, [0, 0, 0]);
    assert_eq!(fitted.get_pixel(80, 20).0, [255, 0, 0]);
    assert_eq!(fitted.get_pixel(80, 60).0, [0, 0, 255]);

    let bmp = rgb_image_to_bmp(&fitted);
    validate_bmp(&bmp).expect("BMP de salida válido");
}

#[test]
fn image_import_decodes_png_jpeg_and_bmp() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        32,
        16,
        image::Rgb([20, 120, 220]),
    ));
    for (extension, format) in [
        ("png", image::ImageFormat::Png),
        ("jpg", image::ImageFormat::Jpeg),
        ("bmp", image::ImageFormat::Bmp),
    ] {
        let mut encoded = std::io::Cursor::new(Vec::new());
        source
            .write_to(&mut encoded, format)
            .expect("codificación de muestra");
        let path = std::env::temp_dir().join(format!(
            "voyager-control-{}.{extension}",
            std::process::id()
        ));
        std::fs::write(&path, encoded.into_inner()).expect("escribir muestra temporal");
        let result = image_file_to_bmp(path.to_str().expect("ruta UTF-8"));
        let _ = std::fs::remove_file(&path);
        let bmp = result.expect("formato de imagen admitido");
        validate_bmp(&bmp).expect("BMP LCD válido");
        assert_eq!(bmp.len(), BMP_SIZE);
    }
}

#[test]
fn animated_gif_import_preserves_frames_and_delays() {
    let gif = [
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0xFF, 0xFF,
        0xFF, 0x00, 0x00, 0x00, 0x21, 0xF9, 0x04, 0x00, 0x32, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x21, 0xF9, 0x04,
        0x00, 0x64, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
        0x02, 0x02, 0x4C, 0x01, 0x00, 0x3B,
    ];
    let path = std::env::temp_dir().join(format!("voyager-control-{}.gif", std::process::id()));
    std::fs::write(&path, gif).expect("escribir GIF temporal");
    let path_str = path.to_str().expect("ruta UTF-8");
    let result = image_file_frames(path_str, u32::MAX);
    let preview = image_file_frames(path_str, 1);
    let _ = std::fs::remove_file(&path);
    let frames = result.expect("GDI+ debe leer el GIF");
    let preview = preview.expect("GDI+ debe leer el primer cuadro");
    assert_eq!(frames.len(), 2);
    assert_eq!(preview.as_slice(), &frames[..1]);
    assert_eq!(frames[0].1, Duration::from_millis(500));
    assert_eq!(frames[1].1, Duration::from_secs(1));
    let frame_pixel = |frame: &[u8]| {
        let rgb = bmp_to_rgb(frame).expect("vista previa GIF RGB");
        let offset = (40 * usize::from(DISPLAY_WIDTH) + 80) * 3;
        [rgb[offset], rgb[offset + 1], rgb[offset + 2]]
    };
    assert_ne!(
        frame_pixel(&frames[0].0),
        frame_pixel(&frames[1].0),
        "GDI+ debe devolver un color distinto por cuadro"
    );
    for (frame, _) in frames {
        validate_bmp(&frame).expect("cuadro GIF convertido a BMP válido");
    }

    let single_path =
        std::env::temp_dir().join(format!("voyager-control-single-{}.gif", std::process::id()));
    std::fs::write(&single_path, &gif[..42]).expect("escribir GIF de un cuadro");
    let single = image_file_frames(single_path.to_str().expect("ruta UTF-8"), u32::MAX);
    let _ = std::fs::remove_file(&single_path);
    let single = single.expect("GDI+ debe leer el GIF de un cuadro");
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].1, Duration::from_millis(500));
    validate_bmp(&single[0].0).expect("cuadro GIF único convertido a BMP válido");
}

#[test]
fn widget_overlay_keeps_the_gif_background() {
    let background = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb([18, 42, 66]),
    );
    let background = rgb_image_to_bmp(&background);
    let page = LcdPage {
        color: [0, 0, 0],
        image_path: String::new(),
        widgets: vec![LcdWidget {
            kind: 1,
            x: 50,
            y: 50,
            scale: 2,
            size_percent: None,
            canvas_size: None,
            seconds: false,
            option: false,
            meridiem: false,
            style: 0,
            opts: 0,
            param: 80,
            text: String::new(),
        }],
    };
    let history = SensorHistory::default();
    let context = WidgetContext {
        temperature: None,
        mode: None,
        managed: None,
        connected: false,
        history: &history,
    };
    let output = page_frame_over_bmp(&page, &background, &context);
    validate_bmp(&output).expect("widget sobre el GIF produce un BMP válido");
    let rgb = bmp_to_rgb(&output).expect("vista previa del widget RGB");
    assert_eq!(&rgb[..3], &[18, 42, 66]);
}

#[test]
fn hsv_helpers_match_known_colors() {
    assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), [255, 0, 0]);
    assert_eq!(hsv_to_rgb(1.0 / 3.0, 1.0, 1.0), [0, 255, 0]);
    assert_eq!(hsv_to_rgb(2.0 / 3.0, 1.0, 1.0), [0, 0, 255]);
    assert_eq!(hsv_to_rgb(0.5, 1.0, 1.0), [0, 255, 255]);
    assert_eq!(hsv_to_rgb(0.25, 0.0, 1.0), [255, 255, 255]);
    assert_eq!(hsv_to_rgb(0.75, 0.0, 0.0), [0, 0, 0]);

    let (hue, saturation, value) = rgb_to_hsv(255, 0, 0);
    assert!((hue - 0.0).abs() < 1e-4 && saturation > 0.999 && value > 0.999);
    let (hue, _, _) = rgb_to_hsv(0, 255, 0);
    assert!((hue - 1.0 / 3.0).abs() < 1e-4);
    let (hue, _, _) = rgb_to_hsv(0, 0, 255);
    assert!((hue - 2.0 / 3.0).abs() < 1e-4);
    let (_, saturation, value) = rgb_to_hsv(128, 128, 128);
    assert!(saturation <= 0.001 && (value - 128.0 / 255.0).abs() < 1e-4);
}

#[test]
fn hsv_roundtrip_preserves_palette_colors() {
    for preset in COLOR_PRESETS {
        let (hue, saturation, value) = rgb_to_hsv(preset[0], preset[1], preset[2]);
        let again = hsv_to_rgb(hue, saturation, value);
        for channel in 0..3 {
            let delta = again[channel].abs_diff(preset[channel]);
            assert!(delta <= 1, "{preset:?} volvió como {again:?}");
        }
    }
}

#[test]
fn corner_inset_matches_a_rounded_corner() {
    assert_eq!(corner_inset(8.0, 8.0), 0.0);
    assert_eq!(corner_inset(8.0, 20.0), 0.0);
    assert!((corner_inset(8.0, 4.0) - (8.0 - 48.0_f32.sqrt())).abs() < 1e-4);
    assert!((corner_inset(8.0, 0.0) - 8.0).abs() < 1e-4);
}

#[test]
fn active_profile_widget_uses_the_managed_mode_color_and_name() {
    let history = SensorHistory::default();
    let render = |managed: Option<&'static ManagedMode>, style: u8| {
        let context = WidgetContext {
            temperature: None,
            mode: Some(managed.map_or(PerformanceMode::Balanced, |mode| mode.fans)),
            managed,
            connected: true,
            history: &history,
        };
        let mut frame = image::RgbImage::from_pixel(
            u32::from(DISPLAY_WIDTH),
            u32::from(DISPLAY_HEIGHT),
            image::Rgb([0, 0, 0]),
        );
        draw_profile_widget(&mut frame, &context, style, 100, 80, 40);
        frame
    };
    // Estilo Cuadro: el recuadro toma el color del modo administrado, no el del modo del EC.
    assert_eq!(render(Some(&COOLING), 6).get_pixel(80, 40).0, COOLING_RGB);
    assert_eq!(render(Some(&CHILL), 6).get_pixel(80, 40).0, CHILL_RGB);
    assert_eq!(
        render(None, 6).get_pixel(80, 40).0,
        mode_rgb(Some(PerformanceMode::Balanced))
    );
    // Estilo Color: el texto usa el color del modo administrado.
    let chill_text = render(Some(&CHILL), 3);
    assert!(chill_text.pixels().any(|pixel| pixel.0 == CHILL_RGB));
    assert!(
        !chill_text
            .pixels()
            .any(|pixel| pixel.0 == mode_rgb(Some(PerformanceMode::Quiet)))
    );
}

#[test]
fn bar_bounce_filters_the_second_edge_of_one_touch() {
    let start = Instant::now();
    let previous = Some((FIRMWARE_MODE_KEY, start));
    // Captura física de S5: el segundo flanco llega unos 190 ms después del primero.
    assert!(is_bar_bounce(
        previous,
        FIRMWARE_MODE_KEY,
        start + Duration::from_millis(191)
    ));
    assert!(!is_bar_bounce(
        previous,
        FIRMWARE_MODE_KEY,
        start + BAR_PRESS_DEBOUNCE
    ));
    assert!(!is_bar_bounce(
        previous,
        3,
        start + Duration::from_millis(50)
    ));
    assert!(!is_bar_bounce(None, FIRMWARE_MODE_KEY, start));
}

#[test]
fn s5_reasserts_every_thermal_action_and_ignores_the_rest() {
    let target = |action| thermal_target_for_action(action).map(PerformanceMode::value);
    assert_eq!(target(1), Some(0x80));
    assert_eq!(target(2), Some(0x00));
    assert_eq!(target(3), Some(0x10));
    assert_eq!(target(11), Some(0xA0));
    assert_eq!(target(ACTION_COOLING), Some(0x10));
    assert_eq!(target(ACTION_CHILL), Some(0x80));
    assert_eq!(target(0), None);
    assert_eq!(target(14), None);
    let start = Instant::now();
    let reassert = ModeReassert::new(PerformanceMode::Quiet, start);
    assert!(reassert.next_check < reassert.until && reassert.until < reassert.ignore_until);
}

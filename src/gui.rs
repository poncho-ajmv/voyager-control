use super::*;
use crate::platform::{
    WindowRect, WorkArea,
    actions::*,
    desktop::{autostart_is_enabled, set_autostart, work_area_for_rect},
    input::*,
    raw_input::*,
    resume::*,
};
use crate::{
    i18n::Language,
    platform::instance::GuiInstance,
    platform::{gpu::GpuReader, network::NetReader, sensors::*},
};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

/// Tiempo durante el que un aviso importante no se reemplaza por confirmaciones del worker.
const STATUS_WARNING_HOLD: Duration = Duration::from_secs(8);

const BASE0: Color32 = Color32::from_rgb(14, 18, 23);
const BASE1: Color32 = Color32::from_rgb(25, 32, 40);
const BASE2: Color32 = Color32::from_rgb(31, 40, 49);
const BASE3: Color32 = Color32::from_rgb(17, 23, 29);
const BASE4: Color32 = Color32::from_rgb(52, 67, 77);
const ACCENT: Color32 = Color32::from_rgb(246, 190, 0);
const BASE5: Color32 = Color32::from_rgb(232, 238, 244);
const BASE6: Color32 = Color32::from_rgb(134, 149, 163);
const GOOD: Color32 = Color32::from_rgb(92, 202, 139);
const BAD: Color32 = Color32::from_rgb(234, 106, 90);
const BASE7: Color32 = Color32::from_rgb(84, 70, 16);
static DARK_THEME: AtomicBool = AtomicBool::new(true);
static UI_LANGUAGE: AtomicU8 = AtomicU8::new(0);

fn current_language() -> Language {
    Language::from_u8(UI_LANGUAGE.load(Ordering::Relaxed)).unwrap_or(Language::Spanish)
}

fn tr_text(text: &str) -> String {
    current_language().tr_dynamic(text)
}

fn rich_text(text: impl Into<String>) -> RichText {
    let text = text.into();
    RichText::new(current_language().tr_dynamic(&text))
}

fn plain_text(text: impl Into<String>) -> RichText {
    RichText::new(text.into())
}

fn profile_name_text(name: &str) -> RichText {
    if name.eq_ignore_ascii_case(crate::profiles::DEFAULT_PROFILE_NAME) {
        rich_text(name)
    } else {
        plain_text(name)
    }
}

fn theme_color(dark: Color32, light: Color32) -> Color32 {
    if DARK_THEME.load(Ordering::Relaxed) {
        dark
    } else {
        light
    }
}

fn bg() -> Color32 {
    theme_color(BASE0, Color32::from_rgb(245, 246, 248))
}

fn panel() -> Color32 {
    theme_color(BASE1, Color32::WHITE)
}

fn panel_alt() -> Color32 {
    theme_color(BASE2, Color32::from_rgb(237, 240, 243))
}

fn console() -> Color32 {
    theme_color(BASE3, Color32::from_rgb(231, 235, 239))
}

fn line() -> Color32 {
    theme_color(BASE4, Color32::from_rgb(204, 211, 218))
}

fn text() -> Color32 {
    theme_color(BASE5, Color32::from_rgb(26, 32, 38))
}

fn muted() -> Color32 {
    theme_color(BASE6, Color32::from_rgb(96, 108, 120))
}

fn accent_text() -> Color32 {
    theme_color(ACCENT, Color32::from_rgb(122, 85, 0))
}

fn success_text() -> Color32 {
    theme_color(GOOD, Color32::from_rgb(22, 125, 65))
}

fn error_text() -> Color32 {
    theme_color(BAD, Color32::from_rgb(163, 39, 39))
}

fn selected_row() -> Color32 {
    theme_color(BASE7, Color32::from_rgb(255, 239, 174))
}
const TRAY_UNAVAILABLE_MESSAGE: &str =
    "No se pudo crear el icono de la bandeja; la ventana permanecerá visible.";
const KEYBOARD_RETRY_INTERVAL: Duration = Duration::from_secs(2);
const GPU_RETRY_INTERVAL: Duration = Duration::from_secs(15);
const EXTRA_MODE_HELP: &str = "Extra activa el perfil Usuario de la BIOS.";

const BAR_REPORT_ID: u8 = 0x01;

#[derive(Default)]
struct LcdAnimationFrame(Mutex<Option<Vec<u8>>>);

impl LcdAnimationFrame {
    fn replace(&self, image: Vec<u8>) {
        *self.0.lock().unwrap() = Some(image);
    }

    fn take(&self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().take()
    }
}

enum WorkerCommand {
    FillColor([u8; 3]),
    DisplayBmp(Vec<u8>),
    SetSKeyColors([[u8; 3]; KEY_COUNT], [[u8; 3]; 2]),
    SetKeyboardColors(Vec<[u8; 3]>),
    AnimateKeyboardColors(Vec<[u8; 3]>),
    RestoreFirmwareDisplay,
    LcdFrameReady,
    Stop,
}

enum WorkerMessage {
    Ready(u16, u16),
    Reconnecting,
    RawInputReady(bool, String),
    HidKey(usize),
    HidKeyboardPress(u16, bool),
    HidArrow(bool),
    ModeValue(u32),
    Temperature(Option<f32>),
    KeyboardReady(bool),
    SKeyColorsApplied,
    SKeyColorsFailed(String),
    Operation(String),
    Failed(String),
}

mod app_estado;
mod app_keyboard;
mod app_keys;
mod app_lcd;
mod app_profiles;
mod app_system;
mod hid;
mod imaging;
mod keyboard_effects;
mod lcd_layout;
mod lcd_render;
mod managed_mode;
mod s_keys;
mod system;
mod telemetry;
#[cfg(test)]
mod tests;
mod ui_kit;
mod window;

#[cfg(target_os = "linux")]
pub(crate) use self::imaging::fit_image_to_lcd;
pub use self::system::show_error;
pub(crate) use self::telemetry::zone_param;
use self::{
    hid::*, imaging::*, keyboard_effects::*, lcd_layout::*, lcd_render::*, managed_mode::*,
    s_keys::*, system::*, telemetry::*, ui_kit::*, window::*,
};

pub fn run(start_minimized: bool, instance: GuiInstance) -> eframe::Result<()> {
    let first_launch = first_launch_pending();
    let start_hidden =
        window_starts_hidden(start_minimized, start_in_tray_preference(), first_launch);
    let logo = Arc::new(
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/voyager-logo.png"))
            .expect("embedded Voyager logo must be a valid PNG"),
    );
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 820.0])
            .with_min_inner_size(MIN_WINDOW_SIZE)
            .with_icon(Arc::clone(&logo))
            .with_visible(!start_hidden)
            .with_active(!start_hidden)
            .with_taskbar(!start_hidden),
        ..Default::default()
    };
    eframe::run_native(
        "Voyager Control",
        options,
        Box::new(move |context| {
            let app = VoyagerApp::new(context, start_hidden, instance, &logo);
            if first_launch {
                mark_first_launch_seen();
            }
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfilePanelView {
    Switch,
    Manage,
    New,
}

struct ProfileSummary {
    mode: String,
    keyboard: String,
    lcd: String,
    keys: String,
}

#[derive(Default)]
struct BarPreviewState {
    probe_start: Option<Instant>,
    key_pulse: Option<(usize, Instant)>,
    arrow_pulse: Option<(usize, Instant)>,
}

#[derive(Clone, Copy)]
enum DraftTransition {
    ApplyProfile(u32),
    Quit,
}

#[derive(Clone, Copy)]
enum DraftDecision {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone, Copy)]
enum LcdCanvasGesture {
    Move {
        index: usize,
        origin: [u8; 2],
    },
    Resize {
        index: usize,
        handle: [i8; 2],
        origin: [u32; 4],
    },
}

struct VoyagerApp {
    instance: GuiInstance,
    logo_texture: egui::TextureHandle,
    draft_transition: Option<DraftTransition>,
    draft_error: Option<String>,
    bindings: [KeyBinding; KEY_COUNT],
    saved_bindings: [KeyBinding; KEY_COUNT],
    app_targets: [String; KEY_COUNT],
    saved_app_targets: [String; KEY_COUNT],
    key_extras: [KeyExtra; KEY_COUNT],
    saved_key_extras: [KeyExtra; KEY_COUNT],
    bindings_dirty: bool,
    selected_bar_control: usize,
    preview_bar_color: Option<(usize, [u8; 3])>,
    receiver: Receiver<WorkerMessage>,
    commands: Sender<WorkerCommand>,
    lcd_animation: Arc<LcdAnimationFrame>,
    stop_worker: Arc<AtomicBool>,
    raw_keyboard_thread: Option<thread::JoinHandle<()>>,
    hid_thread: Option<thread::JoinHandle<()>>,
    mode_thread: Option<thread::JoinHandle<()>>,
    connected: bool,
    input_listener_ready: bool,
    input_listener_status: String,
    display_size: Option<(u16, u16)>,
    mode: Option<PerformanceMode>,
    status: String,
    status_hold_until: Option<Instant>,
    last_trigger: Option<(usize, Instant)>,
    mode_reassert: Option<ModeReassert>,
    lcd_color: [u8; 3],
    lcd_pages: Vec<LcdPage>,
    lcd_page: usize,
    lcd_selected_widget: Option<usize>,
    lcd_canvas_gesture: Option<LcdCanvasGesture>,
    lcd_preview_guides: bool,
    lcd_clean_preview: bool,
    lcd_palette_open: bool,
    lcd_palette_group: u8,
    lcd_rotate: bool,
    lcd_rotation_paused: bool,
    lcd_background_tab: bool,
    lcd_rotate_secs: u16,
    lcd_rotate_custom_open: bool,
    next_page_rotate: Instant,
    temperature: Option<f32>,
    bar_preview: BarPreviewState,
    keyboard_color: [u8; 3],
    keyboard_second: [u8; 3],
    keyboard_mode: u8,
    keyboard_brightness: u8,
    keyboard_speed: u8,
    keyboard_direction: KeyboardDirection,
    keyboard_effect_group: KeyboardEffectGroup,
    keyboard_preview_phase: Option<f32>,
    keyboard_color_configured: bool,
    keyboard_frame: Vec<[u8; 3]>,
    keyboard_presses: [Option<Instant>; KEYBOARD_LED_COUNT],
    keyboard_reactive_active: bool,
    keyboard_effect_start: Instant,
    next_keyboard_tick: Instant,
    keyboard_change_due: Option<Instant>,
    keyboard_ready: bool,
    next_keyboard_retry: Option<Instant>,
    lcd_profile_configured: bool,
    bmp_preview: Option<egui::TextureHandle>,
    lcd_thumbnails: Vec<Option<egui::TextureHandle>>,
    lcd_thumbnail_media: Vec<(String, Option<Vec<u8>>)>,
    next_lcd_thumbnail_refresh: Instant,
    background_image: Option<Vec<u8>>,
    background_path: String,
    preview_dirty: bool,
    saved_lcd_profile: LcdProfile,
    lcd_profile_dirty: bool,
    gif_frames: Vec<(Vec<u8>, Duration)>,
    gif_frame_index: usize,
    gif_playing: bool,
    gif_preview: Option<egui::TextureHandle>,
    gif_preview_frame: Option<usize>,
    next_gif_frame: Instant,
    next_widget_refresh: Instant,
    lcd_test_until: Option<Instant>,
    sensor_history: SensorHistory,
    next_sensor_sample: Instant,
    gpu_reader: Option<GpuReader>,
    next_gpu_probe: Instant,
    net_reader: NetReader,
    disk_reader: Option<DiskReader>,
    tray: Option<TrayIcon>,
    tray_events: Receiver<TrayIconEvent>,
    menu_events: Receiver<MenuEvent>,
    tray_show: Option<MenuItem>,
    tray_quit: Option<MenuItem>,
    tray_mode: Option<PerformanceMode>,
    tray_managed: Option<&'static ManagedMode>,
    managed: Option<ManagedSession>,
    window_visible: bool,
    last_window_rect: Option<WindowRect>,
    window_save_due: Option<Instant>,
    next_window_check: Instant,
    quit_requested: bool,
    pending_hide: bool,
    pending_show: bool,
    autostart_enabled: bool,
    preferences: crate::profiles::AppPreferences,
    profile_store: crate::profiles::ProfileStore,
    profiles_need_backup: bool,
    active_profile_id: u32,
    selected_profile_id: u32,
    profile_name: String,
    profile_panel_open: bool,
    profile_panel_view: ProfilePanelView,
    profile_search: String,
    profile_delete_confirm: bool,
    profile_preview_changed_at: Option<Instant>,
    profile_preview_texture: Option<egui::TextureHandle>,
    profile_preview_id: u32,
}

impl VoyagerApp {
    fn tr_text(&self, text: &str) -> String {
        self.preferences.language.tr_dynamic(text)
    }

    fn select_language(&mut self, language: Language, context: &egui::Context) {
        if self.preferences.language == language {
            return;
        }
        self.preferences.language = language;
        UI_LANGUAGE.store(language.to_u8(), Ordering::Relaxed);
        let preferences_saved = self.persist_preferences();
        if let Some(show) = &self.tray_show {
            show.set_text(tr_text("Mostrar ventana"));
        }
        if let Some(quit) = &self.tray_quit {
            quit.set_text(tr_text("Salir"));
        }
        if let Some(tray) = &self.tray
            && let Some(icon) = tray_icon_for_mode(self.mode)
        {
            let _ = tray.set_icon(Some(icon));
            let _ = tray.set_tooltip(Some(tray_tooltip(self.mode)));
        }
        self.bmp_preview = None;
        self.gif_preview = None;
        self.lcd_thumbnails.clear();
        self.profile_preview_texture = None;
        self.preview_dirty = true;
        self.next_lcd_thumbnail_refresh = Instant::now();
        self.next_widget_refresh = Instant::now();
        if preferences_saved && !self.lcd_profile_dirty {
            let _ = self.push_active_page();
        }
        context.request_repaint();
    }

    fn new(
        context: &eframe::CreationContext<'_>,
        start_hidden: bool,
        instance: GuiInstance,
        logo: &egui::IconData,
    ) -> Self {
        if let Some(window) = context.winit_window() {
            restore_window_state(window);
            if start_hidden {
                window.set_minimized(true);
            } else {
                window.set_maximized(true);
            }
        }
        let mut preferences = match preferences_path()
            .map_err(|error| error.to_string())
            .and_then(|path| crate::profiles::load_preferences(&path))
        {
            Ok(preferences) => preferences,
            Err(error) => {
                let preferences = crate::profiles::AppPreferences {
                    start_in_tray: false,
                    ..Default::default()
                };
                eprintln!("No se pudieron leer las preferencias: {error}");
                preferences
            }
        };
        UI_LANGUAGE.store(preferences.language.to_u8(), Ordering::Relaxed);
        style_application(context, preferences.theme_dark);
        let logo_texture = context.egui_ctx.load_texture(
            "voyager-logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [logo.width as usize, logo.height as usize],
                &logo.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let _ = UI_CONTEXT.set(context.egui_ctx.clone());
        #[cfg(target_os = "linux")]
        platform::watch_termination(notify_ui_repaint);
        let mut status = "Conectando con la barra…".to_owned();
        if let Some(message) = crate::platform::power::restore_pending_plan() {
            status = format!("{status}. {message}");
        }
        let (mut profile_store, profiles_loaded) = match profiles_path()
            .map_err(|error| error.to_string())
            .and_then(|path| crate::profiles::load_profiles(&path))
        {
            Ok(store) => (store, true),
            Err(error) => {
                status = format!("No se pudieron leer los perfiles: {error}");
                (crate::profiles::ProfileStore::default(), false)
            }
        };
        let startup = profile_store.get(preferences.startup_profile_id).cloned();
        let startup_valid = startup.as_ref().is_some_and(|profile| {
            decode_key_bindings(&profile.snapshot.keys).is_ok()
                && decode_app_targets(&profile.snapshot.apps).is_ok()
                && decode_key_extras(&profile.snapshot.extras).is_ok()
                && decode_lcd_profile(&profile.snapshot.screen).is_ok()
                && decode_keyboard_settings(&profile.snapshot.keyboard).is_some()
        });
        let startup_applied = if let Some(profile) = &startup {
            if !startup_valid {
                status = "El perfil de inicio está dañado; se conservó la configuración actual."
                    .to_owned();
                false
            } else {
                match restore_profile_configs(&profile.snapshot) {
                    Ok(()) => true,
                    Err(error) => {
                        status = format!("No se pudo aplicar el perfil de inicio: {error}");
                        false
                    }
                }
            }
        } else {
            false
        };
        let startup_keyboard = startup
            .as_ref()
            .filter(|_| startup_applied)
            .and_then(|profile| decode_keyboard_settings(&profile.snapshot.keyboard));

        let (mut bindings, bindings_loaded, load_status) = match load_key_bindings() {
            Ok(bindings) => (bindings, true, status.clone()),
            Err(error) => (
                default_key_bindings(),
                false,
                format!("{status}. No se pudieron leer las asignaciones: {error}"),
            ),
        };
        status = load_status;
        let previous_bindings = bindings;
        ensure_default_key_signatures(&mut bindings);
        if bindings_loaded
            && bindings != previous_bindings
            && let Err(error) = save_key_bindings(&bindings)
        {
            status = format!("{status}. Mapa fijo S1–S10 activo, pero no se pudo guardar: {error}");
        }
        let saved_bindings = bindings;
        let (lcd_profile, lcd_profile_configured) = match load_lcd_profile() {
            Ok(Some(profile)) => (profile, true),
            Ok(None) => (LcdProfile::default(), false),
            Err(error) => {
                status = format!("{status}. Perfil LCD: {error}");
                (LcdProfile::default(), false)
            }
        };
        let keyboard = startup_keyboard.or_else(load_keyboard_settings);
        let keyboard_color_configured = keyboard.is_some();
        let keyboard = keyboard.unwrap_or_default();
        let keyboard_color = keyboard.color;
        let app_targets = match load_app_targets() {
            Ok(targets) => targets,
            Err(error) => {
                status = format!("{status}. Aplicaciones: {error}");
                std::array::from_fn(|_| String::new())
            }
        };
        let key_extras = match load_key_extras() {
            Ok(extras) => extras,
            Err(error) => {
                status = format!("{status}. Acciones avanzadas: {error}");
                std::array::from_fn(|_| KeyExtra::default())
            }
        };
        let mut mode = read_performance_mode().ok().and_then(mode_from_value);
        if startup_applied
            && let Some(profile) = &startup
            && let Some(value) = profile.snapshot.mode
            && let Some(startup_mode) = mode_from_value(value)
        {
            match apply_performance_mode(startup_mode) {
                Ok(()) => mode = Some(startup_mode),
                Err(error) => status = format!("{status}. Modo del perfil: {error}"),
            }
        }
        let snapshot = encode_app_targets(&app_targets)
            .map_err(|error| error.to_string())
            .and_then(|apps| {
                encode_key_extras(&key_extras)
                    .map_err(|error| error.to_string())
                    .and_then(|extras| {
                        encode_lcd_profile(&lcd_profile).map(|screen| {
                            crate::profiles::ProfileSnapshot {
                                mode: mode.map(|value| value.value()),
                                keys: encode_key_bindings(&bindings),
                                apps,
                                extras,
                                screen,
                                keyboard: encode_keyboard_settings(&keyboard),
                            }
                        })
                    })
            });
        if profiles_loaded
            && let Ok(snapshot) = snapshot
            && profile_store.ensure_default(snapshot)
            && let Err(error) = profiles_path()
                .map_err(|error| error.to_string())
                .and_then(|path| crate::profiles::save_profiles(&path, &profile_store))
        {
            status = format!("{status}. No se pudo crear el perfil inicial: {error}");
        }
        if profile_store.get(preferences.startup_profile_id).is_none() {
            preferences.startup_profile_id = 0;
        }
        let active_profile_id = if startup_applied {
            preferences.startup_profile_id
        } else {
            0
        };

        let (message_tx, receiver) = mpsc::channel();
        let (commands, command_rx) = mpsc::channel();
        let lcd_animation = Arc::new(LcdAnimationFrame::default());
        let stop_worker = Arc::new(AtomicBool::new(false));
        let keyboard_messages = message_tx.clone();
        let keyboard_stop = Arc::clone(&stop_worker);
        let raw_keyboard_thread = thread::spawn(move || {
            raw_keyboard_worker(
                Box::new(move |event| {
                    let message = match event {
                        InputEvent::Ready(ok, text) => {
                            let _ = keyboard_messages.send(WorkerMessage::RawInputReady(ok, text));
                            return;
                        }
                        InputEvent::KeyboardPress(code, extended) => {
                            WorkerMessage::HidKeyboardPress(code, extended)
                        }
                        InputEvent::Key(index) => WorkerMessage::HidKey(index),
                        InputEvent::Arrow(next) => WorkerMessage::HidArrow(next),
                    };
                    send_worker_message(&keyboard_messages, message)
                }),
                keyboard_stop,
            )
        });
        let stop_flag = Arc::clone(&stop_worker);
        let hid_messages = message_tx.clone();
        let hid_animation = Arc::clone(&lcd_animation);
        let hid_thread =
            thread::spawn(move || hid_worker(hid_messages, command_rx, stop_flag, hid_animation));
        let mode_stop = Arc::clone(&stop_worker);
        let mode_ctx = context.egui_ctx.clone();
        let mode_messages = message_tx.clone();
        let mode_thread = thread::spawn(move || mode_worker(mode_messages, mode_stop, mode_ctx));

        // Los clics de la bandeja llegan por estos canales y despiertan el bucle de eframe
        // al instante, también con la ventana oculta.
        let (tray_event_tx, tray_events) = mpsc::channel();
        let tray_ctx = context.egui_ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = tray_event_tx.send(event);
            tray_ctx.request_repaint();
        }));
        let (menu_event_tx, menu_events) = mpsc::channel();
        let menu_ctx = context.egui_ctx.clone();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = menu_event_tx.send(event);
            menu_ctx.request_repaint();
        }));
        let (tray, tray_show, tray_quit) = match build_tray_icon(mode) {
            Some((tray, show, quit)) => (Some(tray), Some(show), Some(quit)),
            None => {
                status = format!("{status}. {TRAY_UNAVAILABLE_MESSAGE}");
                (None, None, None)
            }
        };
        let autostart_enabled = autostart_is_enabled();
        if autostart_enabled {
            let _ = set_autostart(true, preferences.start_in_tray);
        }
        let first_page_color = lcd_profile
            .pages
            .first()
            .map_or([246, 190, 0], |page| page.color);
        let window_visible = initial_window_visible(start_hidden, tray.is_some());
        let pending_show = start_hidden && window_visible;
        let pending_hide = start_hidden && !window_visible;
        let last_window_rect = context
            .winit_window()
            .and_then(|window| current_window_rect(window));
        let selected_profile_id = if profile_store.get(active_profile_id).is_some() {
            active_profile_id
        } else {
            profile_store
                .profiles
                .first()
                .map_or(0, |profile| profile.id)
        };
        let mut app = Self {
            instance,
            logo_texture,
            draft_transition: None,
            draft_error: None,
            bindings,
            saved_bindings,
            saved_app_targets: app_targets.clone(),
            app_targets,
            saved_key_extras: key_extras.clone(),
            key_extras,
            bindings_dirty: false,
            selected_bar_control: 0,
            preview_bar_color: None,
            receiver,
            commands,
            lcd_animation,
            stop_worker,
            raw_keyboard_thread: Some(raw_keyboard_thread),
            hid_thread: Some(hid_thread),
            mode_thread: Some(mode_thread),
            connected: false,
            input_listener_ready: false,
            input_listener_status: "Iniciando la escucha física de las teclas S…".to_owned(),
            display_size: None,
            mode,
            status,
            status_hold_until: None,
            last_trigger: None,
            mode_reassert: None,
            lcd_color: first_page_color,
            lcd_pages: lcd_profile.pages.clone(),
            lcd_page: 0,
            lcd_selected_widget: None,
            lcd_canvas_gesture: None,
            lcd_preview_guides: false,
            lcd_clean_preview: false,
            lcd_palette_open: false,
            lcd_palette_group: 0,
            lcd_rotate: lcd_profile.rotate,
            lcd_rotation_paused: false,
            lcd_background_tab: false,
            lcd_rotate_secs: lcd_profile.rotate_secs,
            lcd_rotate_custom_open: rotate_is_custom(lcd_profile.rotate_secs),
            next_page_rotate: Instant::now()
                + Duration::from_secs(u64::from(lcd_profile.rotate_secs)),
            temperature: None,
            bar_preview: BarPreviewState::default(),
            keyboard_color,
            keyboard_second: keyboard.second,
            keyboard_mode: keyboard.mode,
            keyboard_brightness: keyboard.brightness,
            keyboard_speed: keyboard.speed,
            keyboard_direction: keyboard.direction,
            keyboard_effect_group: keyboard_effect(keyboard.mode).group,
            keyboard_preview_phase: None,
            keyboard_color_configured,
            keyboard_frame: vec![keyboard_color; KEYBOARD_LED_COUNT],
            keyboard_presses: [None; KEYBOARD_LED_COUNT],
            keyboard_reactive_active: false,
            keyboard_effect_start: Instant::now(),
            next_keyboard_tick: Instant::now(),
            keyboard_change_due: None,
            keyboard_ready: false,
            next_keyboard_retry: None,
            lcd_profile_configured,
            bmp_preview: None,
            lcd_thumbnails: Vec::new(),
            lcd_thumbnail_media: Vec::new(),
            next_lcd_thumbnail_refresh: Instant::now(),
            background_image: None,
            background_path: String::new(),
            preview_dirty: true,
            saved_lcd_profile: lcd_profile,
            lcd_profile_dirty: false,
            gif_frames: Vec::new(),
            gif_frame_index: 0,
            gif_playing: false,
            gif_preview: None,
            gif_preview_frame: None,
            next_gif_frame: Instant::now(),
            next_widget_refresh: Instant::now(),
            lcd_test_until: None,
            sensor_history: SensorHistory::default(),
            gpu_reader: None,
            next_gpu_probe: Instant::now(),
            net_reader: NetReader::default(),
            disk_reader: DiskReader::open(),
            next_sensor_sample: Instant::now(),
            tray,
            tray_events,
            menu_events,
            tray_show,
            tray_quit,
            tray_mode: mode,
            tray_managed: None,
            managed: None,
            window_visible,
            last_window_rect,
            window_save_due: None,
            next_window_check: Instant::now(),
            quit_requested: false,
            pending_hide,
            pending_show,
            autostart_enabled,
            preferences,
            profile_store,
            profiles_need_backup: !profiles_loaded,
            active_profile_id,
            selected_profile_id,
            profile_name: String::new(),
            profile_panel_open: false,
            profile_panel_view: ProfilePanelView::Switch,
            profile_search: String::new(),
            profile_delete_confirm: false,
            profile_preview_changed_at: None,
            profile_preview_texture: None,
            profile_preview_id: 0,
        };
        app.reload_active_page_media();
        app
    }

    fn update_window_geometry(&mut self, frame: &eframe::Frame) {
        if !self.window_visible {
            self.window_save_due = None;
            return;
        }
        let now = Instant::now();
        if now < self.next_window_check {
            return;
        }
        self.next_window_check = now + WINDOW_CHECK_INTERVAL;
        let Some(window) = frame.winit_window() else {
            return;
        };
        if window.is_minimized() == Some(true) || window.is_maximized() {
            self.window_save_due = None;
            return;
        }
        let Some(current) = current_window_rect(window) else {
            return;
        };
        if self.last_window_rect != Some(current) {
            self.last_window_rect = Some(current);
            self.window_save_due = Some(now + WINDOW_SAVE_DELAY);
            return;
        }
        let Some(due) = self.window_save_due else {
            return;
        };
        if now < due {
            return;
        }
        self.window_save_due = None;
        let restored = work_area_for_rect(current)
            .filter(|work| window_needs_recovery(current, *work))
            .map_or(current, |work| clamp_window_rect(current, work));
        if restored != current {
            apply_window_rect(window, restored);
            self.last_window_rect = Some(restored);
        }
        save_window_state(restored);
    }

    fn persist_window_geometry(&self) {
        if let Some(rect) = self.last_window_rect {
            save_window_state(rect);
        }
    }

    fn poll_worker(&mut self) {
        if self
            .lcd_test_until
            .take_if(|deadline| Instant::now() >= *deadline)
            .is_some()
        {
            self.preview_dirty = true;
            if self.connected {
                if self.lcd_profile_dirty {
                    self.send_saved_lcd_page();
                } else {
                    self.push_active_page();
                }
            }
        }
        if Instant::now() >= self.next_sensor_sample {
            let gpu = self.sample_gpu();
            let net = if self.any_page_shows(&[22]) {
                self.net_reader.rates()
            } else {
                None
            };
            let disk = if self.any_page_shows(&[23]) {
                self.disk_reader.as_mut().and_then(DiskReader::read)
            } else {
                None
            };
            let battery = battery_status();
            self.sensor_history.push(SensorSample {
                cpu: cpu_load_percent(),
                ram: ram_usage_percent(),
                battery: battery.percent,
                temp: self
                    .temperature
                    .map(|value| value.round().clamp(0.0, 255.0) as u8),
                gpu: gpu.map(|(load, _)| load),
                gpu_temp: gpu.and_then(|(_, temp)| temp),
                net_rx: net.map(|(rx, _)| rx),
                net_tx: net.map(|(_, tx)| tx),
                disk,
            });
            self.next_sensor_sample = Instant::now() + Duration::from_secs(1);
            if self.active_page_has_graphs() {
                self.preview_dirty = true;
            }
        }
        if self.active_page_refreshes_every_second() && Instant::now() >= self.next_widget_refresh {
            self.preview_dirty = true;
        }
        if self.connected
            && self.lcd_test_until.is_none()
            && !self.lcd_profile_dirty
            && self.active_page_has_content()
            && Instant::now() >= self.next_widget_refresh
        {
            if self.gif_playing {
                let image = self.compose_active_frame();
                self.send_lcd_frame(image);
                self.preview_dirty = true;
            } else if self.push_active_page() {
                self.preview_dirty = true;
            }
            let secs = if self.active_page_refreshes_every_second() {
                1
            } else {
                3
            };
            self.next_widget_refresh = Instant::now() + Duration::from_secs(secs);
        }
        if self.connected
            && self.lcd_test_until.is_none()
            && self.lcd_rotate
            && !self.lcd_rotation_paused
            && !self.lcd_profile_dirty
            && self.lcd_pages.len() > 1
            && Instant::now() >= self.next_page_rotate
        {
            let next = (self.lcd_page + 1) % self.lcd_pages.len();
            self.select_page(next, true);
            self.next_page_rotate =
                Instant::now() + Duration::from_secs(u64::from(self.lcd_rotate_secs));
        }
        if let Some(due) = self.keyboard_change_due
            && Instant::now() >= due
        {
            self.keyboard_change_due = None;
            let settings = self.keyboard_settings();
            self.keyboard_frame = keyboard_frame_colors(
                &settings,
                self.keyboard_effect_start.elapsed().as_secs_f32(),
                &self.keyboard_presses,
            );
            let _ = self.commands.send(WorkerCommand::SetKeyboardColors(
                self.keyboard_frame.clone(),
            ));
            let keyboard = encode_keyboard_settings(&settings);
            let saved = keyboard_color_path()
                .map_err(|error| error.to_string())
                .and_then(|path| {
                    self.save_config_with_profile(&[(&path, &keyboard)], |snapshot| {
                        snapshot.keyboard.clone_from(&keyboard);
                    })
                });
            if let Err(error) = saved {
                self.status = format!("No se pudo guardar el teclado: {error}");
            }
        }
        if !self.keyboard_ready
            && self.keyboard_color_configured
            && self
                .next_keyboard_retry
                .is_some_and(|due| Instant::now() >= due)
        {
            let settings = self.keyboard_settings();
            self.keyboard_frame = keyboard_frame_colors(
                &settings,
                self.keyboard_effect_start.elapsed().as_secs_f32(),
                &self.keyboard_presses,
            );
            if self
                .commands
                .send(WorkerCommand::SetKeyboardColors(
                    self.keyboard_frame.clone(),
                ))
                .is_ok()
            {
                self.next_keyboard_retry = Some(Instant::now() + KEYBOARD_RETRY_INTERVAL);
            } else {
                self.next_keyboard_retry = None;
            }
        }
        if self.keyboard_reactive_active && !self.keyboard_has_active_presses() {
            self.keyboard_reactive_active = false;
            let settings = self.keyboard_settings();
            self.keyboard_frame = keyboard_frame_colors(&settings, 0.0, &self.keyboard_presses);
            let _ = self.commands.send(WorkerCommand::SetKeyboardColors(
                self.keyboard_frame.clone(),
            ));
        }
        if self.keyboard_should_tick()
            && self.keyboard_ready
            && Instant::now() >= self.next_keyboard_tick
        {
            // Grilla fija de 50 ms: si se llega tarde se resincroniza en vez de mandar una ráfaga.
            let mut next = self.next_keyboard_tick + Duration::from_millis(50);
            if next <= Instant::now() {
                next = Instant::now() + Duration::from_millis(50);
            }
            self.next_keyboard_tick = next;
            let settings = self.keyboard_settings();
            self.keyboard_frame = keyboard_frame_colors(
                &settings,
                self.keyboard_effect_start.elapsed().as_secs_f32(),
                &self.keyboard_presses,
            );
            let _ = self.commands.send(WorkerCommand::AnimateKeyboardColors(
                self.keyboard_frame.clone(),
            ));
        }
        if self.lcd_test_until.is_none()
            && self.gif_playing
            && Instant::now() >= self.next_gif_frame
            && !self.gif_frames.is_empty()
        {
            self.gif_frame_index = (self.gif_frame_index + 1) % self.gif_frames.len();
            let delay = self.gif_frames[self.gif_frame_index].1;
            if self.connected && !self.lcd_profile_dirty {
                let image = self.compose_active_frame();
                self.send_lcd_frame(image);
            }
            self.next_gif_frame = Instant::now() + delay;
            self.preview_dirty = true;
        }
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                WorkerMessage::Ready(width, height) => {
                    if self.lcd_test_until.take().is_some() {
                        self.preview_dirty = true;
                    }
                    self.connected = true;
                    self.display_size = Some((width, height));
                    self.status = format!(
                        "Barra y LCD conectadas, LCD {width} × {height}, {}",
                        self.input_listener_status
                    );
                    let _ = self.commands.send(WorkerCommand::SetSKeyColors(
                        self.saved_s_key_colors(),
                        self.preferences.lcd_nav_colors,
                    ));
                    if self.keyboard_color_configured {
                        let settings = self.keyboard_settings();
                        self.keyboard_effect_start = Instant::now();
                        self.next_keyboard_tick = Instant::now();
                        self.keyboard_frame =
                            keyboard_frame_colors(&settings, 0.0, &self.keyboard_presses);
                        let _ = self.commands.send(WorkerCommand::SetKeyboardColors(
                            self.keyboard_frame.clone(),
                        ));
                    }
                    if self.lcd_profile_dirty && self.lcd_profile_configured {
                        self.send_saved_lcd_page();
                    } else {
                        self.reapply_lcd_profile();
                    }
                }
                WorkerMessage::Reconnecting => {
                    self.connected = false;
                    self.display_size = None;
                    self.keyboard_ready = false;
                    self.keyboard_presses.fill(None);
                    self.keyboard_reactive_active = false;
                    self.next_keyboard_retry = self.keyboard_color_configured.then(Instant::now);
                    self.reset_rotation_timer();
                    self.status = "Reconectando la LCD y el teclado…".to_owned();
                }
                // Durante la vigilancia de S5, las lecturas reflejan el ciclo del firmware que se
                // está corrigiendo: no terminan el modo administrado ni cambian el indicador.
                WorkerMessage::ModeValue(_) if self.mode_reassert.is_some() => {}
                WorkerMessage::ModeValue(value) => {
                    // Fn+F5 u otra herramienta cambió el modo del EC: el modo administrado ya no aplica.
                    if let Some(session) = &self.managed
                        && session.settled()
                        && value != session.mode.fans.value()
                    {
                        let name = tr_text(session.mode.name);
                        if self.stop_managed() {
                            self.status = format!(
                                "{name} terminado: el modo térmico cambió fuera de Voyager."
                            );
                        }
                    }
                    if let Some(mode) = mode_from_value(value)
                        && self.mode != Some(mode)
                    {
                        self.mode = Some(mode);
                        self.refresh_mode_indicators();
                    }
                }
                WorkerMessage::Temperature(value) => {
                    if self.temperature != value {
                        self.temperature = value;
                        self.preview_dirty = true;
                    }
                }
                WorkerMessage::KeyboardReady(ready) => {
                    self.keyboard_ready = ready;
                    if ready {
                        self.next_keyboard_retry = None;
                        self.next_keyboard_tick = Instant::now();
                    } else if self.keyboard_color_configured {
                        self.next_keyboard_retry = Some(Instant::now() + KEYBOARD_RETRY_INTERVAL);
                    } else {
                        self.next_keyboard_retry = None;
                    }
                }
                WorkerMessage::RawInputReady(ready, message) => {
                    self.input_listener_ready = ready;
                    self.input_listener_status = message.clone();
                    self.status = message;
                }
                WorkerMessage::HidKey(index) => self.handle_bar_key_press(index),
                WorkerMessage::HidKeyboardPress(make_code, extended) => {
                    if let Some(index) =
                        crate::keyboard::key_index_for_scan_code(make_code, extended)
                    {
                        self.trigger_keyboard_reactive(index);
                    }
                }
                WorkerMessage::HidArrow(forward) => self.handle_bar_arrow(forward),
                WorkerMessage::SKeyColorsApplied => {
                    self.show_worker_info(
                        "Colores de S y flechas aplicados y verificados.".to_owned(),
                    );
                }
                WorkerMessage::SKeyColorsFailed(error) => {
                    self.status = format!("No se aplicaron los colores de la barra: {error}");
                }
                WorkerMessage::Operation(message) => self.show_worker_info(message),
                WorkerMessage::Failed(message) => {
                    self.connected = false;
                    self.status = message;
                }
            }
        }
    }

    /// Muestra una confirmación del worker sin tapar un aviso reciente que hay que leer,
    /// como la aplicación parcial de un perfil. Los errores siempre se muestran.
    fn show_worker_info(&mut self, message: String) {
        let is_error = message.starts_with("No se");
        if !is_error
            && self
                .status_hold_until
                .is_some_and(|until| Instant::now() < until)
        {
            return;
        }
        self.status_hold_until = None;
        self.status = message;
    }

    fn reset_rotation_timer(&mut self) {
        self.next_page_rotate =
            Instant::now() + Duration::from_secs(u64::from(self.lcd_rotate_secs));
    }

    /// Registra una pulsación de la barra y devuelve `false` si es el rebote de la anterior.
    /// `control` es el índice de la tecla S o `KEY_COUNT + lado` para las flechas.
    fn accept_bar_press(&mut self, control: usize) -> bool {
        let now = Instant::now();
        if is_bar_bounce(self.last_trigger, control, now) {
            return false;
        }
        self.last_trigger = Some((control, now));
        true
    }

    fn handle_bar_arrow(&mut self, forward: bool) {
        if !self.accept_bar_press(KEY_COUNT + usize::from(forward)) {
            return;
        }
        let target = if forward {
            self.lcd_page + 1
        } else if self.lcd_page > 0 {
            self.lcd_page - 1
        } else {
            return;
        };
        if target < self.lcd_pages.len() {
            self.select_page(target, true);
            self.reset_rotation_timer();
            self.status = format!("Página {} de {}", target + 1, self.lcd_pages.len());
        }
    }

    fn handle_bar_key_press(&mut self, index: usize) {
        if index >= KEY_COUNT || !self.accept_bar_press(index) {
            return;
        }
        let action = self.saved_bindings[index].action;
        self.run_action_code(index, action);
        // El firmware tiene S5 preasignada a ciclar el modo térmico y lo cambia a la vez que la
        // acción de Voyager. Si la acción eligió un modo, se vigila un momento y se reaplica.
        if index == FIRMWARE_MODE_KEY
            && let Some(target) = thermal_target_for_action(action)
            && self.mode == Some(target)
        {
            self.mode_reassert = Some(ModeReassert::new(target, Instant::now()));
        }
    }

    /// Reaplica el modo elegido con S5 si el ciclo del firmware lo cambió.
    fn tick_mode_reassert(&mut self) {
        let now = Instant::now();
        let Some(reassert) = self.mode_reassert.as_mut() else {
            return;
        };
        if now >= reassert.ignore_until {
            self.mode_reassert = None;
            return;
        }
        if now >= reassert.until || now < reassert.next_check {
            return;
        }
        reassert.next_check = now + MODE_REASSERT_INTERVAL;
        let target = reassert.target;
        let Ok(current) = read_performance_mode() else {
            return;
        };
        if current == target.value() {
            return;
        }
        match apply_performance_mode(target) {
            Ok(()) => {
                self.mode = Some(target);
                self.refresh_mode_indicators();
            }
            Err(error) => {
                self.mode_reassert = None;
                self.status = format!("No se pudo mantener el modo elegido con S5: {error}");
            }
        }
    }

    fn run_action_code(&mut self, index: usize, action: u8) {
        if let Some(managed) = managed_mode_for_action(action) {
            self.start_managed(managed, Some(index));
            return;
        }
        let mode = mode_for_action(action);
        if mode.is_some() {
            self.stop_managed();
        }
        match mode {
            Some(mode) => match apply_performance_mode(mode) {
                Ok(()) => {
                    self.mode = Some(mode);
                    self.refresh_mode_indicators();
                    self.status = format!("S{} → {}", index + 1, mode_name(mode));
                }
                Err(error) => self.status = format!("No se pudo cambiar el modo: {error}"),
            },
            None if action == 10 => match launch_application(&self.saved_app_targets[index]) {
                Ok(()) => self.status = format!("S{} → aplicación abierta.", index + 1),
                Err(error) => self.status = error,
            },
            None if (4..=9).contains(&action) => match perform_media_action(action) {
                Ok(action) => self.status = format!("S{} → {action}", index + 1),
                Err(error) => self.status = error,
            },
            None if action == 14 => match lock_screen() {
                Ok(()) => self.status = format!("S{} → pantalla bloqueada.", index + 1),
                Err(error) => self.status = error,
            },
            None if action == 15 => match suspend_system() {
                Ok(()) => self.status = format!("S{} → suspendiendo el equipo…", index + 1),
                Err(error) => self.status = error,
            },
            None if action == 16 => match take_screenshot() {
                Ok(()) => self.status = format!("S{} → captura de pantalla abierta.", index + 1),
                Err(error) => self.status = error,
            },
            None => self.status = format!("S{} está configurada sin acción.", index + 1),
        }
    }

    fn save_config_with_profile(
        &mut self,
        files: &[(&Path, &[u8])],
        update: impl FnOnce(&mut crate::profiles::ProfileSnapshot),
    ) -> Result<(), String> {
        let Some(mut profile) = self.profile_store.get(self.active_profile_id).cloned() else {
            return write_config_payloads(files);
        };
        update(&mut profile.snapshot);
        let mut store = self.profile_store.clone();
        store.upsert(profile)?;
        let bytes = crate::profiles::encode_profiles(&store)?;
        let path = profiles_path().map_err(|error| error.to_string())?;
        self.preserve_profiles_if_unreadable(&path)?;
        let mut files = files.to_vec();
        files.push((&path, &bytes));
        write_config_payloads(&files)?;
        self.profile_store = store;
        Ok(())
    }

    fn save_bindings(&mut self) -> bool {
        let result = (|| {
            let apps_path = app_targets_path().map_err(|error| error.to_string())?;
            let keys_path = key_map_path().map_err(|error| error.to_string())?;
            let extras_path = key_extras_path().map_err(|error| error.to_string())?;
            let apps = encode_app_targets(&self.app_targets).map_err(|error| error.to_string())?;
            let keys = encode_key_bindings(&self.bindings);
            let extras = encode_key_extras(&self.key_extras)?;
            self.save_config_with_profile(
                &[
                    (&apps_path, &apps),
                    (&keys_path, &keys),
                    (&extras_path, &extras),
                ],
                |snapshot| {
                    snapshot.apps.clone_from(&apps);
                    snapshot.keys.clone_from(&keys);
                    snapshot.extras.clone_from(&extras);
                },
            )?;
            Ok::<_, String>(keys_path)
        })();
        match result {
            Ok(path) => {
                self.saved_bindings = self.bindings;
                self.saved_app_targets = self.app_targets.clone();
                self.saved_key_extras = self.key_extras.clone();
                self.bindings_dirty = false;
                let _ = self.commands.send(WorkerCommand::SetSKeyColors(
                    self.s_key_colors(),
                    self.preferences.lcd_nav_colors,
                ));
                self.status = format!("Teclas guardadas en {}.", path.display());
                true
            }
            Err(error) => {
                self.status = format!("No se pudieron guardar las asignaciones: {error}");
                false
            }
        }
    }

    fn save_all_pending(&mut self) -> bool {
        let mut saved = true;
        let mut messages = Vec::new();
        if self.bindings_dirty {
            saved &= self.save_bindings();
            messages.push(self.status.clone());
        }
        if self.lcd_profile_dirty {
            saved &= self.save_current_lcd_profile();
            messages.push(self.status.clone());
        }
        if messages.len() > 1 {
            self.status = messages.join(" ");
        }
        saved
    }

    fn s_key_colors(&self) -> [[u8; 3]; KEY_COUNT] {
        std::array::from_fn(|index| {
            effective_s_key_color(&self.key_extras[index], self.bindings[index].action)
        })
    }

    fn saved_s_key_colors(&self) -> [[u8; 3]; KEY_COUNT] {
        std::array::from_fn(|index| {
            effective_s_key_color(
                &self.saved_key_extras[index],
                self.saved_bindings[index].action,
            )
        })
    }

    fn current_lcd_profile(&self) -> LcdProfile {
        LcdProfile {
            pages: self.lcd_pages.clone(),
            rotate: self.lcd_rotate,
            rotate_secs: self.lcd_rotate_secs,
        }
    }

    fn active_page(&self) -> &LcdPage {
        &self.lcd_pages[self.lcd_page.min(self.lcd_pages.len().saturating_sub(1))]
    }

    fn active_page_has_content(&self) -> bool {
        let page = self.active_page();
        !page.widgets.is_empty() || !page.image_path.trim().is_empty()
    }

    fn active_page_refreshes_every_second(&self) -> bool {
        self.active_page().widgets.iter().any(|widget| {
            (matches!(widget.kind, 1 | 2) && widget.seconds) || matches!(widget.kind, 15..=26)
        })
    }

    fn active_page_has_graphs(&self) -> bool {
        self.active_page()
            .widgets
            .iter()
            .any(|widget| matches!(widget.kind, 15..=26))
    }

    /// Leer la GPU, la red o el disco es caro: solo se hace si alguna página los muestra.
    fn any_page_shows(&self, kinds: &[u8]) -> bool {
        self.lcd_pages.iter().any(|page| {
            page.widgets
                .iter()
                .any(|widget| kinds.contains(&widget.kind))
        })
    }

    fn sample_gpu(&mut self) -> Option<(u8, Option<u8>)> {
        let needed = self.any_page_shows(&[18, 19, 21]);
        let palette_visible =
            self.lcd_palette_open && self.preferences.section == crate::profiles::Section::Pantalla;
        if !needed && !palette_visible {
            return None;
        }
        let now = Instant::now();
        if self.gpu_reader.is_none() && now >= self.next_gpu_probe {
            self.gpu_reader = GpuReader::open();
            self.next_gpu_probe = now + GPU_RETRY_INTERVAL;
        }
        if !needed {
            return None;
        }
        let readings = self.gpu_reader.as_ref()?.read();
        if readings.is_none() {
            self.gpu_reader = None;
            self.next_gpu_probe = now + GPU_RETRY_INTERVAL;
        }
        readings
    }

    fn sync_lcd_color_fields(&mut self) {
        let color = self.active_page().color;
        self.lcd_color = color;
    }

    fn select_page(&mut self, index: usize, push: bool) {
        if self.lcd_pages.is_empty() {
            return;
        }
        self.lcd_page = index.min(self.lcd_pages.len() - 1);
        self.lcd_selected_widget = None;
        self.lcd_canvas_gesture = None;
        self.sync_lcd_color_fields();
        self.reload_active_page_media();
        self.preview_dirty = true;
        self.next_widget_refresh = Instant::now();
        if push {
            let _ = self.push_active_page();
        }
    }

    fn reload_active_page_media(&mut self) {
        self.lcd_animation.take();
        self.lcd_test_until = None;
        self.invalidate_background();
        self.gif_frames.clear();
        self.gif_frame_index = 0;
        self.gif_playing = false;
        self.gif_preview_frame = None;
        let path = self.active_page().image_path.clone();
        if path.trim().is_empty() {
            return;
        }
        match image_file_frames(&path, u32::MAX) {
            Ok(frames) => {
                if is_gif_path(&path) {
                    self.next_gif_frame = Instant::now()
                        + frames
                            .first()
                            .map_or(Duration::from_secs(1), |(_, delay)| *delay);
                    self.gif_playing = frames.len() > 1;
                    self.gif_frames = frames;
                } else if let Some((frame, _)) = frames.into_iter().next() {
                    self.background_image = Some(frame);
                    self.background_path = path;
                }
            }
            Err(error) => self.status = error,
        }
    }

    fn invalidate_background(&mut self) {
        self.background_image = None;
        self.background_path.clear();
        self.preview_dirty = true;
    }

    fn ensure_background_image(&mut self) {
        let path = &self.active_page().image_path;
        if path.trim().is_empty()
            || (self.background_image.is_some() && self.background_path == *path)
        {
            return;
        }
        let path = path.clone();
        match image_file_to_bmp(&path) {
            Ok(frame) => {
                self.background_image = Some(frame);
                self.background_path = path;
            }
            Err(error) => self.status = error,
        }
    }

    /// Fondo estático en caché de la página activa, si corresponde a su ruta actual.
    fn cached_background(&self) -> Option<&[u8]> {
        let path = &self.active_page().image_path;
        self.background_image
            .as_deref()
            .filter(|_| !path.trim().is_empty() && self.background_path == *path)
    }

    fn compose_active_frame(&mut self) -> Vec<u8> {
        let gif_frame = self.gif_frames.get(self.gif_frame_index).is_some();
        if !gif_frame {
            self.ensure_background_image();
        }
        let page = self.active_page();
        // Se componen el cuadro GIF y el fondo por referencia: este camino corre en cada cuadro.
        let background = if page.image_path.trim().is_empty() {
            None
        } else if let Some((frame, _)) = self.gif_frames.get(self.gif_frame_index) {
            Some(frame.as_slice())
        } else {
            self.cached_background()
        };
        let context = WidgetContext {
            temperature: self.temperature,
            mode: self.mode,
            managed: self.managed_mode(),
            connected: self.connected,
            history: &self.sensor_history,
        };
        match background {
            Some(background) => page_frame_over_bmp(page, background, &context),
            None => page_frame_bmp(page, &context),
        }
    }

    fn push_active_page(&mut self) -> bool {
        if self.lcd_profile_dirty {
            return false;
        }
        if self.lcd_test_until.take().is_some() {
            self.preview_dirty = true;
        }
        if !self.active_page_has_content() {
            let color = self.active_page().color;
            if self.send_lcd_command(WorkerCommand::FillColor(color)) {
                self.gif_playing = false;
                return true;
            }
            self.status = "La conexión con la barra no está activa.".to_owned();
            return false;
        }
        let image = self.compose_active_frame();
        if !self.send_lcd_command(WorkerCommand::DisplayBmp(image)) {
            self.status = "La conexión con la barra no está activa.".to_owned();
            return false;
        }
        true
    }

    fn send_lcd_command(&self, command: WorkerCommand) -> bool {
        self.lcd_animation.take();
        self.commands.send(command).is_ok()
    }

    fn save_current_lcd_profile(&mut self) -> bool {
        let profile = self.current_lcd_profile();
        let result = (|| {
            let path = lcd_profile_path().map_err(|error| error.to_string())?;
            let bytes = encode_lcd_profile(&profile)?;
            self.save_config_with_profile(&[(&path, &bytes)], |snapshot| {
                snapshot.screen.clone_from(&bytes);
            })?;
            Ok::<_, String>(path)
        })();
        match result {
            Ok(path) => {
                self.saved_lcd_profile = profile;
                self.lcd_profile_dirty = false;
                self.lcd_profile_configured = true;
                self.status = if self.connected && self.push_active_page() {
                    format!(
                        "Perfil LCD ({} páginas) guardado en {}; enviando a la pantalla…",
                        self.lcd_pages.len(),
                        path.display()
                    )
                } else {
                    format!(
                        "Perfil LCD guardado en {}; la barra no está conectada y se enviará al reconectar.",
                        path.display()
                    )
                };
                true
            }
            Err(error) => {
                self.status = format!("No se pudo guardar el perfil LCD: {error}");
                false
            }
        }
    }

    fn keyboard_settings(&self) -> KeyboardSettings {
        KeyboardSettings {
            mode: self.keyboard_mode,
            color: self.keyboard_color,
            second: self.keyboard_second,
            brightness: self.keyboard_brightness,
            speed: self.keyboard_speed,
            direction: self.keyboard_direction,
        }
    }

    fn mark_keyboard_change(&mut self, restart_effect: bool) {
        let now = Instant::now();
        if restart_effect {
            self.keyboard_effect_start = now;
            if let Some(phase) = &mut self.keyboard_preview_phase {
                *phase = 0.0;
            }
            self.next_keyboard_tick = now;
        }
        self.keyboard_change_due = Some(now + Duration::from_millis(150));
        self.keyboard_color_configured = true;
        if keyboard_effect(self.keyboard_mode).group != Reactive {
            self.keyboard_presses = [None; KEYBOARD_LED_COUNT];
            self.keyboard_reactive_active = false;
        }
        if self.keyboard_mode == 4 {
            self.status = "Teclado apagado; se guarda en un instante.".to_owned();
        } else {
            self.status = format!(
                "Teclado: {}; se envía y se guarda en un instante.",
                keyboard_mode_name(self.keyboard_mode)
            );
        }
    }

    fn keyboard_has_active_presses(&self) -> bool {
        let duration = if self.keyboard_mode == KEYBOARD_RIPPLE {
            KEYBOARD_RIPPLE_DURATION
        } else {
            KEYBOARD_REACTIVE_FADE
        };
        self.keyboard_presses
            .iter()
            .flatten()
            .any(|started| started.elapsed() < duration)
    }

    fn keyboard_should_tick(&self) -> bool {
        if self.keyboard_brightness == 0 {
            return false;
        }
        match self.keyboard_mode {
            9 | KEYBOARD_RIPPLE => {
                self.keyboard_reactive_active && self.keyboard_has_active_presses()
            }
            mode => keyboard_mode_uses_speed(mode),
        }
    }

    fn trigger_keyboard_reactive(&mut self, led_index: usize) {
        let limit = match self.keyboard_mode {
            9 | KEYBOARD_RIPPLE => crate::keyboard::LIGHTING_KEY_COUNT,
            _ => return,
        };
        if led_index >= limit {
            return;
        }
        self.keyboard_presses[led_index] = Some(Instant::now());
        self.keyboard_reactive_active = true;
        self.next_keyboard_tick = Instant::now();
    }

    fn reapply_lcd_profile(&mut self) {
        if !self.lcd_profile_configured {
            return;
        }
        self.reload_active_page_media();
        let _ = self.push_active_page();
        self.next_widget_refresh = Instant::now();
        self.preview_dirty = true;
    }

    fn send_saved_lcd_page(&self) {
        let Some(page) = self
            .saved_lcd_profile
            .pages
            .get(self.lcd_page)
            .or_else(|| self.saved_lcd_profile.pages.first())
        else {
            return;
        };
        if page.widgets.is_empty() && page.image_path.is_empty() {
            self.send_lcd_command(WorkerCommand::FillColor(page.color));
            return;
        }
        let context = WidgetContext {
            temperature: self.temperature,
            mode: self.mode,
            managed: self.managed_mode(),
            connected: self.connected,
            history: &self.sensor_history,
        };
        let image = if page.image_path.is_empty() {
            page_frame_bmp(page, &context)
        } else {
            match image_file_to_bmp(&page.image_path) {
                Ok(background) => page_frame_over_bmp(page, &background, &context),
                Err(_) => page_frame_bmp(page, &context),
            }
        };
        self.send_lcd_command(WorkerCommand::DisplayBmp(image));
    }

    fn hide_to_tray(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        if self.tray.is_none() {
            self.pending_hide = false;
            self.show_window(context, frame);
            self.status = TRAY_UNAVAILABLE_MESSAGE.to_owned();
            return;
        }
        if let Some(window) = frame.winit_window() {
            platform::desktop::set_skip_taskbar(window, true);
        }
        context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.window_visible = false;
        self.status =
            "Voyager Control sigue en segundo plano. Reabrí desde el icono del sistema.".to_owned();
    }

    fn show_window(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(window) = frame.winit_window() {
            platform::desktop::set_skip_taskbar(window, false);
        }
        context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        context.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        context.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.window_visible = true;
        context.request_repaint();
    }

    fn request_draft_transition(&mut self, action: DraftTransition, context: &egui::Context) {
        self.lcd_profile_dirty = self.current_lcd_profile() != self.saved_lcd_profile;
        if self.bindings_dirty || self.lcd_profile_dirty {
            self.draft_transition = Some(action);
            self.draft_error = None;
        } else {
            self.finish_draft_transition(action, context);
        }
    }

    fn finish_draft_transition(&mut self, action: DraftTransition, context: &egui::Context) {
        match action {
            DraftTransition::ApplyProfile(id) => {
                if self.apply_user_profile(id) {
                    self.close_profile_panel();
                }
            }
            DraftTransition::Quit => self.quit_app(context),
        }
    }

    fn draw_draft_dialog(&mut self, context: &egui::Context) {
        let Some(action) = self.draft_transition else {
            return;
        };
        let can_save = !self.bindings_dirty || self.app_targets_ready();
        let dialog =
            egui::Modal::new(egui::Id::new("voyager_unsaved_changes")).show(context, |ui| {
                ui.set_width(345.0);
                ui.label(section_heading("Cambios sin guardar"));
                ui.label(rich_text(match action {
                    DraftTransition::ApplyProfile(_) => {
                        "¿Querés guardar los cambios antes de aplicar el otro perfil?"
                    }
                    DraftTransition::Quit => "¿Querés guardar los cambios antes de salir?",
                }));
                if !can_save {
                    ui.label(rich_text("Falta el destino de una aplicación.").color(error_text()));
                }
                if let Some(error) = &self.draft_error {
                    ui.label(rich_text(error).color(error_text()));
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            can_save,
                            egui::Button::new(rich_text("Guardar").color(Color32::BLACK))
                                .fill(ACCENT),
                        )
                        .clicked()
                    {
                        return Some(DraftDecision::Save);
                    }
                    if ui.button(rich_text("Descartar")).clicked() {
                        return Some(DraftDecision::Discard);
                    }
                    ui.button(rich_text("Cancelar"))
                        .clicked()
                        .then_some(DraftDecision::Cancel)
                })
                .inner
            });
        let choice = dialog
            .inner
            .or_else(|| dialog.should_close().then_some(DraftDecision::Cancel));
        match choice {
            Some(DraftDecision::Save) if !self.save_all_pending() => {
                self.draft_error = Some(self.status.clone());
            }
            Some(DraftDecision::Save | DraftDecision::Discard) => {
                self.draft_transition = None;
                self.draft_error = None;
                self.finish_draft_transition(action, context);
            }
            Some(DraftDecision::Cancel) => {
                self.draft_transition = None;
                self.draft_error = None;
            }
            None => {}
        }
    }

    fn quit_app(&mut self, context: &egui::Context) {
        self.persist_window_geometry();
        self.quit_requested = true;
        self.stop_worker.store(true, Ordering::Relaxed);
        stop_raw_keyboard_listener();
        let _ = self.commands.send(WorkerCommand::Stop);
        self.tray.take();
        context.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_tray_events(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        while let Ok(event) = self.menu_events.try_recv() {
            if event.id.0 == TRAY_MENU_SHOW_ID {
                self.show_window(context, frame);
            } else if event.id.0 == TRAY_MENU_QUIT_ID {
                self.request_draft_transition(DraftTransition::Quit, context);
                if self.draft_transition.is_some() {
                    self.show_window(context, frame);
                }
            }
        }
        while let Ok(event) = self.tray_events.try_recv() {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                if self.window_visible {
                    self.hide_to_tray(context, frame);
                } else {
                    self.show_window(context, frame);
                }
            }
        }
    }

    fn send_lcd_frame(&self, image: Vec<u8>) {
        self.lcd_animation.replace(image);
        let _ = self.commands.send(WorkerCommand::LcdFrameReady);
    }

    fn schedule_repaint(&self, context: &egui::Context) {
        let now = Instant::now();
        // Eventos (tray, HID, worker) despiertan la UI; este latido solo mantiene los temporizadores.
        let mut delay = Duration::from_secs(1);
        if let Some(deadline) = self.lcd_test_until {
            delay = delay.min(deadline.saturating_duration_since(now));
        }
        if self.lcd_test_until.is_none() && self.gif_playing && !self.gif_frames.is_empty() {
            let until = self
                .next_gif_frame
                .saturating_duration_since(now)
                .max(Duration::from_millis(16));
            delay = delay.min(until);
        }
        if self.lcd_test_until.is_none() && self.connected && self.active_page_has_content() {
            let until = self
                .next_widget_refresh
                .saturating_duration_since(now)
                .max(Duration::from_millis(100));
            delay = delay.min(until);
        }
        if self.connected
            && self.lcd_test_until.is_none()
            && self.lcd_rotate
            && !self.lcd_rotation_paused
            && !self.lcd_profile_dirty
            && self.lcd_pages.len() > 1
        {
            let until = self
                .next_page_rotate
                .saturating_duration_since(now)
                .max(Duration::from_millis(100));
            delay = delay.min(until);
        }
        if self.keyboard_should_tick() && self.keyboard_ready {
            let until = self
                .next_keyboard_tick
                .saturating_duration_since(now)
                .max(Duration::from_millis(16));
            delay = delay.min(until);
        } else if self.keyboard_reactive_active {
            delay = delay.min(Duration::from_millis(16));
        }
        if let Some(due) = self.keyboard_change_due {
            let until = due
                .saturating_duration_since(now)
                .max(Duration::from_millis(16));
            delay = delay.min(until);
        }
        if let Some(due) = self.next_keyboard_retry {
            let until = due
                .saturating_duration_since(now)
                .max(Duration::from_millis(16));
            delay = delay.min(until);
        }
        if let Some(reassert) = &self.mode_reassert {
            let due = if now < reassert.until {
                reassert.next_check
            } else {
                reassert.ignore_until
            };
            delay = delay.min(due.saturating_duration_since(now));
        }
        if let Some(due) = self.managed_next_tick() {
            delay = delay.min(due.saturating_duration_since(now));
        }
        context.request_repaint_after(delay);
    }

    fn discard_lcd_profile_changes(&mut self) {
        self.lcd_pages = self.saved_lcd_profile.pages.clone();
        self.lcd_rotate = self.saved_lcd_profile.rotate;
        self.lcd_rotate_secs = self.saved_lcd_profile.rotate_secs;
        self.lcd_rotate_custom_open = rotate_is_custom(self.lcd_rotate_secs);
        if self.lcd_page >= self.lcd_pages.len() {
            self.lcd_page = 0;
        }
        self.lcd_selected_widget = None;
        self.bmp_preview = None;
        self.lcd_thumbnails.clear();
        self.lcd_thumbnail_media.clear();
        self.gif_preview = None;
        self.sync_lcd_color_fields();
        self.next_widget_refresh = Instant::now();
        self.next_page_rotate =
            Instant::now() + Duration::from_secs(u64::from(self.lcd_rotate_secs));
        self.lcd_profile_dirty = false;
        self.preview_dirty = true;
        self.reload_active_page_media();
        if self.lcd_profile_configured {
            self.push_active_page();
        }
        self.status = "Cambios del perfil LCD descartados.".to_owned();
    }

    fn discard_binding_changes(&mut self) {
        let restore_colors = self.s_key_colors() != self.saved_s_key_colors();
        self.bindings = self.saved_bindings;
        self.app_targets = self.saved_app_targets.clone();
        self.key_extras = self.saved_key_extras.clone();
        self.bindings_dirty = false;
        if restore_colors {
            let _ = self.commands.send(WorkerCommand::SetSKeyColors(
                self.saved_s_key_colors(),
                self.preferences.lcd_nav_colors,
            ));
            self.status = "Cambios descartados; colores anteriores restaurados.".to_owned();
        } else {
            self.status =
                "Cambios descartados; se conservaron las asignaciones guardadas.".to_owned();
        }
    }

    /// Actualiza todo lo que muestra el modo activo cuando cambia el modo del EC o el modo
    /// administrado: bandeja, vista previa, miniaturas y la página física de la LCD, para que el
    /// widget de perfil activo tome de inmediato el nombre y el color nuevos.
    fn refresh_mode_indicators(&mut self) {
        let managed = self.managed_mode();
        if self.tray_mode == self.mode && self.tray_managed == managed {
            return;
        }
        self.preview_dirty = true;
        self.next_lcd_thumbnail_refresh = Instant::now();
        self.next_widget_refresh = Instant::now();
        if let Some(tray) = &self.tray {
            let tooltip = match managed {
                Some(managed) => format!("Voyager Control · {}", tr_text(managed.name)),
                None => tray_tooltip(self.mode),
            };
            let _ = tray.set_tooltip(Some(tooltip));
        }
        self.tray_mode = self.mode;
        self.tray_managed = managed;
    }

    fn choose_mode(&mut self, mode: PerformanceMode) {
        self.stop_managed();
        match apply_performance_mode(mode) {
            Ok(()) => {
                self.mode = Some(mode);
                self.refresh_mode_indicators();
                self.status = format!("Modo cambiado a {}.", mode_name(mode));
            }
            Err(error) => self.status = format!("No se pudo cambiar el modo: {error}"),
        }
    }

    fn refresh_lcd_thumbnails(&mut self, context: &egui::Context) {
        let page_count = self.lcd_pages.len();
        self.lcd_thumbnails.resize(page_count, None);
        self.lcd_thumbnail_media
            .resize(page_count, (String::new(), None));
        // Préstamos de campos disjuntos: se dibuja desde el historial y las páginas sin copiarlos.
        let widget_context = WidgetContext {
            temperature: self.temperature,
            mode: self.mode,
            managed: self.managed_mode(),
            connected: self.connected,
            history: &self.sensor_history,
        };
        for (index, (page, cached)) in self
            .lcd_pages
            .iter()
            .zip(self.lcd_thumbnail_media.iter_mut())
            .enumerate()
        {
            let background = if page.image_path.trim().is_empty() {
                None
            } else {
                if cached.0 != page.image_path {
                    cached.0.clone_from(&page.image_path);
                    cached.1 = image_file_to_bmp(&page.image_path).ok();
                }
                cached.1.as_deref()
            };
            let frame = match background {
                Some(background) => page_frame_over_bmp(page, background, &widget_context),
                None => page_frame_bmp(page, &widget_context),
            };
            let Ok(preview) = bmp_color_image(&frame) else {
                continue;
            };
            self.lcd_thumbnails[index] = Some(context.load_texture(
                format!("voyager-page-{index}"),
                preview,
                egui::TextureOptions::NEAREST,
            ));
        }
        self.next_lcd_thumbnail_refresh = Instant::now() + Duration::from_secs(1);
    }

    fn ensure_gif_preview(&mut self, context: &egui::Context) {
        if self.gif_preview_frame == Some(self.gif_frame_index) && self.gif_preview.is_some() {
            return;
        }
        let Some((frame, _)) = self.gif_frames.get(self.gif_frame_index) else {
            return;
        };
        if let Ok(preview) = bmp_color_image(frame) {
            self.gif_preview = Some(context.load_texture(
                "voyager-gif-preview",
                preview,
                egui::TextureOptions::NEAREST,
            ));
            self.gif_preview_frame = Some(self.gif_frame_index);
        }
    }

    fn set_bmp_preview(&mut self, context: &egui::Context, image: &[u8]) -> Result<(), String> {
        let preview = bmp_color_image(image)?;
        self.bmp_preview = Some(context.load_texture(
            "voyager-lcd-preview",
            preview,
            egui::TextureOptions::NEAREST,
        ));
        Ok(())
    }

    fn on_lcd_color_changed(&mut self) {
        if let Some(page) = self.lcd_pages.get_mut(self.lcd_page) {
            page.color = self.lcd_color;
        }
        self.preview_dirty = true;
        self.status = format!(
            "Color #{:02X}{:02X}{:02X} en esta página; guardá el perfil LCD para enviarlo.",
            self.lcd_color[0], self.lcd_color[1], self.lcd_color[2]
        );
    }

    fn on_lcd_nav_color_changed(&mut self, side: usize) {
        let [red, green, blue] = self.preferences.lcd_nav_colors[side];
        let applied = self.connected
            && self
                .commands
                .send(WorkerCommand::SetSKeyColors(
                    self.s_key_colors(),
                    self.preferences.lcd_nav_colors,
                ))
                .is_ok();
        let side_name = if side == 0 { "izquierda" } else { "derecha" };
        self.bar_preview.arrow_pulse = Some((side, Instant::now()));
        self.status = if applied {
            format!(
                "Color de flecha {side_name} #{red:02X}{green:02X}{blue:02X} aplicado y guardado."
            )
        } else {
            format!(
                "Color de flecha {side_name} #{red:02X}{green:02X}{blue:02X} guardado; se aplicará al conectar la barra."
            )
        };
        self.persist_preferences();
    }

    fn app_targets_ready(&self) -> bool {
        self.bindings
            .iter()
            .zip(&self.app_targets)
            .all(|(binding, target)| binding.action != 10 || !target.trim().is_empty())
    }

    fn persist_preferences(&mut self) -> bool {
        if let Err(error) = preferences_path()
            .map_err(|error| error.to_string())
            .and_then(|path| crate::profiles::save_preferences(&path, &self.preferences))
        {
            self.status = format!("No se pudieron guardar las preferencias: {error}");
            false
        } else {
            true
        }
    }

    fn select_section(&mut self, section: crate::profiles::Section) {
        self.preferences.section = section;
        self.preview_bar_color = None;
        self.persist_preferences();
    }

    fn active_profile_rich_text(&self) -> RichText {
        self.profile_store.get(self.active_profile_id).map_or_else(
            || rich_text("Sin perfil"),
            |profile| profile_name_text(&profile.name),
        )
    }

    fn open_profile_panel(&mut self, view: ProfilePanelView) {
        self.profile_panel_open = true;
        self.profile_panel_view = view;
        self.profile_delete_confirm = false;
        self.profile_search.clear();
        self.profile_preview_changed_at = None;
        match view {
            ProfilePanelView::Switch => self.selected_profile_id = self.active_profile_id,
            ProfilePanelView::Manage => {
                if let Some(profile) = self.profile_store.get(self.selected_profile_id) {
                    self.profile_name = profile.name.clone();
                }
            }
            ProfilePanelView::New => self.profile_name.clear(),
        }
    }

    fn close_profile_panel(&mut self) {
        self.profile_panel_open = false;
        self.profile_delete_confirm = false;
    }

    fn draw_profile_button(&mut self, ui: &mut egui::Ui) {
        let label = tr_text("Cambiar perfil");
        let name = self.active_profile_rich_text().text().to_owned();
        let label = ui
            .painter()
            .layout_no_wrap(label, egui::FontId::proportional(12.0), muted());
        let mut name_job = egui::text::LayoutJob::simple_singleline(
            name.clone(),
            egui::FontId::new(14.0, bar_label_family()),
            text(),
        );
        name_job.wrap.max_width = (ui.available_width() - label.size().x - 49.0).clamp(34.0, 156.0);
        name_job.wrap.max_rows = 1;
        let name_text = ui.painter().layout_job(name_job);
        let width = label.size().x + name_text.size().x + 49.0;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
        let highlight = accent_text();
        let border = if response.has_focus() || self.profile_panel_open {
            highlight
        } else {
            line()
        };
        let fill = if response.hovered() {
            theme_color(
                Color32::from_rgb(42, 54, 64),
                Color32::from_rgb(231, 236, 241),
            )
        } else {
            panel_alt()
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, fill);
        painter.rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );

        let left = rect.left() + 11.0;
        let middle = rect.center().y;
        let label_width = label.size().x;
        painter.galley(
            egui::pos2(left, middle - label.size().y / 2.0),
            label,
            muted(),
        );
        painter.galley(
            egui::pos2(left + label_width + 8.0, middle - name_text.size().y / 2.0),
            name_text,
            text(),
        );
        let chevron = egui::pos2(rect.right() - 13.0, middle);
        painter.line(
            vec![
                chevron + egui::vec2(-4.0, -2.0),
                chevron + egui::vec2(0.0, 2.0),
                chevron + egui::vec2(4.0, -2.0),
            ],
            egui::Stroke::new(1.2, muted()),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                current_language().tr_args("Cambiar perfil  {}", &[&name]),
            )
        });
        if response
            .on_hover_text(name)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.toggle_profile_switch();
        }
    }

    fn toggle_profile_switch(&mut self) {
        if self.profile_panel_open {
            self.close_profile_panel();
        } else {
            self.open_profile_panel(ProfilePanelView::Switch);
        }
    }

    fn draw_profile_section_header(&mut self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.horizontal(|ui| {
            page_title(ui, title, subtitle);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_profile_button(ui);
            });
        });
    }

    fn draw_rail(&mut self, ui: &mut egui::Ui) {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(4.0);
            ui.add(egui::Image::new((self.logo_texture.id(), Vec2::splat(32.0))).corner_radius(5));
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    plain_text("Voyager")
                        .size(22.0)
                        .color(text())
                        .family(bar_label_family()),
                );
                ui.label(
                    plain_text("Control")
                        .size(15.0)
                        .color(muted())
                        .family(bar_label_family()),
                );
            });
        });
        ui.add_space(19.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for section in [
                crate::profiles::Section::Estado,
                crate::profiles::Section::Pantalla,
                crate::profiles::Section::Teclas,
                crate::profiles::Section::Teclado,
                crate::profiles::Section::Sistema,
            ] {
                if rail_button(ui, section, self.preferences.section == section) {
                    self.select_section(section);
                }
            }
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let name = self.active_profile_rich_text();
            let label = tr_text("Perfil activo");
            let (rect, response) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 58.0), egui::Sense::click());
            let focused = response.has_focus() || self.profile_panel_open;
            let stroke = if focused { accent_text() } else { line() };
            let fill = if response.hovered() {
                theme_color(
                    Color32::from_rgb(42, 54, 64),
                    Color32::from_rgb(230, 235, 240),
                )
            } else {
                panel_alt()
            };
            let painter = ui.painter();
            painter.rect_filled(rect, 6.0, fill);
            painter.rect_stroke(
                rect,
                6.0,
                egui::Stroke::new(1.0, stroke),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.left_top() + egui::vec2(10.0, 10.0),
                egui::Align2::LEFT_TOP,
                &label,
                egui::FontId::proportional(11.0),
                muted(),
            );
            let mut name_job = egui::text::LayoutJob::simple_singleline(
                name.text().to_owned(),
                egui::FontId::new(15.0, bar_label_family()),
                text(),
            );
            name_job.wrap.max_width = rect.width() - 20.0;
            name_job.wrap.max_rows = 1;
            painter.galley(
                rect.left_top() + egui::vec2(10.0, 29.0),
                painter.layout_job(name_job),
                text(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    format!("{label} · {}", name.text()),
                )
            });
            if response
                .on_hover_text(name.text())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.toggle_profile_switch();
            }
            if ui
                .add_enabled(
                    self.tray.is_some(),
                    egui::Button::new(rich_text("Ocultar").size(12.0).color(muted())).frame(false),
                )
                .clicked()
            {
                self.pending_hide = true;
            }
        });
    }
}

impl eframe::App for VoyagerApp {
    fn logic(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        self.handle_tray_events(context, frame);
        if self.instance.take_activation() {
            self.pending_show = true;
            self.pending_hide = false;
        }
        #[cfg(target_os = "linux")]
        if platform::termination_requested() && !self.quit_requested {
            self.quit_app(context);
        }
        if self.pending_show {
            self.pending_show = false;
            self.show_window(context, frame);
        }
        if self.pending_hide {
            self.pending_hide = false;
            self.hide_to_tray(context, frame);
        }
        if !self.quit_requested && context.input(|input| input.viewport().close_requested()) {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.tray.is_some() {
                self.hide_to_tray(context, frame);
            } else {
                self.request_draft_transition(DraftTransition::Quit, context);
            }
        }
        self.update_window_geometry(frame);
        if !self.quit_requested {
            self.poll_worker();
            self.tick_mode_reassert();
            self.tick_managed();
            self.schedule_repaint(context);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.window_visible {
            return;
        }
        egui::Panel::bottom("voyager_status_bar")
            .exact_size(40.0)
            .frame(
                egui::Frame::new()
                    .fill(panel())
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ui, |ui| self.draw_status_bar(ui));
        egui::Panel::left("voyager_navigation")
            .exact_size(164.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(panel())
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ui, |ui| self.draw_rail(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg()).inner_margin(18.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width().min(1580.0);
                        let inset = (ui.available_width() - width) / 2.0;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(inset);
                            ui.allocate_ui_with_layout(
                                egui::vec2(width, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(width);
                                    ui.spacing_mut().item_spacing.x = 9.0;
                                    match self.preferences.section {
                                        crate::profiles::Section::Estado => self.draw_estado(ui),
                                        crate::profiles::Section::Pantalla => self.draw_lcd(ui),
                                        crate::profiles::Section::Teclas => {
                                            self.draw_key_assignments(ui)
                                        }
                                        crate::profiles::Section::Teclado => {
                                            self.draw_keyboard_card(ui)
                                        }
                                        crate::profiles::Section::Sistema => self.draw_system(ui),
                                    }
                                    ui.add_space(6.0);
                                },
                            );
                        });
                    });
            });
        self.draw_profile_panel(ui.ctx());
        self.draw_draft_dialog(ui.ctx());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_window_geometry();
        self.stop_managed();
        self.stop_worker.store(true, Ordering::Relaxed);
        stop_raw_keyboard_listener();
        let _ = self.commands.send(WorkerCommand::Stop);
        if let Some(mode_thread) = &self.mode_thread {
            mode_thread.thread().unpark();
        }
        self.tray.take();
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        MenuEvent::set_event_handler(None::<fn(MenuEvent)>);
        // El worker HID restaura el modo de firmware de la barra al terminar; se le da un
        // plazo acotado para que una llamada bloqueada del sistema no impida cerrar.
        join_workers_with_deadline(
            [
                std::mem::take(&mut self.hid_thread),
                std::mem::take(&mut self.raw_keyboard_thread),
                std::mem::take(&mut self.mode_thread),
            ]
            .into_iter()
            .flatten()
            .collect(),
            WORKER_EXIT_TIMEOUT,
        );
    }
}

/// Plazo máximo para que los workers terminen al salir.
const WORKER_EXIT_TIMEOUT: Duration = Duration::from_secs(3);

/// Espera a que terminen los hilos hasta `limit`. Devuelve cuántos siguen activos;
/// esos hilos se abandonan y finalizan con el proceso.
fn join_workers_with_deadline(mut pending: Vec<thread::JoinHandle<()>>, limit: Duration) -> usize {
    let deadline = Instant::now() + limit;
    loop {
        let mut index = 0;
        while index < pending.len() {
            if pending[index].is_finished() {
                let _ = pending.swap_remove(index).join();
            } else {
                index += 1;
            }
        }
        if pending.is_empty() || Instant::now() >= deadline {
            return pending.len();
        }
        thread::sleep(Duration::from_millis(10));
    }
}

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::i18n::Language;

const PREFERENCES_MAGIC: &[u8] = b"VPREF\x04";
const LEGACY_PREFERENCES_MAGIC: &[u8] = b"VPREF\x01";
const LEGACY_V2_PREFERENCES_MAGIC: &[u8] = b"VPREF\x02";
const LEGACY_V3_PREFERENCES_MAGIC: &[u8] = b"VPREF\x03";
const PREFERENCES_SIZE: usize = 20;
const PROFILES_MAGIC: &[u8] = b"VPROF\x01";
const PORTABLE_PROFILE_MAGIC: &[u8] = b"VPORT\x01";
const MAX_PROFILES: usize = 32;
const MAX_PAYLOAD: usize = 8 * 1024 * 1024;
const MAX_PROFILES_FILE: usize = 64 * 1024 * 1024;
const LEGACY_DEFAULT_PROFILE_NAME: &str = "Último usado";
pub const DEFAULT_PROFILE_NAME: &str = "Predeterminado";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Estado,
    Pantalla,
    Teclas,
    Teclado,
    Sistema,
}

impl Section {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Estado => "Estado",
            Self::Pantalla => "Pantalla",
            Self::Teclas => "Teclas S",
            Self::Teclado => "Teclado",
            Self::Sistema => "Sistema",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Estado),
            1 => Some(Self::Pantalla),
            2 => Some(Self::Teclas),
            3 => Some(Self::Teclado),
            4 => Some(Self::Sistema),
            _ => None,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Estado => 0,
            Self::Pantalla => 1,
            Self::Teclas => 2,
            Self::Teclado => 3,
            Self::Sistema => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppPreferences {
    pub theme_dark: bool,
    pub section: Section,
    pub start_in_tray: bool,
    pub startup_profile_id: u32,
    pub lcd_nav_colors: [[u8; 3]; 2],
    pub language: Language,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme_dark: true,
            section: Section::Estado,
            start_in_tray: false,
            startup_profile_id: 0,
            lcd_nav_colors: [[246, 190, 0]; 2],
            language: Language::Spanish,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileSnapshot {
    pub mode: Option<u32>,
    pub keys: Vec<u8>,
    pub apps: Vec<u8>,
    pub extras: Vec<u8>,
    pub screen: Vec<u8>,
    pub keyboard: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserProfile {
    pub id: u32,
    pub name: String,
    pub snapshot: ProfileSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileStore {
    pub profiles: Vec<UserProfile>,
    pub next_id: u32,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            next_id: 1,
        }
    }
}

impl ProfileStore {
    pub fn get(&self, id: u32) -> Option<&UserProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn upsert(&mut self, profile: UserProfile) -> Result<(), String> {
        let next_id = profile
            .id
            .checked_add(1)
            .ok_or_else(|| "profile ID has no successor".to_string())?;
        let old_next_id = self.next_id;
        let old_index = self.profiles.iter().position(|item| item.id == profile.id);
        let old_profile = match old_index {
            Some(index) => Some(std::mem::replace(&mut self.profiles[index], profile)),
            None => {
                self.profiles.push(profile);
                None
            }
        };
        self.next_id = self.next_id.max(next_id);

        if let Err(error) = validate_store(self) {
            self.next_id = old_next_id;
            if let (Some(index), Some(old_profile)) = (old_index, old_profile) {
                self.profiles[index] = old_profile;
            } else {
                self.profiles.pop();
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn remove(&mut self, id: u32) -> Result<(), String> {
        let index = self
            .profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or_else(|| format!("profile {id} does not exist"))?;
        if self.profiles.len() == 1 {
            return Err("at least one profile must remain".to_string());
        }
        self.profiles.remove(index);
        Ok(())
    }

    pub fn set_startup(&self, id: u32) -> Result<(), String> {
        if id == 0 || self.get(id).is_some() {
            Ok(())
        } else {
            Err(format!("profile {id} does not exist"))
        }
    }

    pub fn add_blank_profile(
        &mut self,
        name: &str,
        current_snapshot: ProfileSnapshot,
        blank_snapshot: ProfileSnapshot,
    ) -> Result<(u32, u32), String> {
        let name = name.trim();
        if name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME) {
            return Err("el nombre Predeterminado está reservado".to_owned());
        }

        let previous = self.clone();
        if let Some(existing) = self
            .profiles
            .iter()
            .find(|profile| profile.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME))
        {
            let default_id = existing.id;
            let new_id = self.next_id;
            let new_profile = UserProfile {
                id: new_id,
                name: name.to_owned(),
                snapshot: blank_snapshot,
            };
            if let Err(error) = self.upsert(new_profile) {
                *self = previous;
                return Err(error);
            }
            return Ok((default_id, new_id));
        }

        let default_id = self
            .profiles
            .iter()
            .find(|profile| {
                profile.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME)
                    || profile
                        .name
                        .eq_ignore_ascii_case(LEGACY_DEFAULT_PROFILE_NAME)
            })
            .map_or(self.next_id, |profile| profile.id);

        let default_profile = UserProfile {
            id: default_id,
            name: DEFAULT_PROFILE_NAME.to_owned(),
            snapshot: current_snapshot,
        };
        if let Err(error) = self.upsert(default_profile) {
            *self = previous;
            return Err(error);
        }

        let new_id = self.next_id;
        let new_profile = UserProfile {
            id: new_id,
            name: name.to_owned(),
            snapshot: blank_snapshot,
        };
        if let Err(error) = self.upsert(new_profile) {
            *self = previous;
            return Err(error);
        }
        Ok((default_id, new_id))
    }

    pub fn ensure_default(&mut self, snapshot: ProfileSnapshot) -> bool {
        if !self.profiles.is_empty() {
            return false;
        }
        self.profiles.push(UserProfile {
            id: 1,
            name: DEFAULT_PROFILE_NAME.to_owned(),
            snapshot,
        });
        self.next_id = 2;
        true
    }

    pub fn generic_profile_name(&self, language: Language) -> String {
        let prefix = match language {
            Language::Spanish => "Perfil",
            Language::English => "Profile",
        };
        (1..)
            .map(|number| format!("{prefix} {number}"))
            .find(|candidate| {
                !self
                    .profiles
                    .iter()
                    .any(|profile| profile.name.trim().to_lowercase() == candidate.to_lowercase())
            })
            .expect("profile numbering always has an available name")
    }
}

pub fn load_preferences(path: &Path) -> Result<AppPreferences, String> {
    let bytes = match read_limited(path, PREFERENCES_SIZE) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(AppPreferences::default()),
        Err(error) => return Err(format!("could not read preferences: {error}")),
    };
    decode_preferences(&bytes)
}

pub fn save_preferences(path: &Path, prefs: &AppPreferences) -> Result<(), String> {
    let mut bytes = Vec::with_capacity(PREFERENCES_SIZE);
    bytes.extend_from_slice(PREFERENCES_MAGIC);
    bytes.push(u8::from(prefs.theme_dark));
    bytes.push(prefs.section.to_u8());
    bytes.push(u8::from(prefs.start_in_tray));
    bytes.extend_from_slice(&prefs.startup_profile_id.to_le_bytes());
    bytes.extend_from_slice(&prefs.lcd_nav_colors[0]);
    bytes.extend_from_slice(&prefs.lcd_nav_colors[1]);
    bytes.push(prefs.language.to_u8());
    atomic_write(path, &bytes).map_err(|error| format!("could not save preferences: {error}"))
}

pub fn load_profiles(path: &Path) -> Result<ProfileStore, String> {
    let bytes = match read_limited(path, MAX_PROFILES_FILE) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(ProfileStore::default()),
        Err(error) => return Err(format!("could not read profiles: {error}")),
    };
    decode_profiles(&bytes)
}

pub fn save_profiles(path: &Path, store: &ProfileStore) -> Result<(), String> {
    let bytes = encode_profiles(store)?;
    atomic_write(path, &bytes).map_err(|error| format!("could not save profiles: {error}"))
}

pub fn export_portable_profile(path: &Path, mut profile: UserProfile) -> Result<(), String> {
    let mut lcd = crate::decode_lcd_profile(&profile.snapshot.screen)?;
    let mut backgrounds = Vec::with_capacity(lcd.pages.len());
    for page in &mut lcd.pages {
        let source = std::mem::take(&mut page.image_path);
        let bytes = if source.is_empty() {
            Vec::new()
        } else {
            let bytes = read_limited(Path::new(&source), MAX_PAYLOAD)
                .map_err(|error| format!("No se pudo incluir un fondo del perfil: {error}"))?;
            background_extension(&bytes)?;
            bytes
        };
        backgrounds.push(bytes);
    }
    profile.id = 1;
    profile.snapshot.screen = crate::encode_lcd_profile(&lcd)?;
    let payload = encode_profiles(&ProfileStore {
        profiles: vec![profile],
        next_id: 2,
    })?;
    let mut bytes = PORTABLE_PROFILE_MAGIC.to_vec();
    push_u32(&mut bytes, payload.len() as u32);
    bytes.extend_from_slice(&payload);
    for background in backgrounds {
        if bytes.len() + 4 + background.len() > MAX_PROFILES_FILE {
            return Err("El respaldo supera 64 MiB.".to_owned());
        }
        push_u32(&mut bytes, background.len() as u32);
        bytes.extend_from_slice(&background);
    }
    atomic_write(path, &bytes).map_err(|error| error.to_string())
}

fn background_extension(bytes: &[u8]) -> Result<&'static str, String> {
    let invalid = || "El respaldo contiene un fondo inválido o incompatible.".to_owned();
    let format = image::guess_format(bytes).map_err(|_| invalid())?;
    let (extension, dimensions) = match format {
        image::ImageFormat::Gif => {
            let header = bytes.get(6..10).ok_or_else(invalid)?;
            (
                "gif",
                (
                    u32::from(u16::from_le_bytes([header[0], header[1]])),
                    u32::from(u16::from_le_bytes([header[2], header[3]])),
                ),
            )
        }
        image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Bmp => {
            let dimensions = image::ImageReader::with_format(io::Cursor::new(bytes), format)
                .into_dimensions()
                .map_err(|_| invalid())?;
            (format.extensions_str()[0], dimensions)
        }
        _ => return Err(invalid()),
    };
    let (width, height) = dimensions;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 32_000_000 {
        return Err(invalid());
    }
    Ok(extension)
}

pub fn import_portable_profile(
    path: &Path,
    assets: &Path,
    store_path: &Path,
    store: &mut ProfileStore,
) -> Result<u32, String> {
    let bytes = read_limited(path, MAX_PROFILES_FILE).map_err(|error| error.to_string())?;
    let mut decoder = Decoder::new(&bytes);
    if decoder.take(PORTABLE_PROFILE_MAGIC.len())? != PORTABLE_PROFILE_MAGIC {
        return Err("El archivo no es un respaldo de Voyager Control.".to_owned());
    }
    let payload_len = decoder.u32()? as usize;
    let mut backup = decode_profiles(decoder.take(payload_len)?)?;
    if backup.profiles.len() != 1 {
        return Err("El respaldo debe contener un solo perfil.".to_owned());
    }
    let mut profile = backup.profiles.remove(0);
    crate::decode_key_bindings(&profile.snapshot.keys)?;
    crate::decode_app_targets(&profile.snapshot.apps).map_err(|error| error.to_string())?;
    crate::decode_key_extras(&profile.snapshot.extras)?;
    if crate::decode_keyboard_settings(&profile.snapshot.keyboard).is_none() {
        return Err("El respaldo contiene ajustes de teclado inválidos.".to_owned());
    }
    let mut lcd = crate::decode_lcd_profile(&profile.snapshot.screen)?;
    let mut backgrounds = Vec::new();
    for (index, page) in lcd.pages.iter().enumerate() {
        if !page.image_path.is_empty() {
            return Err("El respaldo contiene una ruta externa de imagen.".to_owned());
        }
        let len = decoder.u32()? as usize;
        if len > MAX_PAYLOAD {
            return Err("Un fondo del respaldo supera 8 MiB.".to_owned());
        }
        let bytes = decoder.take(len)?;
        if !bytes.is_empty() {
            backgrounds.push((index, background_extension(bytes)?, bytes));
        }
    }
    decoder.finish()?;

    profile.id = store.next_id;
    profile.name = imported_profile_name(store, &profile.name);
    let id = profile.id;
    let mut next = store.clone();
    next.upsert(profile.clone())?;
    let mut written = Vec::new();
    let directory = if backgrounds.is_empty() {
        None
    } else {
        fs::create_dir_all(assets).map_err(|error| error.to_string())?;
        Some(loop {
            let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let directory = assets.join(format!("perfil-{id}-{}-{seq}", std::process::id()));
            match fs::create_dir(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.to_string()),
            }
        })
    };
    let result = (|| {
        for (index, extension, bytes) in backgrounds {
            let path = directory
                .as_ref()
                .expect("los fondos tienen directorio")
                .join(format!("pagina-{}.{extension}", index + 1));
            let mut target = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|error| error.to_string())?;
            written.push(path.clone());
            target
                .write_all(bytes)
                .and_then(|()| target.sync_all())
                .map_err(|error| error.to_string())?;
            lcd.pages[index].image_path = path
                .to_str()
                .ok_or_else(|| "La ruta de fondos no es válida.".to_owned())?
                .to_owned();
        }
        profile.snapshot.screen = crate::encode_lcd_profile(&lcd)?;
        next.upsert(profile)?;
        save_profiles(store_path, &next)?;
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        for path in written {
            let _ = fs::remove_file(path);
        }
        if let Some(directory) = directory {
            let _ = fs::remove_dir(directory);
        }
        return Err(error);
    }
    *store = next;
    Ok(id)
}

fn imported_profile_name(store: &ProfileStore, name: &str) -> String {
    let exists = |candidate: &str| {
        store
            .profiles
            .iter()
            .any(|profile| profile.name.to_lowercase() == candidate.to_lowercase())
    };
    if !exists(name) {
        return name.to_owned();
    }
    for index in 2.. {
        let suffix = format!(" ({index})");
        let prefix = name.floor_char_boundary(48 - suffix.len());
        let candidate = format!("{}{suffix}", name[..prefix].trim_end());
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

pub(crate) fn encode_profiles(store: &ProfileStore) -> Result<Vec<u8>, String> {
    let capacity = validate_store(store)?;
    let mut bytes = Vec::with_capacity(capacity);
    bytes.extend_from_slice(PROFILES_MAGIC);
    push_u32(&mut bytes, store.next_id);
    push_u32(&mut bytes, store.profiles.len() as u32);
    for profile in &store.profiles {
        push_u32(&mut bytes, profile.id);
        bytes.push(profile.name.len() as u8);
        bytes.extend_from_slice(profile.name.as_bytes());
        match profile.snapshot.mode {
            Some(mode) => {
                bytes.push(0x80);
                push_u32(&mut bytes, mode);
            }
            None => bytes.push(0x00),
        }
        for payload in [
            &profile.snapshot.keys,
            &profile.snapshot.apps,
            &profile.snapshot.extras,
            &profile.snapshot.screen,
            &profile.snapshot.keyboard,
        ] {
            push_u32(&mut bytes, payload.len() as u32);
            bytes.extend_from_slice(payload);
        }
    }
    Ok(bytes)
}

pub fn preserve_unreadable_profiles(path: &Path) -> io::Result<()> {
    let mut original = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    loop {
        let backup = path.with_extension(format!(
            "unreadable-{}-{}.bin",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(mut file) => {
                let result = io::copy(&mut original, &mut file).and_then(|_| file.sync_all());
                drop(file);
                if result.is_err() {
                    let _ = fs::remove_file(backup);
                }
                return result;
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

fn validate_profile(profile: &UserProfile) -> Result<(), String> {
    if profile.id == 0 {
        return Err("profile ID must be nonzero".to_string());
    }
    if profile.name.is_empty() || profile.name.len() > 48 || profile.name.trim().is_empty() {
        return Err("profile name must be 1..=48 bytes and not blank".to_string());
    }
    if profile
        .snapshot
        .mode
        .is_some_and(|mode| !matches!(mode, 0x00 | 0x80 | 0x10 | 0xA0))
    {
        return Err("profile performance mode is invalid".to_string());
    }
    for payload in [
        &profile.snapshot.keys,
        &profile.snapshot.apps,
        &profile.snapshot.extras,
        &profile.snapshot.screen,
        &profile.snapshot.keyboard,
    ] {
        if payload.len() > MAX_PAYLOAD {
            return Err("profile payload exceeds 8 MiB".to_string());
        }
    }
    Ok(())
}

fn validate_store(store: &ProfileStore) -> Result<usize, String> {
    if store.next_id == 0 {
        return Err("next profile ID must be nonzero".to_string());
    }
    if store.profiles.len() > MAX_PROFILES {
        return Err("profile count exceeds 32".to_string());
    }

    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut size = PROFILES_MAGIC.len() + 8;
    for profile in &store.profiles {
        validate_profile(profile)?;
        if !ids.insert(profile.id) {
            return Err(format!("duplicate profile ID {}", profile.id));
        }
        if !names.insert(profile.name.to_lowercase()) {
            return Err(format!("duplicate profile name {}", profile.name));
        }
        if profile.id >= store.next_id {
            return Err(format!("next profile ID must exceed {}", profile.id));
        }
        size = size
            .checked_add(4 + 1 + profile.name.len() + 1 + 5 * 4)
            .ok_or_else(|| "profile data is too large".to_string())?;
        if profile.snapshot.mode.is_some() {
            size += 4;
        }
        for payload in [
            &profile.snapshot.keys,
            &profile.snapshot.apps,
            &profile.snapshot.extras,
            &profile.snapshot.screen,
            &profile.snapshot.keyboard,
        ] {
            size = size
                .checked_add(payload.len())
                .ok_or_else(|| "profile data is too large".to_string())?;
        }
        if size > MAX_PROFILES_FILE {
            return Err("profile data exceeds 64 MiB".to_string());
        }
    }
    Ok(size)
}

fn decode_preferences(bytes: &[u8]) -> Result<AppPreferences, String> {
    let mut decoder = Decoder::new(bytes);
    let magic = decoder.take(PREFERENCES_MAGIC.len())?;
    let version = match magic {
        magic if magic == LEGACY_PREFERENCES_MAGIC => 1,
        magic if magic == LEGACY_V2_PREFERENCES_MAGIC => 2,
        magic if magic == LEGACY_V3_PREFERENCES_MAGIC => 3,
        magic if magic == PREFERENCES_MAGIC => 4,
        _ => return Err("invalid preferences magic".to_string()),
    };
    let mut prefs = AppPreferences {
        theme_dark: decoder.bool()?,
        section: Section::from_u8(decoder.u8()?)
            .ok_or_else(|| "invalid preferences section".to_string())?,
        start_in_tray: decoder.bool()?,
        startup_profile_id: decoder.u32()?,
        ..AppPreferences::default()
    };
    if version >= 2 {
        let shared = [decoder.u8()?, decoder.u8()?, decoder.u8()?];
        prefs.lcd_nav_colors = [shared; 2];
    }
    if version >= 4 {
        prefs.lcd_nav_colors[1] = [decoder.u8()?, decoder.u8()?, decoder.u8()?];
    }
    if version >= 3 {
        prefs.language = Language::from_u8(decoder.u8()?)
            .ok_or_else(|| "invalid preferences language".to_string())?;
    }
    decoder.finish()?;
    Ok(prefs)
}

fn decode_profiles(bytes: &[u8]) -> Result<ProfileStore, String> {
    let mut decoder = Decoder::new(bytes);
    if decoder.take(PROFILES_MAGIC.len())? != PROFILES_MAGIC {
        return Err("invalid profiles magic".to_string());
    }
    let next_id = decoder.u32()?;
    let count = decoder.u32()?;
    if count > MAX_PROFILES as u32 {
        return Err("profile count exceeds 32".to_string());
    }

    let mut profiles = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = decoder.u32()?;
        let name_len = decoder.u8()? as usize;
        if !(1..=48).contains(&name_len) {
            return Err("profile name must be 1..=48 bytes".to_string());
        }
        let name = std::str::from_utf8(decoder.take(name_len)?)
            .map_err(|_| "profile name is not valid UTF-8".to_string())?
            .to_string();
        let mode = match decoder.u8()? {
            0x00 | 0x10 => None,
            0x80 | 0xA0 => Some(decoder.u32()?),
            _ => return Err("invalid profile mode flag".to_string()),
        };
        let snapshot = ProfileSnapshot {
            mode,
            keys: decoder.payload()?,
            apps: decoder.payload()?,
            extras: decoder.payload()?,
            screen: decoder.payload()?,
            keyboard: decoder.payload()?,
        };
        profiles.push(UserProfile { id, name, snapshot });
    }
    decoder.finish()?;

    let store = ProfileStore { profiles, next_id };
    validate_store(&store)?;
    Ok(store)
}

struct Decoder<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Decoder<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(len)
            .ok_or_else(|| "invalid file length".to_string())?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| "unexpected end of file".to_string())?;
        self.offset = end;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, String> {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(self.take(4)?);
        Ok(u32::from_le_bytes(bytes))
    }

    fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid boolean byte".to_string()),
        }
    }

    fn payload(&mut self) -> Result<Vec<u8>, String> {
        let len = self.u32()?;
        if len > MAX_PAYLOAD as u32 {
            return Err("profile payload exceeds 8 MiB".to_string());
        }
        Ok(self.take(len as usize)?.to_vec())
    }

    fn finish(self) -> Result<(), String> {
        if self.offset == self.bytes.len() {
            Ok(())
        } else {
            Err("trailing bytes in file".to_string())
        }
    }
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn read_limited(path: &Path, max_len: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(max_len as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max_len {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "file exceeds maximum size",
        ));
    }
    Ok(bytes)
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, mut file) = loop {
        let temp_path = temporary_path(path);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => break (temp_path, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };

    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)
    })();
    let _ = fs::remove_file(&temp_path);
    result
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    if let Some(file_name) = path.file_name() {
        name.push(file_name);
    }
    name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempPath(PathBuf);

    impl TempPath {
        fn new(label: &str) -> Self {
            Self(std::env::temp_dir().join(format!(
                "icue-profiles-{}-{}-{label}",
                std::process::id(),
                TEST_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
            )))
        }
    }

    impl Drop for TempPath {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn snapshot() -> ProfileSnapshot {
        ProfileSnapshot {
            mode: Some(0x80),
            keys: vec![1, 2, 3],
            apps: vec![4, 5],
            extras: vec![6],
            screen: vec![7, 8, 9],
            keyboard: vec![10, 11],
        }
    }

    fn profile(id: u32, name: &str) -> UserProfile {
        UserProfile {
            id,
            name: name.to_string(),
            snapshot: ProfileSnapshot {
                mode: None,
                keys: Vec::new(),
                apps: Vec::new(),
                extras: Vec::new(),
                screen: Vec::new(),
                keyboard: Vec::new(),
            },
        }
    }

    fn raw_v2_preferences(theme: u8, section: u8, tray: u8, startup: u32) -> Vec<u8> {
        let mut bytes = LEGACY_V2_PREFERENCES_MAGIC.to_vec();
        bytes.extend_from_slice(&[theme, section, tray]);
        bytes.extend_from_slice(&startup.to_le_bytes());
        bytes.extend_from_slice(&AppPreferences::default().lcd_nav_colors[0]);
        bytes
    }

    fn raw_v3_preferences(
        theme: u8,
        section: u8,
        tray: u8,
        startup: u32,
        nav: [u8; 3],
        language: u8,
    ) -> Vec<u8> {
        let mut bytes = LEGACY_V3_PREFERENCES_MAGIC.to_vec();
        bytes.extend_from_slice(&[theme, section, tray]);
        bytes.extend_from_slice(&startup.to_le_bytes());
        bytes.extend_from_slice(&nav);
        bytes.push(language);
        bytes
    }

    fn raw_v1_preferences(theme: u8, section: u8, tray: u8, startup: u32) -> Vec<u8> {
        let mut bytes = LEGACY_PREFERENCES_MAGIC.to_vec();
        bytes.extend_from_slice(&[theme, section, tray]);
        bytes.extend_from_slice(&startup.to_le_bytes());
        bytes
    }

    fn raw_profile(profile: &UserProfile) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&profile.id.to_le_bytes());
        bytes.push(profile.name.len() as u8);
        bytes.extend_from_slice(profile.name.as_bytes());
        match profile.snapshot.mode {
            Some(mode) => {
                bytes.push(0x80);
                bytes.extend_from_slice(&mode.to_le_bytes());
            }
            None => bytes.push(0x00),
        }
        for payload in [
            &profile.snapshot.keys,
            &profile.snapshot.apps,
            &profile.snapshot.extras,
            &profile.snapshot.screen,
            &profile.snapshot.keyboard,
        ] {
            bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            bytes.extend_from_slice(payload);
        }
        bytes
    }

    fn raw_store(next_id: u32, profiles: &[UserProfile]) -> Vec<u8> {
        let mut bytes = PROFILES_MAGIC.to_vec();
        bytes.extend_from_slice(&next_id.to_le_bytes());
        bytes.extend_from_slice(&(profiles.len() as u32).to_le_bytes());
        for profile in profiles {
            bytes.extend_from_slice(&raw_profile(profile));
        }
        bytes
    }

    #[test]
    fn preferences_roundtrip_and_validation() {
        let default = AppPreferences::default();
        assert!(default.theme_dark);
        assert_eq!(default.section, Section::Estado);
        assert!(!default.start_in_tray);
        assert_eq!(default.startup_profile_id, 0);
        assert_eq!(default.lcd_nav_colors, [[246, 190, 0]; 2]);
        assert_eq!(default.language, Language::Spanish);
        for section in [
            Section::Estado,
            Section::Pantalla,
            Section::Teclas,
            Section::Teclado,
            Section::Sistema,
        ] {
            assert_eq!(Section::from_u8(section.to_u8()), Some(section));
            assert!(!section.label().is_empty());
        }
        assert_eq!(Section::from_u8(5), None);

        let path = TempPath::new("prefs.bin");
        assert_eq!(load_preferences(&path.0), Ok(default));
        let prefs = AppPreferences {
            theme_dark: false,
            section: Section::Teclado,
            start_in_tray: false,
            startup_profile_id: 42,
            lcd_nav_colors: [[12, 34, 56], [65, 43, 21]],
            language: Language::English,
        };
        save_preferences(&path.0, &prefs).unwrap();
        let bytes = fs::read(&path.0).unwrap();
        assert_eq!(bytes.len(), PREFERENCES_SIZE);
        assert_eq!(&bytes[..PREFERENCES_MAGIC.len()], PREFERENCES_MAGIC);
        assert_eq!(*bytes.last().unwrap(), Language::English.to_u8());
        assert_eq!(load_preferences(&path.0), Ok(prefs));
        save_preferences(&path.0, &default).unwrap();
        assert_eq!(load_preferences(&path.0), Ok(default));

        let mut truncated = raw_v2_preferences(1, 0, 1, 1);
        truncated.pop();
        let mut trailing = raw_v2_preferences(1, 0, 1, 1);
        trailing.push(0);
        let mut invalid_language = PREFERENCES_MAGIC.to_vec();
        invalid_language.extend_from_slice(&[1, 0, 1]);
        invalid_language.extend_from_slice(&1_u32.to_le_bytes());
        invalid_language.extend_from_slice(&AppPreferences::default().lcd_nav_colors[0]);
        invalid_language.extend_from_slice(&AppPreferences::default().lcd_nav_colors[1]);
        invalid_language.push(2);
        for invalid in [
            b"BADMAGIC".to_vec(),
            raw_v2_preferences(2, 0, 1, 1),
            raw_v2_preferences(1, 5, 1, 1),
            raw_v2_preferences(1, 0, 2, 1),
            invalid_language,
            truncated,
            trailing,
        ] {
            fs::write(&path.0, invalid).unwrap();
            assert!(load_preferences(&path.0).is_err());
        }
    }

    #[test]
    fn legacy_preferences_default_to_spanish() {
        let path = TempPath::new("legacy-prefs.bin");
        for bytes in [
            raw_v1_preferences(1, 2, 1, 7),
            raw_v2_preferences(0, 4, 1, 9),
        ] {
            fs::write(&path.0, bytes).unwrap();
            let prefs = load_preferences(&path.0).unwrap();
            assert_eq!(prefs.language, Language::Spanish);
            assert!(prefs.start_in_tray);
        }
    }

    #[test]
    fn preferences_roundtrip_keeps_english_and_both_arrow_colors() {
        let path = TempPath::new("english-prefs.bin");
        let prefs = AppPreferences {
            theme_dark: false,
            section: Section::Sistema,
            start_in_tray: true,
            startup_profile_id: 23,
            lcd_nav_colors: [[1, 2, 3], [4, 5, 6]],
            language: Language::English,
        };
        save_preferences(&path.0, &prefs).unwrap();
        assert_eq!(load_preferences(&path.0), Ok(prefs));
    }

    #[test]
    fn v3_preferences_share_one_arrow_color() {
        let path = TempPath::new("v3-prefs.bin");
        fs::write(&path.0, raw_v3_preferences(1, 2, 0, 0, [7, 8, 9], 1)).unwrap();
        let prefs = load_preferences(&path.0).unwrap();
        assert_eq!(prefs.lcd_nav_colors, [[7, 8, 9]; 2]);
        assert_eq!(prefs.language, Language::English);
    }

    #[test]
    fn portable_profile_restores_embedded_background_and_keeps_existing_profiles() {
        let directory = TempPath::new("portable");
        fs::create_dir(&directory.0).unwrap();
        let source = directory.0.join("original.png");
        image::RgbImage::from_pixel(2, 2, image::Rgb([44, 22, 11]))
            .save(&source)
            .unwrap();
        let original = fs::read(&source).unwrap();
        let mut lcd = crate::LcdProfile::default();
        lcd.pages[0].image_path = source.to_str().unwrap().to_owned();
        let profile = UserProfile {
            id: 19,
            name: "Diseño".to_owned(),
            snapshot: ProfileSnapshot {
                mode: Some(0x80),
                keys: crate::encode_key_bindings(&crate::default_key_bindings()),
                apps: crate::encode_app_targets(&std::array::from_fn(|_| String::new())).unwrap(),
                extras: crate::encode_key_extras(&std::array::from_fn(|_| {
                    crate::KeyExtra::default()
                }))
                .unwrap(),
                screen: crate::encode_lcd_profile(&lcd).unwrap(),
                keyboard: crate::encode_keyboard_settings(&crate::KeyboardSettings::default()),
            },
        };
        let backup = directory.0.join("export.voyager");
        export_portable_profile(&backup, profile.clone()).unwrap();
        fs::remove_file(&source).unwrap();
        let store_path = directory.0.join("profiles.bin");
        let assets = directory.0.join("fondos");
        let mut store = ProfileStore::default();
        let existing = UserProfile {
            id: 1,
            ..profile.clone()
        };
        store.upsert(existing.clone()).unwrap();
        let mut damaged = fs::read(&backup).unwrap();
        damaged.pop();
        let invalid = directory.0.join("damaged.voyager");
        fs::write(&invalid, damaged).unwrap();
        assert!(import_portable_profile(&invalid, &assets, &store_path, &mut store).is_err());
        assert_eq!(store.profiles, vec![existing.clone()]);
        assert!(!assets.exists());
        let id = import_portable_profile(&backup, &assets, &store_path, &mut store).unwrap();
        let imported = store.get(id).unwrap();
        assert_eq!(imported.name, "Diseño (2)");
        assert_eq!(store.get(1), Some(&existing));
        assert_eq!(imported.snapshot.keyboard, profile.snapshot.keyboard);
        let lcd = crate::decode_lcd_profile(&imported.snapshot.screen).unwrap();
        let restored = Path::new(&lcd.pages[0].image_path);
        assert!(restored.starts_with(&assets));
        assert_eq!(fs::read(restored).unwrap(), original);
        assert_eq!(load_profiles(&store_path).unwrap(), store);
        fs::remove_file(restored).unwrap();
        fs::remove_dir(restored.parent().unwrap()).unwrap();
        fs::remove_dir(assets).unwrap();
        for path in [backup, invalid, store_path] {
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(&directory.0).unwrap();
    }

    #[test]
    fn profiles_roundtrip_with_unicode_name() {
        let path = TempPath::new("profiles.bin");
        assert_eq!(load_profiles(&path.0), Ok(ProfileStore::default()));
        let mut store = ProfileStore::default();
        let mut unicode = profile(1, "Último usado 🎮");
        unicode.snapshot = snapshot();
        store.upsert(unicode.clone()).unwrap();
        assert_eq!(store.next_id, 2);
        save_profiles(&path.0, &store).unwrap();
        assert_eq!(load_profiles(&path.0), Ok(store.clone()));

        store.upsert(profile(2, "Trabajo")).unwrap();
        save_profiles(&path.0, &store).unwrap();
        assert_eq!(load_profiles(&path.0), Ok(store));
    }

    #[test]
    fn profiles_reject_corrupt_and_oversized_inputs() {
        let path = TempPath::new("corrupt-profiles.bin");
        let valid = raw_store(2, &[profile(1, "Alice")]);
        let mut truncated = valid.clone();
        truncated.pop();
        let mut trailing = valid.clone();
        trailing.push(0);
        let mut invalid_mode = valid.clone();
        invalid_mode[14 + 4 + 1 + 5] = 0x01;
        let mut mode_profile = profile(1, "Alice");
        mode_profile.snapshot.mode = Some(0x80);
        let mut invalid_mode_value = raw_store(2, &[mode_profile]);
        invalid_mode_value[14 + 4 + 1 + 5 + 1..14 + 4 + 1 + 5 + 5]
            .copy_from_slice(&0x12_3456_u32.to_le_bytes());
        let mut oversized_payload = valid.clone();
        oversized_payload[14 + 4 + 1 + 5 + 1..14 + 4 + 1 + 5 + 5]
            .copy_from_slice(&((MAX_PAYLOAD + 1) as u32).to_le_bytes());
        let mut too_many = PROFILES_MAGIC.to_vec();
        too_many.extend_from_slice(&2u32.to_le_bytes());
        too_many.extend_from_slice(&33u32.to_le_bytes());

        for invalid in [
            b"BADMAGIC".to_vec(),
            truncated,
            trailing,
            invalid_mode,
            invalid_mode_value,
            oversized_payload,
            too_many,
            raw_store(1, &[profile(1, "Alice")]),
            raw_store(0, &[]),
        ] {
            fs::write(&path.0, invalid).unwrap();
            assert!(load_profiles(&path.0).is_err());
        }

        File::create(&path.0)
            .unwrap()
            .set_len(MAX_PROFILES_FILE as u64 + 1)
            .unwrap();
        assert!(load_profiles(&path.0).is_err());
    }

    #[test]
    fn unreadable_profiles_are_preserved_before_replacement() {
        let directory = TempPath::new("recovery");
        fs::create_dir(&directory.0).unwrap();
        let path = directory.0.join("profiles.bin");
        let original = b"invalid profiles file";
        fs::write(&path, original).unwrap();
        assert!(load_profiles(&path).is_err());
        preserve_unreadable_profiles(&path).unwrap();
        save_profiles(&path, &ProfileStore::default()).unwrap();
        assert!(load_profiles(&path).is_ok());
        let backup = fs::read_dir(&directory.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|file| *file != path)
            .unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        fs::remove_file(backup).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(&directory.0).unwrap();
    }

    #[test]
    fn profiles_reject_duplicate_ids_and_names() {
        let path = TempPath::new("duplicates.bin");
        for profiles in [
            vec![profile(1, "Alice"), profile(1, "Bob")],
            vec![profile(1, "Alice"), profile(2, "aLiCe")],
            vec![profile(1, "Árbol"), profile(2, "árBOL")],
        ] {
            fs::write(&path.0, raw_store(3, &profiles)).unwrap();
            assert!(load_profiles(&path.0).is_err());
        }
    }

    #[test]
    fn upsert_remove_and_ensure_default() {
        let mut store = ProfileStore::default();
        assert!(store.ensure_default(snapshot()));
        assert!(!store.ensure_default(snapshot()));
        assert_eq!(store.next_id, 2);
        assert_eq!(store.profiles[0].id, 1);
        assert_eq!(store.profiles[0].name, DEFAULT_PROFILE_NAME);
        assert!(store.set_startup(1).is_ok());
        assert!(store.set_startup(0).is_ok());
        assert!(store.set_startup(99).is_err());

        let mut replacement = store.profiles[0].clone();
        replacement.snapshot.keys.push(99);
        store.upsert(replacement).unwrap();
        store.upsert(profile(2, "Trabajo")).unwrap();
        assert_eq!(store.next_id, 3);

        let before = store.clone();
        let mut collision = profile(2, "predeterminado");
        collision.snapshot = snapshot();
        assert!(store.upsert(collision).is_err());
        assert_eq!(store, before);
        assert!(store.upsert(profile(0, "Zero")).is_err());
        assert!(store.upsert(profile(3, "   ")).is_err());
        assert!(store.upsert(profile(3, &"x".repeat(49))).is_err());

        store.remove(1).unwrap();
        assert!(store.get(1).is_none());
        assert!(store.remove(99).is_err());
        assert!(store.remove(2).is_err());
        assert_eq!(store.profiles.len(), 1);
    }

    #[test]
    fn blank_profile_preserves_current_configuration() {
        let blank = ProfileSnapshot {
            mode: None,
            keys: vec![0],
            apps: Vec::new(),
            extras: vec![0],
            screen: vec![0],
            keyboard: vec![0],
        };
        let mut store = ProfileStore::default();
        let (default_id, profile_id) = store
            .add_blank_profile("Trabajo", snapshot(), blank.clone())
            .unwrap();
        assert_eq!((default_id, profile_id), (1, 2));
        assert_eq!(store.get(default_id).unwrap().name, DEFAULT_PROFILE_NAME);
        assert_eq!(store.get(default_id).unwrap().snapshot, snapshot());
        assert_eq!(store.get(profile_id).unwrap().snapshot, blank);
        assert_eq!(store.next_id, 3);

        let before = store.clone();
        let mut changed_current = snapshot();
        changed_current.keys.push(99);
        assert!(
            store
                .add_blank_profile("Trabajo", changed_current, blank.clone())
                .is_err()
        );
        assert_eq!(store, before);
        assert!(
            store
                .add_blank_profile("Predeterminado", snapshot(), blank.clone())
                .is_err()
        );
        assert_eq!(store, before);

        let mut legacy = profile(1, "Último usado");
        legacy.snapshot.keys = vec![8, 8];
        let mut migrated = ProfileStore::default();
        migrated.upsert(legacy).unwrap();
        let (default_id, _) = migrated
            .add_blank_profile("Casa", snapshot(), blank.clone())
            .unwrap();
        assert_eq!(default_id, 1);
        assert_eq!(migrated.get(1).unwrap().name, DEFAULT_PROFILE_NAME);
        assert_eq!(migrated.get(1).unwrap().snapshot, snapshot());
        assert_eq!(migrated.get(2).unwrap().name, "Casa");

        let mut preserved = store.clone();
        let mut different = snapshot();
        different.keys = vec![42];
        let (_, added) = preserved
            .add_blank_profile("Juegos", different, blank)
            .unwrap();
        assert_eq!(preserved.get(default_id).unwrap().snapshot, snapshot());
        assert_eq!(preserved.get(added).unwrap().name, "Juegos");
    }

    #[test]
    fn generic_profile_names_are_unique_and_localized() {
        let mut spanish = ProfileStore::default();
        spanish.upsert(profile(1, "Perfil 1")).unwrap();
        spanish.upsert(profile(2, "perfil 2")).unwrap();
        assert_eq!(spanish.generic_profile_name(Language::Spanish), "Perfil 3");
        assert_eq!(spanish.generic_profile_name(Language::English), "Profile 1");

        let mut english = ProfileStore::default();
        english.upsert(profile(1, "Profile 1")).unwrap();
        english.upsert(profile(2, "profile 3")).unwrap();
        assert_eq!(english.generic_profile_name(Language::English), "Profile 2");
        assert_eq!(english.generic_profile_name(Language::Spanish), "Perfil 1");
    }
}

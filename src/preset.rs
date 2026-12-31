//! Presets por archivo.
//!
//! Cada preset guarda una copia completa de [`VisualCfg`]: no hay ajustes
//! visuales compartidos, así cambiar uno nunca toca a los demás.
//!
//! En disco (`presets` dentro de [`data_dir`]; en Windows, `%APPDATA%\veeet`):
//! - `builtin\<motor>.toml`: un preset de fábrica editado. Si no existe, el
//!   preset usa los valores de fábrica.
//! - `user\<id>.toml`: los presets creados por el usuario.
//! - `market\<id>.toml`: presets importados de otros (el "marketplace"
//!   local). Son de solo lectura: para editarlos se duplican.
//!
//! Cada preset editable puede tener además un borrador (`<archivo>.draft`):
//! lo que el usuario está moviendo y aún no guardó. El `.toml` solo cambia
//! al guardar, así siempre se puede volver a lo guardado o a fábrica.
//!
//! Los presets son solo datos: todo lo que se lee de disco pasa por
//! [`Preset::sanitize`], que limita textos y valores.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::picture::ImageData;
use crate::visual::{VisualCfg, VisualPreset};

/// Tamaño máximo de un archivo de preset: alcanza para la imagen más grande
/// que puede llevar ([`crate::picture::MAX_SIDE`]).
pub const MAX_FILE_BYTES: u64 = 128 * 1024;
/// Extensión de los presets exportados.
pub const EXPORT_EXTENSION: &str = "veeet.toml";
const MAX_NAME: usize = 60;
const MAX_DESCRIPTION: usize = 500;
const MAX_TAGS: usize = 8;
const MAX_TAG: usize = 24;
const MAX_ID: usize = 64;
/// Espera tras el último cambio antes de escribir el preset activo.
const SAVE_DELAY: Duration = Duration::from_secs(1);
/// Espera extra antes de reintentar una escritura que falló.
const RETRY_DELAY: Duration = Duration::from_secs(5);
const BUILTIN_PREFIX: &str = "builtin-";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub tags: Vec<String>,
    /// Sube al publicar una versión nueva; al importar, una versión mayor
    /// reemplaza a la instalada.
    pub version: u32,
    /// Todos los ajustes del preset. `params.preset` es el motor.
    pub params: VisualCfg,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Sin nombre".to_string(),
            author: String::new(),
            description: String::new(),
            tags: Vec::new(),
            version: 1,
            params: VisualCfg::default(),
        }
    }
}

impl Preset {
    pub fn engine(&self) -> VisualPreset {
        self.params.preset
    }

    /// Limita textos, etiquetas y valores a rangos seguros.
    pub fn sanitize(&mut self) {
        self.id = sanitize_id(&self.id);
        self.name = truncate(self.name.trim(), MAX_NAME);
        if self.name.is_empty() {
            self.name = "Sin nombre".to_string();
        }
        self.author = truncate(self.author.trim(), MAX_NAME);
        self.description = truncate(&self.description, MAX_DESCRIPTION);
        self.tags = self
            .tags
            .iter()
            .map(|t| truncate(t.trim(), MAX_TAG).to_lowercase())
            .filter(|t| !t.is_empty())
            .take(MAX_TAGS)
            .collect();
        self.version = self.version.max(1);
        self.params.clamp();
    }
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect()
}

/// Id seguro para usar como nombre de archivo: `[a-z0-9_-]`.
pub fn sanitize_id(raw: &str) -> String {
    let mut id = String::new();
    for c in raw.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            id.push(c);
        } else if (c.is_whitespace() || c == '.') && !id.ends_with('-') {
            id.push('-');
        }
        if id.len() >= MAX_ID {
            break;
        }
    }
    let mut id = id.trim_matches('-').to_string();
    // Nombres de dispositivo de Windows: `con.toml` no es un archivo.
    let reserved = matches!(id.as_str(), "con" | "prn" | "aux" | "nul")
        || (id.len() == 4
            && (id.starts_with("com") || id.starts_with("lpt"))
            && id.as_bytes()[3].is_ascii_digit());
    if reserved {
        id.push_str("-1");
    }
    id
}

pub fn builtin_id(engine: VisualPreset) -> String {
    format!("{BUILTIN_PREFIX}{}", engine.key())
}

fn builtin_preset(engine: VisualPreset, params: VisualCfg) -> Preset {
    Preset {
        id: builtin_id(engine),
        name: engine.name().to_string(),
        author: "Veeet".to_string(),
        params,
        ..Preset::default()
    }
}

/// Carpeta de datos de Veeet: `%APPDATA%\veeet` en Windows,
/// `~/Library/Application Support/veeet` en Mac y `~/.config/veeet` (o la de
/// `XDG_CONFIG_HOME`) en Linux.
pub fn data_dir() -> PathBuf {
    app_data_home(|name| std::env::var_os(name)).unwrap_or_else(|| PathBuf::from(".")).join("veeet")
}

/// Carpeta donde cada sistema guarda los datos de las apps.
fn app_data_home(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if cfg!(windows) {
        return var("APPDATA").map(PathBuf::from);
    }
    let home = || var("HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return Some(home()?.join("Library/Application Support"));
    }
    // La especificación XDG manda ignorar las rutas relativas.
    var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| Some(home()?.join(".config")))
}

/// Carpeta de los presets.
pub fn presets_dir() -> PathBuf {
    data_dir().join("presets")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// De fábrica: se pueden ajustar, no renombrar ni borrar.
    Builtin,
    /// Creado por el usuario: todo editable.
    User,
    /// Importado: solo lectura.
    Market,
}

impl Origin {
    fn dir(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::User => "user",
            Self::Market => "market",
        }
    }
}

/// En qué punto está una escena respecto de fábrica y de lo guardado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneState {
    /// Lo guardado son los valores de fábrica y no hay cambios.
    Original,
    /// Hay una versión propia guardada y no hay cambios.
    Saved,
    /// Hay cambios sin guardar (borrador).
    Edited,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub preset: Preset,
    pub origin: Origin,
    /// Archivo del preset. Se escribe y se borra este, aunque su nombre no
    /// coincida con el id.
    file: PathBuf,
    /// Cambios sin guardar. `None`: coincide con `preset.params`.
    draft: Option<VisualCfg>,
}

impl Entry {
    fn new(preset: Preset, origin: Origin, file: PathBuf) -> Self {
        Self { preset, origin, file, draft: None }
    }

    /// Ajustes en uso: el borrador si lo hay; si no, lo guardado.
    pub fn params(&self) -> &VisualCfg {
        self.draft.as_ref().unwrap_or(&self.preset.params)
    }

    pub fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    pub fn state(&self) -> SceneState {
        if self.draft.is_some() {
            SceneState::Edited
        } else if self.preset.params == VisualCfg::defaults_for(self.preset.engine()) {
            SceneState::Original
        } else {
            SceneState::Saved
        }
    }

    fn draft_file(&self) -> PathBuf {
        self.file.with_extension("draft")
    }

    /// Lee el borrador de disco, si hay uno válido y distinto de lo guardado.
    fn load_draft(&mut self) {
        let path = self.draft_file();
        if !self.params_editable() || !path.exists() {
            return;
        }
        match read_preset(&path) {
            Ok(p) => {
                let params = VisualCfg { preset: self.preset.engine(), ..p.params };
                if params != self.preset.params {
                    self.draft = Some(params);
                }
            }
            Err(err) => log::warn!("Borrador inválido ({}): {err:#}", path.display()),
        }
    }

    /// Escribe (o borra, si no hay) el borrador.
    fn write_draft(&self) -> Result<()> {
        let path = self.draft_file();
        match &self.draft {
            Some(params) if self.params_editable() => {
                write_preset(&path, &Preset { params: params.clone(), ..self.preset.clone() })
            }
            _ => remove_if_exists(&path),
        }
    }

    /// Escribe lo guardado. Un preset de fábrica sin cambios no deja archivo.
    fn write_saved(&self) -> Result<()> {
        match self.origin {
            Origin::Builtin
                if self.preset.params == VisualCfg::defaults_for(self.preset.engine()) =>
            {
                remove_if_exists(&self.file)
            }
            Origin::Builtin | Origin::User => write_preset(&self.file, &self.preset),
            Origin::Market => Ok(()),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// PNG de la miniatura, junto al archivo (puede no existir).
    pub fn thumbnail(&self) -> PathBuf {
        self.file.with_extension("png")
    }

    pub fn params_editable(&self) -> bool {
        self.origin != Origin::Market
    }

    pub fn meta_editable(&self) -> bool {
        self.origin == Origin::User
    }

    /// Se puede borrar (los de fábrica no).
    pub fn removable(&self) -> bool {
        self.origin != Origin::Builtin
    }
}

/// Todos los presets de `root` en el orden de la galería (fábrica, usuario,
/// importados). Solo lee: no escribe nada.
pub fn list(root: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = VisualPreset::all()
        .into_iter()
        .map(|engine| {
            let file = root.join(Origin::Builtin.dir()).join(format!("{}.toml", engine.key()));
            // El archivo de antes de partir el motor: lo hereda el motor de su
            // variante, mientras no tenga el suyo.
            let legacy = (!file.exists())
                .then(|| legacy_file(engine))
                .flatten()
                .and_then(|name| read_preset(&file.with_file_name(name)).ok())
                .filter(|p| p.engine() == engine);
            let params = match legacy.map_or_else(|| read_preset(&file), Ok) {
                Ok(preset) => VisualCfg { preset: engine, ..preset.params },
                Err(err) => {
                    if file.exists() {
                        log::warn!("Preset inválido ({}): {err:#}", file.display());
                    }
                    VisualCfg::defaults_for(engine)
                }
            };
            Entry::new(builtin_preset(engine, params), Origin::Builtin, file)
        })
        .collect();
    for origin in [Origin::User, Origin::Market] {
        let found = read_origin(root, origin, &entries);
        entries.extend(found);
    }
    for entry in &mut entries {
        entry.load_draft();
    }
    entries
}

/// Presets de la carpeta de `origin`, ordenados por nombre. Descarta ids
/// vacíos, de fábrica o ya presentes en `taken`.
fn read_origin(root: &Path, origin: Origin, taken: &[Entry]) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    let Ok(read) = std::fs::read_dir(root.join(origin.dir())) else {
        return found;
    };
    for item in read.flatten() {
        let file = item.path();
        if file.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let mut preset = match read_preset(&file) {
            Ok(preset) => preset,
            Err(err) => {
                log::warn!("Preset inválido ({}): {err:#}", file.display());
                continue;
            }
        };
        if preset.id.is_empty() {
            preset.id = file_id(&file);
        }
        let id = preset.id.as_str();
        if id.is_empty()
            || id.starts_with(BUILTIN_PREFIX)
            || taken.iter().chain(&found).any(|e| e.preset.id == id)
        {
            log::warn!("Preset con id repetido o inválido: {}", file.display());
            continue;
        }
        found.push(Entry::new(preset, origin, file));
    }
    found.sort_by_cached_key(|e| e.preset.name.to_lowercase());
    found
}

/// Resultado de importar un archivo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportOutcome {
    Added(String),
    /// Ya estaba instalado con una versión menor y se reemplazó.
    Updated(String),
    /// Ya estaba instalado con la misma versión o una mayor.
    Unchanged(String),
}

impl ImportOutcome {
    pub fn id(&self) -> &str {
        match self {
            Self::Added(id) | Self::Updated(id) | Self::Unchanged(id) => id,
        }
    }
}

/// Galería editable: los presets y cuál está activo. Los cambios del activo
/// se escriben a disco poco después del último cambio.
pub struct PresetStore {
    root: PathBuf,
    entries: Vec<Entry>,
    active: usize,
    /// El preset activo cambió y falta escribirlo (desde este instante).
    dirty_since: Option<Instant>,
    /// Lo guardado (no solo el borrador) del activo cambió: nombre, autor…
    saved_dirty: bool,
}

impl PresetStore {
    /// Abre la galería de `root` con `active_id` activo (o el primero).
    pub fn open(root: PathBuf, active_id: &str) -> Self {
        let entries = list(&root);
        let active_id = current_id(active_id);
        let active = entries.iter().position(|e| e.preset.id == active_id).unwrap_or(0);
        Self { root, entries, active, dirty_since: None, saved_dirty: false }
    }

    /// Relee los importados (los que el usuario haya dejado a mano en la
    /// carpeta). Conserva el preset activo si sigue existiendo.
    pub fn rescan_market(&mut self) {
        self.flush();
        let active_id = self.active_id().to_string();
        self.entries.retain(|e| e.origin != Origin::Market);
        let found = read_origin(&self.root, Origin::Market, &self.entries);
        self.entries.extend(found);
        self.active = self.find(&active_id).unwrap_or(0);
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> &Entry {
        &self.entries[self.active]
    }

    pub fn active_id(&self) -> &str {
        &self.active().preset.id
    }

    /// Ajustes en uso del activo: su borrador o lo guardado.
    pub fn active_params(&self) -> &VisualCfg {
        self.active().params()
    }

    /// Lo guardado del activo, sin el borrador.
    pub fn saved_params(&self) -> &VisualCfg {
        &self.active().preset.params
    }

    pub fn scene_state(&self) -> SceneState {
        self.active().state()
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.preset.id == id)
    }

    pub fn market_dir(&self) -> PathBuf {
        self.root.join(Origin::Market.dir())
    }

    /// Lleva la copia de trabajo al borrador del activo (lo guardado no se
    /// toca). Llamar cada frame.
    pub fn sync_params(&mut self, params: &VisualCfg) {
        let entry = &mut self.entries[self.active];
        if !entry.params_editable() {
            return;
        }
        // El motor es parte de la identidad del preset.
        let params = VisualCfg { preset: entry.preset.engine(), ..params.clone() };
        let draft = (params != entry.preset.params).then_some(params);
        if entry.draft != draft {
            entry.draft = draft;
            self.dirty_since = Some(Instant::now());
        }
    }

    /// Guarda el borrador del activo como su versión guardada.
    pub fn save_active(&mut self) -> bool {
        let entry = &mut self.entries[self.active];
        if !entry.params_editable() {
            return false;
        }
        if let Some(params) = entry.draft.take() {
            entry.preset.params = params;
        }
        self.mark_dirty();
        self.flush();
        true
    }

    /// Tira el borrador del activo y devuelve lo guardado.
    pub fn discard_active(&mut self) -> VisualCfg {
        self.entries[self.active].draft = None;
        self.dirty_since = Some(Instant::now());
        self.flush();
        self.saved_params().clone()
    }

    /// Crea un preset propio con los ajustes en uso del activo y devuelve su
    /// id. El activo vuelve a lo guardado: sus cambios se van al nuevo.
    pub fn save_as_new(&mut self) -> String {
        let entry = &mut self.entries[self.active];
        let source = &entry.preset;
        let preset = Preset {
            id: String::new(),
            name: truncate(&format!("{} (mi versión)", source.name), MAX_NAME),
            author: default_author(),
            version: 1,
            params: entry.params().clone(),
            ..source.clone()
        };
        if entry.params_editable() {
            entry.draft = None;
            self.dirty_since = Some(Instant::now());
        }
        self.add_user(preset)
    }

    /// Nombre, autor y demás del preset activo, si es del usuario. Tras
    /// cambiarlos, llamar a [`Self::mark_dirty`].
    pub fn active_meta_mut(&mut self) -> Option<&mut Preset> {
        let entry = &mut self.entries[self.active];
        entry.meta_editable().then_some(&mut entry.preset)
    }

    /// El preset activo tiene cambios que aún no están en disco.
    pub fn is_dirty(&self) -> bool {
        self.dirty_since.is_some()
    }

    /// Lo guardado del activo cambió (nombre, autor…): se escribe en un
    /// momento.
    pub fn mark_dirty(&mut self) {
        self.saved_dirty = true;
        self.dirty_since = Some(Instant::now());
    }

    /// Escribe el preset activo si lleva un rato sin cambios.
    pub fn maybe_flush(&mut self) {
        if self.dirty_since.is_some_and(|t| t.elapsed() >= SAVE_DELAY) {
            self.flush();
        }
    }

    /// Escribe ya el preset activo si tiene cambios. Si falla (archivo
    /// bloqueado, antivirus…), lo reintenta más tarde.
    pub fn flush(&mut self) {
        if self.dirty_since.take().is_none() {
            return;
        }
        let entry = &self.entries[self.active];
        let saved = if self.saved_dirty { entry.write_saved() } else { Ok(()) };
        if saved.is_ok() {
            self.saved_dirty = false;
        }
        let result = saved.and_then(|()| entry.write_draft());
        if let Err(err) = result {
            log::warn!("No se pudo guardar el preset {}: {err:#}", entry.file.display());
            self.dirty_since = Some(Instant::now() + RETRY_DELAY);
        }
    }

    /// Activa el preset `id` y devuelve sus ajustes.
    pub fn select(&mut self, id: &str) -> Option<VisualCfg> {
        let index = self.find(id)?;
        self.flush();
        self.active = index;
        Some(self.active_params().clone())
    }

    /// Crea un preset del usuario con los valores de fábrica de `engine`.
    pub fn create(&mut self, engine: VisualPreset) -> String {
        let name = format!("Mi {}", engine.name().to_lowercase());
        let preset = Preset {
            name,
            author: default_author(),
            params: VisualCfg::defaults_for(engine),
            ..Preset::default()
        };
        self.add_user(preset)
    }

    /// Crea una escena propia de Imagen con `image`, llamada `name`.
    pub fn create_from_image(&mut self, name: &str, image: ImageData) -> String {
        let engine = VisualPreset::Image;
        let name = truncate(name.trim(), MAX_NAME);
        let preset = Preset {
            name: if name.is_empty() { engine.name().to_string() } else { name },
            author: default_author(),
            params: VisualCfg { image, ..VisualCfg::defaults_for(engine) },
            ..Preset::default()
        };
        self.add_user(preset)
    }

    /// Copia editable del preset `index`.
    pub fn duplicate(&mut self, index: usize) -> Option<String> {
        self.flush();
        let entry = self.entries.get(index)?;
        let source = &entry.preset;
        let preset = Preset {
            params: entry.params().clone(),
            name: truncate(&format!("{} (copia)", source.name), MAX_NAME),
            author: if source.author.is_empty() || source.author == "Veeet" {
                default_author()
            } else {
                source.author.clone()
            },
            version: 1,
            ..source.clone()
        };
        Some(self.add_user(preset))
    }

    fn add_user(&mut self, mut preset: Preset) -> String {
        self.flush();
        preset.id = self.new_id(&preset.name);
        preset.sanitize();
        let id = preset.id.clone();
        let file = self.file_for(Origin::User, &id);
        if let Err(err) = write_preset(&file, &preset) {
            log::warn!("No se pudo guardar el preset nuevo: {err:#}");
        }
        let at = self
            .entries
            .iter()
            .position(|e| e.origin == Origin::Market)
            .unwrap_or(self.entries.len());
        self.entries.insert(at, Entry::new(preset, Origin::User, file));
        if self.active >= at {
            self.active += 1;
        }
        id
    }

    /// Borra un preset del usuario o importado. Si era el activo, queda
    /// activo el de fábrica del mismo motor.
    pub fn delete(&mut self, id: &str) -> bool {
        let Some(index) = self.find(id) else {
            return false;
        };
        if !self.entries[index].removable() {
            return false;
        }
        let was_active = index == self.active;
        if was_active {
            self.dirty_since = None;
            self.saved_dirty = false;
        } else {
            self.flush();
        }
        let file = &self.entries[index].file;
        if let Err(err) = std::fs::remove_file(file)
            && err.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("No se pudo borrar {}: {err:#}", file.display());
            return false;
        }
        let _ = std::fs::remove_file(self.entries[index].thumbnail());
        let _ = std::fs::remove_file(self.entries[index].draft_file());
        let engine = self.entries.remove(index).preset.engine();
        if was_active {
            self.active = self.find(&builtin_id(engine)).unwrap_or(0);
        } else if self.active > index {
            self.active -= 1;
        }
        true
    }

    /// Escribe el preset `index` en `path` para compartirlo.
    pub fn export(&mut self, index: usize, path: &Path) -> Result<()> {
        self.flush();
        let entry = self.entries.get(index).context("preset inexistente")?;
        let mut preset = entry.preset.clone();
        if entry.origin == Origin::Builtin {
            // Un preset de fábrica exportado es un preset nuevo para quien
            // lo importa.
            preset.id = String::new();
        }
        write_preset(path, &preset)?;
        // La miniatura viaja al lado: `foo.veeet.toml` → `foo.veeet.png`.
        let thumbnail = entry.thumbnail();
        if thumbnail.exists() {
            let _ = std::fs::copy(thumbnail, path.with_extension("png"));
        }
        Ok(())
    }

    /// Instala un archivo de preset en la galería local.
    pub fn import(&mut self, path: &Path) -> Result<ImportOutcome> {
        let mut preset = read_preset(path)?;
        if preset.id.is_empty() {
            preset.id = file_id(path);
        }
        let existing = self.find(&preset.id);
        let replaced = match existing.map(|i| &self.entries[i]) {
            Some(entry) if entry.origin == Origin::Market => {
                if preset.version <= entry.preset.version {
                    return Ok(ImportOutcome::Unchanged(preset.id));
                }
                existing
            }
            // Id libre, de fábrica o de un preset propio: entra como nuevo.
            other => {
                if other.is_some() || preset.id.is_empty() || preset.id.starts_with(BUILTIN_PREFIX)
                {
                    preset.id = self.new_id(&preset.name);
                }
                None
            }
        };
        let id = preset.id.clone();
        let file = match replaced {
            Some(index) => self.entries[index].file.clone(),
            None => self.file_for(Origin::Market, &id),
        };
        write_preset(&file, &preset)?;
        let entry = Entry::new(preset, Origin::Market, file);
        let shared_thumbnail = path.with_extension("png");
        if shared_thumbnail.exists() {
            let _ = std::fs::copy(shared_thumbnail, entry.thumbnail());
        }
        Ok(match replaced {
            Some(index) => {
                if index == self.active {
                    self.dirty_since = None;
                    self.saved_dirty = false;
                }
                self.entries[index] = entry;
                ImportOutcome::Updated(id)
            }
            None => {
                self.entries.push(entry);
                ImportOutcome::Added(id)
            }
        })
    }

    fn file_for(&self, origin: Origin, id: &str) -> PathBuf {
        self.root.join(origin.dir()).join(format!("{id}.toml"))
    }

    fn new_id(&self, name: &str) -> String {
        let mut base = sanitize_id(name);
        base.truncate(40);
        if base.is_empty() {
            base = "preset".to_string();
        }
        let mut seed =
            SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        loop {
            let id = format!("{base}-{:06x}", seed & 0xff_ffff);
            // También libre en disco: un archivo con otro id puede ocupar
            // ese nombre.
            if self.find(&id).is_none()
                && !self.file_for(Origin::User, &id).exists()
                && !self.file_for(Origin::Market, &id).exists()
            {
                return id;
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
    }
}

fn remove_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _ => Ok(()),
    }
}

fn default_author() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

/// Id a partir del nombre del archivo (`foo.veeet.toml` → `foo`).
fn file_id(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let stem =
        name.strip_suffix(".veeet.toml").or_else(|| name.strip_suffix(".toml")).unwrap_or(name);
    sanitize_id(stem)
}

pub fn read_preset(path: &Path) -> Result<Preset> {
    use std::io::Read;
    let file = std::fs::File::open(path).with_context(|| format!("leyendo {}", path.display()))?;
    let mut text = String::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .with_context(|| format!("leyendo {}", path.display()))?;
    parse_preset(&text)
}

pub fn parse_preset(text: &str) -> Result<Preset> {
    if text.len() as u64 > MAX_FILE_BYTES {
        bail!("el preset pesa más de {MAX_FILE_BYTES} bytes");
    }
    let mut value: toml::Table =
        toml::from_str(text).context("el archivo no es un preset válido")?;
    // Lo que falta en `[params]` toma el valor de fábrica de su motor, no el
    // de la onda: los archivos solo guardan lo que el motor usa.
    if let Some(toml::Value::Table(params)) = value.get_mut("params") {
        upgrade_legacy(params);
        let engine = params
            .get("preset")
            .cloned()
            .and_then(|v| v.try_into::<VisualPreset>().ok())
            .unwrap_or_default();
        if let Ok(toml::Value::Table(defaults)) =
            toml::Value::try_from(VisualCfg::defaults_for(engine))
        {
            for (key, default) in defaults {
                params.entry(key).or_insert(default);
            }
        }
    }
    let mut preset: Preset =
        toml::Value::Table(value).try_into().context("el archivo no es un preset válido")?;
    preset.sanitize();
    Ok(preset)
}

/// Las escenas guardadas con motores que hoy son varios pasan al motor de
/// su variante: `attractor` (sistema y caos), `sphere` (burbuja/pulso) y
/// `plenoptic` (círculos/líneas/barras). Al revés, `spikes` hoy es una forma
/// de `corona`.
fn upgrade_legacy(params: &mut toml::Table) {
    let int = |params: &mut toml::Table, key: &str| {
        params.remove(key).and_then(|v| v.as_integer()).unwrap_or(0)
    };
    match params.get("preset").and_then(|v| v.as_str()) {
        Some("attractor") => {
            let system = int(params, "attractor_system");
            let rho = params
                .remove("attractor_rho")
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .unwrap_or(28.0);
            let (key, field, value) = match system {
                1 => ("rossler", "rossler_c", (3.5 + (rho - 20.0) * 0.08).clamp(3.0, 8.0)),
                2 => ("aizawa", "aizawa_d", (rho * 0.125).clamp(2.5, 4.5)),
                3 => ("thomas", "thomas_b", (0.32 - rho * 0.004).clamp(0.08, 0.30)),
                _ => ("lorenz", "lorenz_rho", rho),
            };
            params.insert("preset".into(), key.into());
            params.insert(field.into(), toml::Value::Float(value));
        }
        Some("sphere") => {
            let key =
                if int(params, "sphere_mode") == 1 { "sphere_pulse" } else { "sphere_bubble" };
            params.insert("preset".into(), key.into());
        }
        Some("plenoptic") => {
            let key = match int(params, "plen_mode") {
                1 => "plen_lines",
                2 => "plen_bars",
                _ => "plen_circles",
            };
            params.insert("preset".into(), key.into());
        }
        Some("spikes") => {
            for (old, new) in [
                ("spike_rays", "corona_rays"),
                ("spike_speed", "corona_speed"),
                ("spike_amplitude", "corona_amplitude"),
            ] {
                if let Some(value) = params.remove(old) {
                    params.insert(new.into(), value);
                }
            }
            // Las espigas de antes destellaban siempre con esta fuerza.
            params.insert("corona_flare".into(), toml::Value::Float(1.0));
            params.insert("corona_shape".into(), toml::Value::Integer(1));
            params.insert("preset".into(), "corona".into());
        }
        _ => {}
    }
}

/// Archivo de fábrica de antes de que el motor se partiera.
fn legacy_file(engine: VisualPreset) -> Option<&'static str> {
    match engine {
        VisualPreset::Lorenz
        | VisualPreset::Rossler
        | VisualPreset::Aizawa
        | VisualPreset::Thomas => Some("attractor.toml"),
        VisualPreset::SphereBubble | VisualPreset::SpherePulse => Some("sphere.toml"),
        VisualPreset::PlenCircles | VisualPreset::PlenLines | VisualPreset::PlenBars => {
            Some("plenoptic.toml")
        }
        _ => None,
    }
}

/// Id de un preset de fábrica que cambió al partirse o fusionarse su motor.
fn current_id(id: &str) -> &str {
    match id {
        "builtin-attractor" => "builtin-lorenz",
        "builtin-sphere" => "builtin-sphere_bubble",
        "builtin-plenoptic" => "builtin-plen_circles",
        "builtin-spikes" => "builtin-corona",
        other => other,
    }
}

/// Texto del archivo de un preset, sin los ajustes que su motor no usa.
pub fn preset_to_string(preset: &Preset) -> Result<String> {
    let mut value = toml::Value::try_from(preset)?;
    let engine = preset.engine();
    if let Some(toml::Value::Table(params)) = value.get_mut("params") {
        params.retain(|key, _| engine.uses(key));
    }
    Ok(toml::to_string_pretty(&value)?)
}

fn write_preset(path: &Path, preset: &Preset) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creando {}", dir.display()))?;
    }
    write_atomic(path, &preset_to_string(preset)?)
}

/// Escribe `text` en un temporal y lo renombra: un corte a medias nunca deja
/// el archivo truncado.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).with_context(|| format!("escribiendo {}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        anyhow::Error::new(err).context(format!("escribiendo {}", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("veeet-test-{name}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn los_datos_van_a_la_carpeta_de_cada_sistema() {
        let root = if cfg!(windows) { "C:\\datos" } else { "/casa" };
        let vars = |name: &str| match name {
            "APPDATA" | "HOME" => Some(OsString::from(root)),
            "XDG_CONFIG_HOME" => Some(OsString::from("relativa")),
            _ => None,
        };
        let want = if cfg!(windows) {
            PathBuf::from(root)
        } else if cfg!(target_os = "macos") {
            Path::new(root).join("Library/Application Support")
        } else {
            Path::new(root).join(".config")
        };
        assert_eq!(app_data_home(vars), Some(want));
        assert_eq!(app_data_home(|_| None), None);
        if cfg!(target_os = "linux") {
            let xdg = |name: &str| (name == "XDG_CONFIG_HOME").then(|| OsString::from("/otra"));
            assert_eq!(app_data_home(xdg), Some(PathBuf::from("/otra")));
        }
    }

    #[test]
    fn round_trip() {
        let mut preset = Preset {
            id: "mi-preset".into(),
            name: "Mi preset".into(),
            tags: vec!["chill".into()],
            params: VisualCfg::defaults_for(VisualPreset::Alchemy),
            ..Preset::default()
        };
        preset.params.tint = [10, 20, 30];
        preset.params.mirror_x = true;
        let text = toml::to_string_pretty(&preset).unwrap();
        assert_eq!(parse_preset(&text).unwrap(), preset);
    }

    #[test]
    fn files_keep_only_used_keys() {
        let mut preset = Preset {
            id: "aro".into(),
            params: VisualCfg::defaults_for(VisualPreset::WaveRing),
            ..Preset::default()
        };
        preset.params.ring_radius = 1.2;
        preset.params.color_mode = crate::visual::ColorMode::Custom;
        let text = preset_to_string(&preset).unwrap();
        assert!(text.contains("ring_radius"));
        assert!(!text.contains("alchemy_"));
        assert!(!text.contains("windmill_"));
        assert!(!text.contains("camera_z"));
        assert_eq!(parse_preset(&text).unwrap(), preset);
    }

    #[test]
    fn missing_keys_use_engine_defaults() {
        let text = "id = \"m\"
[params]
preset = \"windmill\"
";
        let preset = parse_preset(text).unwrap();
        assert_eq!(preset.params, VisualCfg::defaults_for(VisualPreset::Windmill));
        assert!(!preset.params.grid_tile);
    }

    #[test]
    fn retired_hurricane_loads_as_ambience() {
        let text = "id = \"h\"
[params]
preset = \"hurricane\"
";
        let preset = parse_preset(text).unwrap();
        assert_eq!(preset.params.preset, VisualPreset::Ambience);
        assert_eq!(VisualPreset::from_alias("huracan"), Some(VisualPreset::Ambience));
    }

    #[test]
    fn every_field_has_an_owner() {
        let toml::Value::Table(fields) = toml::Value::try_from(VisualCfg::default()).unwrap()
        else {
            panic!()
        };
        for key in fields.keys() {
            assert!(VisualPreset::all().iter().any(|e| e.uses(key)), "ningún motor usa `{key}`");
        }
        for list in [
            crate::visual::LIGHT_KEYS,
            crate::visual::COLOR_KEYS,
            crate::visual::GRID_KEYS,
            crate::visual::AUDIO_KEYS,
        ] {
            for key in list {
                assert!(fields.contains_key(*key), "`{key}` no existe");
            }
        }
        for engine in VisualPreset::all() {
            for key in engine.keys() {
                assert!(fields.contains_key(*key), "`{key}` no existe");
            }
        }
    }

    /// La foto viaja dentro del archivo y restablecer no la quita.
    #[test]
    fn image_travels_in_the_file_and_survives_a_reset() {
        // Ruido: lo que menos se comprime, en la medida más grande.
        let mut seed = 7_u32;
        let side = crate::picture::MAX_SIDE;
        let rgba = (0..side * side * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let pixels = crate::picture::Pixels { width: side, height: side, rgba };
        let photo = ImageData::from_pixels(&pixels).unwrap();
        let mut store = PresetStore::open(temp_root("image"), "");
        let id = store.create_from_image("  Mi foto  ", photo.clone());
        let index = store.find(&id).unwrap();
        assert_eq!(store.entries()[index].preset.name, "Mi foto");

        let read = read_preset(store.entries()[index].file()).unwrap();
        assert_eq!(read.params.image, photo);
        assert_eq!(read.params.image.pixels().unwrap(), pixels);

        let mut edited = read.params.clone();
        edited.image_size = 2.0;
        edited.reset_keys(&["image", "image_size"]);
        assert_eq!(edited.image, photo);
        assert_eq!(edited.image_size, VisualCfg::defaults_for(VisualPreset::Image).image_size);
        assert_eq!(edited.factory().image, photo);

        // Dañada, el archivo entero se rechaza.
        let text = preset_to_string(&read).unwrap();
        assert!(parse_preset(&text).is_ok());
        assert!(parse_preset(&text.replacen("image = \"iVBOR", "image = \"iVBOX", 1)).is_err());
    }

    #[test]
    fn reset_keys_only_touches_listed() {
        let mut p = VisualCfg::defaults_for(VisualPreset::Alchemy);
        p.exposure = 2.0;
        p.alchemy_speed = 3.0;
        p.reset_keys(&["exposure"]);
        assert_eq!(p.exposure, VisualCfg::defaults_for(VisualPreset::Alchemy).exposure);
        assert_eq!(p.alchemy_speed, 3.0);
    }

    #[test]
    fn copy_keys_only_touches_listed() {
        let mut saved = VisualCfg::defaults_for(VisualPreset::Alchemy);
        saved.exposure = 2.0;
        saved.contrast = 1.5;
        let mut p = VisualCfg::defaults_for(VisualPreset::Alchemy);
        p.copy_keys(&saved, &["exposure"]);
        assert_eq!(p.exposure, 2.0);
        assert_ne!(p.contrast, 1.5);
        assert!(p.same_keys(&saved, &["exposure"]));
        assert!(!p.same_keys(&saved, &["contrast"]));
    }

    #[test]
    fn clamp_extremes() {
        let mut p = VisualCfg {
            sensitivity: f32::NAN,
            exposure: 1e9,
            hue_shift: -0.25,
            ring_bands: 999,
            ..VisualCfg::default()
        };
        p.clamp();
        assert_eq!(p.sensitivity, VisualCfg::default().sensitivity);
        assert_eq!(p.exposure, 3.0);
        assert!((p.hue_shift - 0.75).abs() < 1e-6);
        assert_eq!(p.ring_bands, 16);
    }

    #[test]
    fn sanitize_limits_text() {
        let mut preset = Preset {
            id: "../../evil name".into(),
            name: "x".repeat(500),
            tags: (0..50).map(|i| format!("t{i}")).collect(),
            ..Preset::default()
        };
        preset.sanitize();
        assert_eq!(preset.id, "evil-name");
        assert_eq!(preset.name.chars().count(), MAX_NAME);
        assert_eq!(preset.tags.len(), MAX_TAGS);
    }

    #[test]
    fn presets_are_independent() {
        let root = temp_root("independent");
        let mut store = PresetStore::open(root.clone(), "");
        let mut edited = store.active_params().clone();
        edited.exposure = 2.5;
        store.sync_params(&edited);
        let ring = store.select("builtin-wave_ring").unwrap();
        assert_eq!(ring, VisualCfg::defaults_for(VisualPreset::WaveRing));
        let wave = store.select("builtin-wavy_form3").unwrap();
        assert_eq!(wave.exposure, 2.5);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn create_duplicate_delete() {
        let root = temp_root("crud");
        let mut store = PresetStore::open(root.clone(), "");
        let id = store.create(VisualPreset::Windmill);
        assert!(root.join("user").join(format!("{id}.toml")).exists());
        let copy = store.duplicate(store.find(&id).unwrap()).unwrap();
        assert_ne!(id, copy);
        store.select(&copy).unwrap();
        assert!(store.delete(&copy));
        assert_eq!(store.active_id(), "builtin-windmill");
        assert!(!store.delete("builtin-windmill"));

        // Al reabrir, el preset del usuario sigue ahí.
        let reopened = PresetStore::open(root.clone(), "");
        assert!(reopened.find(&id).is_some());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn import_rules() {
        let root = temp_root("import");
        let mut store = PresetStore::open(root.join("presets"), "");

        let mut shared = Preset {
            id: "nebula".into(),
            name: "Nébula".into(),
            author: "ana".into(),
            params: VisualCfg::defaults_for(VisualPreset::Ambience),
            ..Preset::default()
        };
        let file = root.join("nebula.veeet.toml");
        write_preset(&file, &shared).unwrap();
        assert_eq!(store.import(&file).unwrap(), ImportOutcome::Added("nebula".into()));
        assert_eq!(store.import(&file).unwrap(), ImportOutcome::Unchanged("nebula".into()));
        shared.version = 2;
        write_preset(&file, &shared).unwrap();
        assert_eq!(store.import(&file).unwrap(), ImportOutcome::Updated("nebula".into()));
        assert_eq!(store.entries().iter().filter(|e| e.preset.id == "nebula").count(), 1);

        // Corrupto y demasiado grande: se rechazan.
        let corrupt = root.join("corrupt.veeet.toml");
        std::fs::write(&corrupt, "esto = [no es toml").unwrap();
        assert!(store.import(&corrupt).is_err());
        let big = root.join("big.veeet.toml");
        std::fs::write(&big, "#".repeat(MAX_FILE_BYTES as usize + 1)).unwrap();
        assert!(store.import(&big).is_err());

        // Los importados no se editan.
        store.select("nebula").unwrap();
        let mut edited = store.active_params().clone();
        edited.exposure = 0.1;
        store.sync_params(&edited);
        assert_ne!(store.active_params().exposure, 0.1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn file_name_differs_from_id() {
        let root = temp_root("file-id");
        let user = root.join("user");
        std::fs::create_dir_all(&user).unwrap();
        let foo = user.join("foo.toml");
        std::fs::write(
            &foo,
            "id = \"bar\"
name = \"Bar\"
[params]
preset = \"scope\"
",
        )
        .unwrap();
        let mut store = PresetStore::open(root.clone(), "bar");
        assert_eq!(store.active_id(), "bar");
        let mut edited = store.active_params().clone();
        edited.exposure = 2.0;
        store.sync_params(&edited);
        store.save_active();
        // Se escribe el mismo archivo, no uno nuevo con el nombre del id.
        assert!(!user.join("bar.toml").exists());
        assert_eq!(read_preset(&foo).unwrap().params.exposure, 2.0);
        std::fs::write(user.join("foo.png"), b"png").unwrap();
        assert!(store.delete("bar"));
        assert!(!foo.exists());
        assert!(!user.join("foo.png").exists(), "la miniatura se borra con el preset");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reserved_names_are_renamed() {
        assert_eq!(sanitize_id("CON"), "con-1");
        assert_eq!(sanitize_id("com1"), "com1-1");
        assert_eq!(sanitize_id("console"), "console");
    }

    #[test]
    fn failed_flush_is_retried() {
        let root = temp_root("retry");
        let mut store = PresetStore::open(root.clone(), "");
        // Un directorio donde va el archivo hace fallar la escritura.
        let target = root.join("builtin").join("wavy_form3.toml");
        std::fs::create_dir_all(&target).unwrap();
        let mut edited = store.active_params().clone();
        edited.exposure = 2.0;
        store.sync_params(&edited);
        store.save_active();
        assert!(store.dirty_since.is_some());
        std::fs::remove_dir_all(&target).unwrap();
        store.flush();
        assert!(store.dirty_since.is_none());
        assert_eq!(read_preset(&target).unwrap().params.exposure, 2.0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn old_attractor_presets_split_by_system() {
        for (system, engine) in [
            (0, VisualPreset::Lorenz),
            (1, VisualPreset::Rossler),
            (2, VisualPreset::Aizawa),
            (3, VisualPreset::Thomas),
        ] {
            let text = format!(
                "id = \"x\"
[params]
preset = \"attractor\"
attractor_system = {system}
attractor_rho = 40.0
"
            );
            let preset = parse_preset(&text).unwrap();
            assert_eq!(preset.engine(), engine);
        }
        let p = parse_preset(
            "[params]
preset = \"attractor\"
attractor_system = 3
attractor_rho = 40.0
",
        )
        .unwrap();
        assert!((p.params.thomas_b - 0.16).abs() < 1e-4);
    }

    #[test]
    fn old_spikes_load_as_corona_shape() {
        let p = parse_preset(
            "[params]
preset = \"spikes\"
line_width = 0.2
spike_rays = 128
spike_speed = 0.3
spike_amplitude = 0.6
",
        )
        .unwrap()
        .params;
        assert_eq!((p.preset, p.corona_shape, p.corona_rays), (VisualPreset::Corona, 1, 128));
        assert_eq!((p.corona_speed, p.corona_amplitude, p.corona_flare), (0.3, 0.6, 1.0));
        assert_eq!(p.line_width, 0.2);
        assert_eq!(current_id("builtin-spikes"), "builtin-corona");
        assert_eq!(VisualPreset::from_alias("spikes"), Some(VisualPreset::Corona));
    }

    #[test]
    fn old_sphere_and_plenoptic_split_by_mode() {
        let load = |preset: &str, field: &str, value: u32| {
            parse_preset(&format!(
                "[params]
preset = \"{preset}\"
{field} = {value}
"
            ))
            .unwrap()
            .engine()
        };
        assert_eq!(load("sphere", "sphere_mode", 0), VisualPreset::SphereBubble);
        assert_eq!(load("sphere", "sphere_mode", 1), VisualPreset::SpherePulse);
        assert_eq!(load("plenoptic", "plen_mode", 0), VisualPreset::PlenCircles);
        assert_eq!(load("plenoptic", "plen_mode", 1), VisualPreset::PlenLines);
        assert_eq!(load("plenoptic", "plen_mode", 2), VisualPreset::PlenBars);
    }

    #[test]
    fn edits_go_to_draft_until_saved() {
        let root = temp_root("draft");
        let id = builtin_id(VisualPreset::Alchemy);
        let mut store = PresetStore::open(root.clone(), &id);
        let toml = root.join("builtin").join("alchemy.toml");
        let draft = toml.with_extension("draft");
        assert_eq!(store.scene_state(), SceneState::Original);

        let mut edited = store.active_params().clone();
        edited.exposure = 2.0;
        store.sync_params(&edited);
        store.flush();
        assert_eq!(store.scene_state(), SceneState::Edited);
        assert!(!toml.exists(), "lo guardado no cambia con un borrador");
        assert!(draft.exists());

        // El borrador sobrevive a reabrir la galería.
        let mut store = PresetStore::open(root.clone(), &id);
        assert_eq!(store.active_params().exposure, 2.0);
        assert_eq!(*store.saved_params(), VisualCfg::defaults_for(VisualPreset::Alchemy));

        assert!(store.save_active());
        assert_eq!(store.scene_state(), SceneState::Saved);
        assert!(!draft.exists());
        assert_eq!(read_preset(&toml).unwrap().params.exposure, 2.0);

        edited.exposure = 0.5;
        store.sync_params(&edited);
        assert_eq!(store.discard_active().exposure, 2.0);
        assert_eq!(store.scene_state(), SceneState::Saved);
        assert!(!draft.exists());

        // Guardar los valores de fábrica no deja archivo.
        store.sync_params(&VisualCfg::defaults_for(VisualPreset::Alchemy));
        store.save_active();
        assert_eq!(store.scene_state(), SceneState::Original);
        assert!(!toml.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn save_as_new_takes_the_edits() {
        let root = temp_root("save-as-new");
        let id = builtin_id(VisualPreset::Alchemy);
        let mut store = PresetStore::open(root.clone(), &id);
        let mut edited = store.active_params().clone();
        edited.exposure = 2.0;
        store.sync_params(&edited);
        let new_id = store.save_as_new();
        let factory = VisualCfg::defaults_for(VisualPreset::Alchemy);
        assert_eq!(*store.active_params(), factory, "el origen vuelve a lo guardado");
        let index = store.find(&new_id).unwrap();
        assert_eq!(store.entries()[index].preset.params.exposure, 2.0);
        assert_eq!(store.entries()[index].origin, Origin::User);
        let _ = std::fs::remove_dir_all(root);
    }
}

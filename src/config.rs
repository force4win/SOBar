use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Absolute path of the configuration, resolved once per process.
pub fn path() -> &'static Path {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let mut args = std::env::args_os().skip_while(|arg| arg != "--config");
        resolve_path(
            args.nth(1).map(PathBuf::from),
            std::env::current_dir().unwrap_or_default(),
            std::env::current_exe().ok(),
        )
    })
}

/// `--config` wins, then an existing file in the working directory, then the
/// folder of the executable.
fn resolve_path(explicit: Option<PathBuf>, cwd: PathBuf, exe: Option<PathBuf>) -> PathBuf {
    if let Some(path) = explicit {
        return cwd.join(path);
    }
    let local = cwd.join("config.json");
    match exe {
        Some(exe) if !local.is_file() => exe.with_file_name("config.json"),
        _ => local,
    }
}

fn default_width() -> u32 {
    360
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub position: Position,
    pub appearance: Appearance,
    pub items: Vec<LauncherItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub mode: Mode,
    pub x: i32,
    pub y: i32,
    /// Windows device name. Disambiguates monitors with different scaling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor: Option<String>,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(alias = "thickness")]
    pub height: u32,
    pub always_on_top: bool,
    pub locked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Top,
    Bottom,
    Left,
    Right,
    Floating,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Appearance {
    pub opacity: f32,
    pub background_hex: String,
    pub text_hex: String,
    pub accent_hex: String,
    /// Glass shine over the background color.
    #[serde(default)]
    pub glossy: bool,
    pub font_size: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LauncherItem {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub path: String,
    /// Image or program whose icon is shown instead of the default one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub args: Vec<String>,
    pub working_dir: Option<String>,
    pub show_console: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Program,
    Bat,
}

/// Narrower bars stack their items in a column.
pub const VERTICAL_BELOW: u32 = 160;

impl Position {
    pub fn is_vertical(&self) -> bool {
        self.width < VERTICAL_BELOW
    }

    /// Swaps width and height, adjusting the width so the layout always changes.
    pub fn rotate(&mut self) {
        let vertical = self.is_vertical();
        std::mem::swap(&mut self.width, &mut self.height);
        self.width = if vertical {
            self.width.max(VERTICAL_BELOW)
        } else {
            self.width.clamp(52, VERTICAL_BELOW - 1)
        };
    }
}

impl Config {
    fn parse(json: &str) -> io::Result<Self> {
        let mut config: Self = serde_json::from_str(json.trim_start_matches('\u{feff}'))
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        if config.position.mode != Mode::Floating {
            config.position.mode = Mode::Floating;
            config.position.locked = false;
        }
        Ok(config)
    }

    pub fn pretty_json(&self) -> io::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn load_or_create_default(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        match fs::read_to_string(path) {
            Ok(json) => Self::parse(&json),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let config = Self::parse(include_str!("default.json"))?;
                let json = config.pretty_json()?;
                atomic_write(path, &json, false)?;
                Ok(config)
            }
            Err(err) => Err(err),
        }
    }
}

fn atomic_write(path: &Path, json: &str, replace: bool) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&temp)?;
    let result = (|| {
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if replace {
            fs::rename(&temp, path)
        } else {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            // Without MOVEFILE_REPLACE_EXISTING a concurrently created file wins.
            if unsafe { MoveFileExW(wide(&temp).as_ptr(), wide(path).as_ptr(), 0) } == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

impl Config {
    pub fn save_changes(&self, path: impl AsRef<Path>, previous: &Self) -> io::Result<()> {
        let path = path.as_ref();
        let current = Self::parse(&fs::read_to_string(path)?)?;
        if &current != previous {
            return Err(io::Error::other(
                "El archivo cambió. Recarga antes de guardar.",
            ));
        }
        atomic_write(path, &self.pretty_json()?, true)
    }

    pub fn new_item(&self) -> LauncherItem {
        let id = (1..)
            .map(|n| format!("item_{n}"))
            .find(|id| !self.items.iter().any(|i| i.id == *id))
            .unwrap();
        LauncherItem {
            id,
            name: String::new(),
            kind: Kind::Program,
            path: String::new(),
            icon: None,
            args: vec![],
            working_dir: None,
            enabled: true,
            show_console: false,
        }
    }
}

impl LauncherItem {
    pub fn set_file(&mut self, path: &Path) -> Result<(), String> {
        self.kind = match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "exe" => Kind::Program,
            "cmd" | "bat" => Kind::Bat,
            _ => return Err("Elige un archivo .exe, .bat o .cmd".into()),
        };
        if self.name.trim().is_empty() {
            self.name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        self.path = path.to_string_lossy().into_owned();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_then_preserves_user_changes_and_invalid_files() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!(
            "sobar-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut config = Config::load_or_create_default(&path)?;
        assert_eq!(config.items.len(), 3);
        assert_eq!(config, Config::load_or_create_default(&path)?);
        let original = config.clone();
        config.position.x = -200;
        config.position.mode = Mode::Floating;
        config.save_changes(&path, &original)?;
        assert_eq!(config, Config::load_or_create_default(&path)?);
        assert!(original.save_changes(&path, &original).is_err());
        assert_eq!(config, Config::load_or_create_default(&path)?);
        fs::write(&path, format!("\u{feff}{}", config.pretty_json()?))?;
        assert_eq!(config, Config::load_or_create_default(&path)?);
        fs::write(&path, "{")?;
        assert!(config.save_changes(&path, &config).is_err());
        assert_eq!(
            Config::load_or_create_default(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read_to_string(&path)?, "{");
        fs::remove_file(path)
    }

    #[test]
    fn path_prefers_argument_then_working_directory_then_executable() -> io::Result<()> {
        let cwd = std::env::temp_dir().join(format!("sobar-path-{}", std::process::id()));
        fs::create_dir(&cwd)?;
        let exe = Some(PathBuf::from(r"C:\Apps\SOBar.exe"));
        let resolve = |arg| resolve_path(arg, cwd.clone(), exe.clone());
        assert_eq!(resolve(None), Path::new(r"C:\Apps\config.json"));
        fs::write(cwd.join("config.json"), "{}")?;
        assert_eq!(resolve(None), cwd.join("config.json"));
        assert_eq!(resolve(Some("otro.json".into())), cwd.join("otro.json"));
        let absolute = PathBuf::from(r"D:\datos\config.json");
        assert_eq!(resolve(Some(absolute.clone())), absolute);
        fs::remove_dir_all(cwd)
    }

    #[test]
    fn rotate_always_changes_the_layout() {
        let mut p = Config::parse(include_str!("default.json"))
            .unwrap()
            .position;
        for (from, to) in [
            ((360, 52), (52, 360)),
            ((52, 360), (360, 52)),
            ((640, 300), (159, 640)),
            ((100, 90), (160, 100)),
            ((200, 48), (52, 200)),
        ] {
            (p.width, p.height) = from;
            let before = p.is_vertical();
            p.rotate();
            assert_eq!((p.width, p.height), to);
            assert_ne!(p.is_vertical(), before);
        }
    }

    #[test]
    fn rejects_unknown_modes_and_item_kinds() {
        let json = include_str!("default.json");
        for value in ["floating", "program"] {
            assert!(Config::parse(&json.replace(value, "unknown")).is_err());
        }
    }
}

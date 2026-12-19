use crate::{
    config::{self, Config, Kind, LauncherItem},
    native,
};
use eframe::egui::ColorImage;
use image::{ImageFormat, ImageReader, RgbaImage};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    path::Path,
};

/// Twice the size used on the bar, so it stays sharp on scaled monitors.
const SIZE: u32 = 44;
/// Longest side of the stored copies, enough for any scaling.
const STORED: u32 = 256;
const FOLDER: &str = "icons";
const CONSOLE: &[u8] = include_bytes!("../assets/console.png");

/// Everything that decides which picture an item shows.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key {
    custom: Option<String>,
    kind: Kind,
    path: String,
}

impl Key {
    pub fn new(item: &LauncherItem) -> Self {
        Self {
            custom: item.icon.clone().filter(|icon| !icon.trim().is_empty()),
            kind: item.kind,
            path: item.path.clone(),
        }
    }

    /// The custom icon, or an error if it was requested but cannot be used.
    pub fn custom(&self) -> Option<Result<ColorImage, String>> {
        // Relative paths start at the folder of config.json.
        let base = config::path().parent().unwrap_or(Path::new(""));
        Some(read(&base.join(self.custom.as_ref()?.trim())).map(texture))
    }

    /// The program's own icon or the console. None if the program has no icon.
    pub fn default_icon(&self) -> Option<ColorImage> {
        match self.kind {
            Kind::Program => native::icon(&self.path),
            Kind::Bat => decode(CONSOLE).map(texture),
        }
    }

    pub fn load(&self) -> Option<ColorImage> {
        self.custom()
            .and_then(Result::ok)
            .or_else(|| self.default_icon())
    }
}

/// Copies every chosen picture to the `icons` folder next to config.json, as a
/// PNG of at most 256 pixels, and points the items to the copies. Pictures that
/// cannot be read keep their path, since the editor already warns about them.
pub fn import(config: &mut Config, base: &Path) -> Result<(), String> {
    let folder = base.join(FOLDER);
    for item in &mut config.items {
        let Some(icon) = item.icon.as_deref().map(str::trim) else {
            continue;
        };
        let source = base.join(icon);
        if source.parent() == Some(folder.as_path()) {
            continue;
        }
        let Ok(picture) = read(&source) else {
            continue;
        };
        let name = store(&picture, &source, &folder)
            .map_err(|e| format!("No se pudo guardar el icono de {}: {e}", item.name))?;
        item.icon = Some(format!("{FOLDER}/{name}"));
    }
    Ok(())
}

/// Returns the file name, which depends on the contents: choosing the same
/// picture twice reuses the copy and a different one never overwrites it.
fn store(picture: &RgbaImage, source: &Path, folder: &Path) -> Result<String, String> {
    let picture = if picture.width().max(picture.height()) > STORED {
        fit(picture.clone(), STORED)
    } else {
        picture.clone()
    };
    let mut hasher = DefaultHasher::new();
    (picture.dimensions(), picture.as_raw()).hash(&mut hasher);
    let stem: String = source
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(32)
        .collect();
    let name = format!("{stem}-{:016x}.png", hasher.finish());
    let path = folder.join(&name);
    if !path.is_file() {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        // Never leave a half-written picture under the final name.
        let temp = folder.join(format!("{name}.{}.tmp", std::process::id()));
        let result = picture
            .save_with_format(&temp, ImageFormat::Png)
            .map_err(|e| e.to_string())
            .and_then(|()| fs::rename(&temp, &path).map_err(|e| e.to_string()));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result?;
    }
    Ok(name)
}

fn read(path: &Path) -> Result<RgbaImage, String> {
    if !path.is_file() {
        return Err("Icono no encontrado".into());
    }
    let bytes = fs::read(path).map_err(|e| format!("Icono ilegible: {e}"))?;
    decode(&bytes).ok_or_else(|| "Usa una imagen .png o .ico válida".into())
}

/// Reads PNG or ICO data, whatever the extension of the file was.
fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    match image::guess_format(bytes).ok()? {
        ImageFormat::Png => decode_as(bytes, ImageFormat::Png),
        ImageFormat::Ico => {
            decode_as(bytes, ImageFormat::Ico).or_else(|| largest_png_in_ico(bytes))
        }
        _ => None,
    }
}

fn decode_as(bytes: &[u8], format: ImageFormat) -> Option<RgbaImage> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}

/// Some converters store PNG pictures without transparency, with a palette or
/// with a wrong size in the directory. The ICO decoder rejects those files, but
/// the pictures inside are valid.
fn largest_png_in_ico(bytes: &[u8]) -> Option<RgbaImage> {
    let count = u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?);
    let number = |at: usize| -> Option<usize> {
        let raw = bytes.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(raw)).ok()
    };
    (0..usize::from(count))
        .filter_map(|n| {
            let entry = 6 + n * 16;
            let (length, start) = (number(entry + 8)?, number(entry + 12)?);
            let data = bytes.get(start..start.checked_add(length)?)?;
            decode_as(data, ImageFormat::Png)
        })
        .max_by_key(|picture| picture.width())
}

/// Scales the picture so that its longest side is `size`.
fn fit(mut picture: RgbaImage, size: u32) -> RgbaImage {
    // Transparent pixels must not tint the edges when resizing.
    for p in picture.pixels_mut() {
        let alpha = u16::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = (u16::from(*c) * alpha / 255) as u8;
        }
    }
    let mut fitted = image::DynamicImage::ImageRgba8(picture)
        .resize(size, size, image::imageops::FilterType::Triangle)
        .into_rgba8();
    for p in fitted.pixels_mut() {
        let alpha = u16::from(p.0[3]).max(1);
        for c in &mut p.0[..3] {
            *c = (u16::from(*c) * 255 / alpha).min(255) as u8;
        }
    }
    fitted
}

/// Centers the picture in a transparent square without distorting it.
fn texture(picture: RgbaImage) -> ColorImage {
    let fitted = fit(picture, SIZE);
    let mut canvas = RgbaImage::new(SIZE, SIZE);
    let x = (SIZE - fitted.width()) / 2;
    let y = (SIZE - fitted.height()) / 2;
    image::imageops::replace(&mut canvas, &fitted, x.into(), y.into());
    ColorImage::from_rgba_unmultiplied([SIZE as usize; 2], &canvas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;
    use image::{Rgb, RgbImage, Rgba};

    const NOTEPAD: &str = r"C:\Windows\System32\notepad.exe";

    fn item(kind: Kind, path: &str, icon: Option<&str>) -> LauncherItem {
        let config: Config = serde_json::from_str(include_str!("default.json")).unwrap();
        let mut item = config.new_item();
        item.kind = kind;
        item.path = path.into();
        item.icon = icon.map(Into::into);
        item
    }

    fn load(kind: Kind, path: &str, icon: Option<&str>) -> Option<ColorImage> {
        Key::new(&item(kind, path, icon)).load()
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sobar-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    /// An ICO file with the given PNG pictures, as simple converters write it.
    fn ico(pictures: &[RgbImage]) -> Vec<u8> {
        let mut header = vec![0, 0, 1, 0, pictures.len() as u8, 0];
        let mut data = Vec::new();
        for picture in pictures {
            let mut png = Cursor::new(Vec::new());
            picture.write_to(&mut png, ImageFormat::Png).unwrap();
            let png = png.into_inner();
            let start = 6 + pictures.len() * 16 + data.len();
            header.extend([
                picture.width() as u8,
                picture.height() as u8,
                0,
                0,
                1,
                0,
                24,
                0,
            ]);
            header.extend((png.len() as u32).to_le_bytes());
            header.extend((start as u32).to_le_bytes());
            data.extend(png);
        }
        header.extend(data);
        header
    }

    #[test]
    fn defaults_to_the_program_icon_or_the_console() {
        let console = load(Kind::Bat, r"C:\no existe\a.bat", None);
        assert!(console.is_some());
        assert_eq!(load(Kind::Program, NOTEPAD, None), native::icon(NOTEPAD));
        assert_eq!(load(Kind::Program, r"C:\no existe\a.exe", None), None);
        // A blank or unusable custom icon falls back to the default one.
        for icon in ["  ", r"C:\no existe\a.png", NOTEPAD] {
            assert_eq!(load(Kind::Bat, "a.bat", Some(icon)), console);
        }
    }

    #[test]
    fn loads_png_and_ico_without_distortion() {
        let dir = temp_dir("icon");
        let red = Rgb([255, 0, 0]);
        let wide = RgbImage::from_pixel(200, 100, red);
        wide.save(dir.join("a.png")).unwrap();
        image::DynamicImage::from(wide.clone())
            .into_rgba8()
            .save(dir.join("rgba.ico"))
            .unwrap();
        // The pictures of this file have no transparency.
        let small = RgbImage::from_pixel(16, 8, Rgb([0, 255, 0]));
        fs::write(dir.join("rgb.ico"), ico(&[small, wide.clone()])).unwrap();
        // A PNG renamed to .ico.
        fs::copy(dir.join("a.png"), dir.join("renombrado.ico")).unwrap();
        for name in ["a.png", "rgba.ico", "rgb.ico", "renombrado.ico"] {
            let image = load(Kind::Bat, "a.bat", dir.join(name).to_str()).unwrap();
            assert_eq!(image.resolution(), [SIZE as usize; 2]);
            assert_eq!(image[(22, 2)], Color32::TRANSPARENT, "{name}");
            assert_eq!(image[(22, 22)], Color32::from_rgb(255, 0, 0), "{name}");
        }
        // Truncated or unrelated data must be rejected without panicking.
        let valid = ico(&[wide]);
        for bytes in [&b"texto"[..], b"", &valid[..5], &valid[..20], &valid[..60]] {
            assert!(decode(bytes).is_none());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_keeps_an_internal_copy() {
        let dir = temp_dir("import");
        let original = dir.join("Mi logo (1).png");
        let mut picture = RgbaImage::from_pixel(600, 300, Rgba([200, 40, 10, 128]));
        picture.put_pixel(0, 0, Rgba([0; 4]));
        picture.save(&original).unwrap();
        let mut config: Config = serde_json::from_str(include_str!("default.json")).unwrap();
        config.items[0].icon = original.to_str().map(Into::into);
        config.items[1].icon = config.items[0].icon.clone();
        config.items[2].icon = Some("no existe.png".into());

        import(&mut config, &dir).unwrap();
        let icon = config.items[0].icon.clone().unwrap();
        assert!(icon.starts_with("icons/Mi-logo--1--"), "{icon}");
        assert_eq!(config.items[1].icon.as_ref(), Some(&icon));
        assert_eq!(config.items[2].icon.as_deref(), Some("no existe.png"));
        assert_eq!(fs::read_dir(dir.join(FOLDER)).unwrap().count(), 1);

        // The copy does not need the original and is not imported again.
        fs::remove_file(original).unwrap();
        let copy = read(&dir.join(&icon)).unwrap();
        assert_eq!(copy.dimensions(), (256, 128));
        let center = copy.get_pixel(128, 64).0;
        for (got, expected) in center.into_iter().zip([200u8, 40, 10, 128]) {
            assert!(got.abs_diff(expected) <= 2, "{center:?}");
        }
        let saved = config.clone();
        import(&mut config, &dir).unwrap();
        assert_eq!(config, saved);
        fs::remove_dir_all(dir).unwrap();
    }
}

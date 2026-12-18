use std::{env, fs, path::PathBuf, process::Command};

fn resource_compiler() -> PathBuf {
    if let Some(rc) = env::var_os("RC") {
        return rc.into();
    }
    let root = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use image::{
        ExtendedColorType,
        codecs::ico::{IcoEncoder, IcoFrame},
        imageops::FilterType,
    };

    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-changed=assets/icon5.png");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = image::open("assets/icon5.png")?;
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let pixels = source
            .resize_exact(size, size, FilterType::Lanczos3)
            .into_rgba8();
        if size == 64 {
            pixels.save(out.join("icon5.png"))?;
        }
        frames.push(IcoFrame::as_png(
            &pixels,
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    IcoEncoder::new(fs::File::create(out.join("icon5.ico"))?).encode_images(&frames)?;
    fs::write(out.join("icon5.rc"), "5 ICON \"icon5.ico\"\n")?;
    let status = Command::new(resource_compiler())
        .current_dir(&out)
        .args(["/nologo", "/fo", "icon5.res", "icon5.rc"])
        .status()
        .expect("Instala Windows SDK o indica la ruta de rc.exe en RC");
    assert!(status.success(), "Error al compilar icon5.rc");
    println!(
        "cargo:rustc-link-arg-bin=SOBar={}",
        out.join("icon5.res").display()
    );
    Ok(())
}

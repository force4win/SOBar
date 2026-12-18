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

fn main() {
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-changed=assets/icon5.ico");
    println!("cargo:rerun-if-changed=assets/icon5.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let res = out.join("icon5.res");
    let status = Command::new(resource_compiler())
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("assets/icon5.rc")
        .status()
        .expect("Instala Windows SDK o indica la ruta de rc.exe en RC");
    assert!(status.success(), "Error al compilar icon5.rc");
    println!("cargo:rustc-link-arg-bin=SOBar={}", res.display());

    // icon5: use the 64 px PNG from the same ICO for both egui windows.
    let ico = fs::read("assets/icon5.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let entry = ico[6..]
        .as_chunks::<16>()
        .0
        .iter()
        .take(count)
        .find(|e| e[0] == 64 && e[1] == 64)
        .expect("Falta el icono de 64 px. Ejecuta assets/icon5.ps1");
    let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
    let start = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
    fs::write(out.join("icon5.png"), &ico[start..start + size]).unwrap();
}

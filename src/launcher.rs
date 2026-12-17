use crate::config::{Kind, LauncherItem};
use std::{os::windows::process::CommandExt, path::Path, process::Command};

fn command(item: &LauncherItem) -> Result<Command, String> {
    if !item.enabled {
        return Err("Acceso desactivado".into());
    }
    let path = Path::new(&item.path);
    let explicit = path.components().count() > 1 || item.kind == Kind::Bat;
    if item.path.trim().is_empty() || (explicit && !path.is_file()) {
        return Err(format!("Archivo no encontrado: {}", item.path));
    }
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut cmd = match item.kind {
        Kind::Program => {
            if ext != "exe" && (explicit || !ext.is_empty()) {
                return Err("Selecciona un .exe o un nombre de programa".into());
            }
            let mut cmd = Command::new(&item.path);
            cmd.args(&item.args);
            cmd
        }
        Kind::Bat => {
            if !matches!(ext.as_str(), "bat" | "cmd") {
                return Err("Se requiere un .bat o .cmd".into());
            }
            let absolute = std::path::absolute(path).map_err(|e| e.to_string())?;
            // cmd /S removes the outer pair of quotes. Reject expansions and
            // metacharacters rather than interpreting arguments as shell syntax.
            let mut parts = Vec::new();
            for part in std::iter::once(absolute.to_str().ok_or("Ruta inválida")?)
                .chain(item.args.iter().map(String::as_str))
            {
                if part.contains(['"', '%', '!', '^', '&', '|', '<', '>', '\r', '\n', '\0']) {
                    return Err(
                        "El script o sus argumentos contienen caracteres especiales de cmd".into(),
                    );
                }
                parts.push(format!("\"{part}\""));
            }
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/D", "/V:OFF", "/S", "/C"])
                .raw_arg(format!("\"{}\"", parts.join(" ")));
            cmd
        }
    };
    if let Some(dir) = &item.working_dir {
        if !Path::new(dir).is_dir() {
            return Err(format!("Directorio no encontrado: {dir}"));
        }
        cmd.current_dir(dir);
    }
    cmd.creation_flags(if item.show_console { 0x10 } else { 0x08000000 });
    Ok(cmd)
}

pub fn launch_item(item: &LauncherItem) -> Result<(), String> {
    command(item)?
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", item.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn executes_program_and_batch_with_spaces() {
        let mut item = serde_json::from_str::<crate::config::Config>(include_str!("default.json"))
            .unwrap()
            .items
            .remove(0);
        let dir = std::env::temp_dir().join(format!("sobar test {}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        item.working_dir = Some(dir.to_string_lossy().into_owned());
        let exe = dir.join("test app.exe");
        std::fs::copy(
            Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/whoami.exe"),
            &exe,
        )
        .unwrap();
        item.set_file(&exe).unwrap();
        assert!(command(&item).unwrap().output().unwrap().status.success());
        let script = dir.join("test file.cmd");
        std::fs::write(&script, "@echo %~1>result.txt\r\n").unwrap();
        item.set_file(&script).unwrap();
        item.args = vec!["dos palabras".into()];
        assert!(command(&item).unwrap().output().unwrap().status.success());
        assert_eq!(
            std::fs::read_to_string(dir.join("result.txt"))
                .unwrap()
                .trim(),
            "dos palabras"
        );
        item.args.push("a&b".into());
        assert!(command(&item).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

//! Instala los permisos cuando se usa la AppImage. El .deb ya los incluye.
use super::helper::LOCAL_HELPER;
use std::{error::Error, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

pub(super) const RULES: &str = "/etc/udev/rules.d/70-voyager-control.rules";
pub(super) const POLICY: &str =
    "/usr/share/polkit-1/actions/io.github.poncho-ajmv.voyager-control.policy";

fn write(path: &str, data: &[u8], mode: u32) -> Result<(), Box<dyn Error>> {
    let path = Path::new(path);
    let context = |error| format!("{}: {error}", path.display());
    fs::create_dir_all(path.parent().ok_or("ruta sin carpeta")?).map_err(context)?;
    // Se reemplaza el archivo: el proceso con privilegios puede estar en uso.
    let temporary = path.with_extension("new");
    fs::write(&temporary, data).map_err(context)?;
    fs::set_permissions(&temporary, fs::Permissions::from_mode(mode)).map_err(context)?;
    fs::rename(&temporary, path).map_err(context)?;
    println!("Instalado: {}", path.display());
    Ok(())
}

fn reload_rules() {
    for args in [
        &["control", "--reload"][..],
        &["trigger", "--subsystem-match=hidraw"],
    ] {
        let _ = Command::new("udevadm").args(args).status();
    }
}

fn require_root() -> Result<(), Box<dyn Error>> {
    if unsafe { libc::geteuid() } == 0 {
        Ok(())
    } else {
        Err("Ejecutá este comando con sudo.".into())
    }
}

pub(super) fn install() -> Result<(), Box<dyn Error>> {
    require_root()?;
    write(LOCAL_HELPER, &fs::read("/proc/self/exe")?, 0o755)?;
    write(
        RULES,
        include_bytes!("../../../packaging/linux/70-voyager-control.rules"),
        0o644,
    )?;
    write(
        POLICY,
        include_bytes!("../../../packaging/linux/voyager-control.policy"),
        0o644,
    )?;
    reload_rules();
    println!("Listo. Abrí Voyager Control sin sudo.");
    Ok(())
}

pub(super) fn remove() -> Result<(), Box<dyn Error>> {
    require_root()?;
    // El .deb usa la misma política; si está instalado, la conserva.
    let package = Path::new("/usr/lib/udev/rules.d/70-voyager-control.rules").exists();
    for path in [LOCAL_HELPER, RULES, POLICY] {
        if path == POLICY && package {
            continue;
        }
        match fs::remove_file(path) {
            Ok(()) => println!("Quitado: {path}"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{path}: {error}").into()),
        }
    }
    let _ = fs::remove_dir(Path::new(LOCAL_HELPER).parent().ok_or("ruta sin carpeta")?);
    reload_rules();
    Ok(())
}

//! Proceso con privilegios: solo cambia el modo térmico y el límite del procesador.
//!
//! La app lo inicia con `pkexec` y le habla por stdin/stdout. Cada orden se valida aquí porque
//! quien la envía no tiene privilegios. Al cerrarse la app, restaura el procesador.
use super::status::text;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

pub(super) const HELPER_ARGUMENT: &str = "--helper";
pub(super) const PACKAGE_HELPER: &str = "/usr/bin/voyager-control";
pub(super) const LOCAL_HELPER: &str = "/usr/local/lib/voyager-control/voyager-control";
const EC_DEVICE: &str = r"\_SB.INOU";
const MODE_REGISTER: u16 = 0x751;
const MODES: [u8; 4] = [0x00, 0x10, 0x80, 0xA0];
const CPU: &str = "sys/devices/system/cpu";
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(60);

fn is_voyager(root: &Path) -> bool {
    text(&root.join("sys/class/dmi/id/product_name"))
        .is_some_and(|name| name.eq_ignore_ascii_case("Voyager a1600"))
}

// ---- Lado con privilegios ----

pub(super) fn serve() -> Result<(), Box<dyn std::error::Error>> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("--helper lo inicia la aplicación con pkexec.".into());
    }
    // Al cerrar la sesión llega SIGTERM antes que el fin de stdin: hay que restaurar primero.
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        unsafe { libc::signal(signal, libc::SIG_IGN) };
    }
    let mut machine = Machine::new(Path::new("/"));
    if is_voyager(&machine.root) && !Path::new("/proc/acpi/call").exists() {
        let _ = Command::new("/sbin/modprobe")
            .arg("acpi_call")
            .stderr(Stdio::null())
            .status();
    }
    let mut output = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let reply = match machine.handle(&line) {
            Ok(value) => format!("ok {value}\n"),
            Err(error) => format!("err {error}\n"),
        };
        if output
            .write_all(reply.as_bytes())
            .and_then(|()| output.flush())
            .is_err()
        {
            break;
        }
    }
    machine.release_cpu()?;
    Ok(())
}

struct Machine {
    root: PathBuf,
    limit: Option<CpuLimit>,
}

struct CpuLimit {
    percent: u32,
    /// Valores previos, en el orden en que deben restaurarse: primero el boost.
    original: Vec<(PathBuf, String)>,
    applied: Vec<(PathBuf, String)>,
}

fn write_value(path: &Path, value: &str) -> Result<(), String> {
    fs::write(path, value).map_err(|error| format!("{}: {error}", path.display()))
}

fn number(path: &Path) -> Option<u64> {
    text(path)?.parse().ok()
}

impl Machine {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            limit: None,
        }
    }

    fn handle(&mut self, line: &str) -> Result<String, String> {
        if !is_voyager(&self.root) {
            return Err("Este equipo no es una Voyager a1600.".into());
        }
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["mode"] => self.ec(&format!("{EC_DEVICE}.ECRR {MODE_REGISTER:#x}")),
            ["mode", value] => {
                let value = value
                    .parse()
                    .ok()
                    .filter(|value| MODES.contains(value))
                    .ok_or("Modo no permitido.")?;
                self.ec(&format!("{EC_DEVICE}.ECRW {MODE_REGISTER:#x} {value:#x}"))
            }
            ["cpu"] => Ok(self.cpu_state()),
            ["cpu", "off"] => self.release_cpu().map(|()| "off".into()),
            ["cpu", percent] => {
                let percent = percent
                    .parse()
                    .ok()
                    .filter(|percent| (50..=100).contains(percent))
                    .ok_or("Límite no permitido.")?;
                self.limit_cpu(percent).map(|()| percent.to_string())
            }
            _ => Err("Orden desconocida.".into()),
        }
    }

    fn ec(&self, call: &str) -> Result<String, String> {
        let path = self.root.join("proc/acpi/call");
        if !path.exists() {
            return Err(
                "Falta el módulo acpi_call. Instalalo (acpi-call-dkms) y volvé a abrir la app."
                    .into(),
            );
        }
        write_value(&path, call)?;
        let reply = fs::read(&path).map_err(|error| error.to_string())?;
        parse_ec_reply(&String::from_utf8_lossy(&reply)).map(|value| value.to_string())
    }

    fn policies(&self) -> Vec<PathBuf> {
        let mut policies: Vec<_> = fs::read_dir(self.root.join(CPU).join("cpufreq"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("policy"))
            .map(|entry| entry.path())
            .collect();
        policies.sort();
        policies
    }

    fn limit_cpu(&mut self, percent: u32) -> Result<(), String> {
        let policies = self.policies();
        if policies.is_empty() {
            return Err("Linux no permite limitar este procesador (falta cpufreq).".into());
        }
        let global_boost = self.root.join(CPU).join("cpufreq/boost");
        let boosts: Vec<_> = if global_boost.exists() {
            vec![global_boost]
        } else {
            let boosts = policies.iter().map(|policy| policy.join("boost"));
            boosts.filter(|path| path.exists()).collect()
        };
        let original = match self.limit.take() {
            Some(limit) => limit.original,
            None => boosts
                .iter()
                .cloned()
                .chain(
                    policies
                        .iter()
                        .map(|policy| policy.join("scaling_max_freq")),
                )
                .map(|path| {
                    let value =
                        text(&path).ok_or_else(|| format!("No se leyó {}.", path.display()))?;
                    Ok((path, value))
                })
                .collect::<Result<_, String>>()?,
        };
        let applied = self.write_limit(&policies, &boosts, percent);
        self.limit = Some(CpuLimit {
            percent,
            original,
            applied: applied.as_ref().cloned().unwrap_or_default(),
        });
        if let Err(error) = applied {
            self.release_cpu()?;
            return Err(error);
        }
        Ok(())
    }

    fn write_limit(
        &self,
        policies: &[PathBuf],
        boosts: &[PathBuf],
        percent: u32,
    ) -> Result<Vec<(PathBuf, String)>, String> {
        for boost in boosts {
            write_value(boost, "0")?;
        }
        let mut applied: Vec<_> = boosts
            .iter()
            .map(|path| (path.clone(), "0".to_owned()))
            .collect();
        for policy in policies {
            let maximum = number(&policy.join("cpuinfo_max_freq"))
                .ok_or("Linux no informó la frecuencia del procesador.")?;
            let nominal = self
                .nominal_khz(policy)
                .filter(|&nominal| nominal > 0 && nominal <= maximum);
            if nominal.is_none() && boosts.is_empty() {
                return Err("Linux no permite desactivar el boost de este procesador.".into());
            }
            let minimum = number(&policy.join("cpuinfo_min_freq")).unwrap_or(0);
            let target = (nominal.unwrap_or(maximum) * u64::from(percent) / 100).max(minimum);
            let path = policy.join("scaling_max_freq");
            write_value(&path, &target.to_string())?;
            // El kernel puede ajustar el valor al paso más cercano; se conserva el que quedó.
            let actual = number(&path).ok_or("Linux no confirmó el límite del procesador.")?;
            if actual > target + target / 20 {
                return Err("Linux no aceptó el límite del procesador.".into());
            }
            applied.push((path, actual.to_string()));
        }
        Ok(applied)
    }

    fn nominal_khz(&self, policy: &Path) -> Option<u64> {
        let cpu = policy.file_name()?.to_str()?.strip_prefix("policy")?;
        let path = format!("{CPU}/cpu{cpu}/acpi_cppc/nominal_freq");
        Some(number(&self.root.join(path))? * 1000)
    }

    /// `off`, el porcentaje activo o `changed` si otro programa modificó el límite.
    fn cpu_state(&self) -> String {
        match &self.limit {
            None => "off".into(),
            Some(limit) => {
                let unchanged = limit
                    .applied
                    .iter()
                    .all(|(path, value)| text(path).as_ref() == Some(value));
                if unchanged {
                    limit.percent.to_string()
                } else {
                    "changed".into()
                }
            }
        }
    }

    fn release_cpu(&mut self) -> Result<(), String> {
        let Some(limit) = &self.limit else {
            return Ok(());
        };
        let mut result = Ok(());
        for (path, value) in &limit.original {
            if let Err(error) = write_value(path, value) {
                result = Err(error);
            }
        }
        if result.is_ok() {
            self.limit = None;
        }
        result
    }
}

fn parse_ec_reply(reply: &str) -> Result<u8, String> {
    let reply = reply.trim_matches(['\0', '\n', ' ']);
    let value = reply
        .strip_prefix("0x")
        .and_then(|hex| u64::from_str_radix(hex, 16).ok());
    value
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(|| format!("El controlador del equipo respondió: {reply}"))
}

// ---- Lado de la aplicación ----

struct Client {
    input: std::process::ChildStdin,
    replies: mpsc::Receiver<String>,
}

#[derive(Default)]
struct Link {
    client: Option<Client>,
    failure: Option<(Instant, String)>,
}

static LINK: Mutex<Link> = Mutex::new(Link {
    client: None,
    failure: None,
});

fn connect() -> Result<Client, String> {
    if !is_voyager(Path::new("/")) {
        return Err("Este equipo no es una Voyager a1600.".into());
    }
    let helper = [PACKAGE_HELPER, LOCAL_HELPER]
        .into_iter()
        .find(|path| Path::new(path).exists())
        .ok_or("Faltan los permisos. Instalá el .deb o ejecutá la AppImage con sudo y --setup.")?;
    let mut child = Command::new("pkexec")
        .args(["--disable-internal-agent", helper, HELPER_ARGUMENT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("No se pudo iniciar pkexec: {error}"))?;
    let input = child.stdin.take().ok_or("pkexec sin entrada")?;
    let output = child.stdout.take().ok_or("pkexec sin salida")?;
    let (sender, replies) = mpsc::channel();
    std::thread::spawn(move || {
        read_replies(output, &sender);
        let _ = child.wait();
    });
    Ok(Client { input, replies })
}

fn read_replies(output: impl Read, sender: &mpsc::Sender<String>) {
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        if sender.send(line).is_err() {
            return;
        }
    }
}

impl Client {
    fn request(&mut self, command: &str) -> Result<Result<String, String>, String> {
        let lost = "Linux no autorizó el control de energía y modos.";
        writeln!(self.input, "{command}").map_err(|_| lost.to_owned())?;
        let reply = self
            .replies
            .recv_timeout(REPLY_TIMEOUT)
            .map_err(|_| lost.to_owned())?;
        match reply.split_once(' ') {
            Some(("ok", value)) => Ok(Ok(value.to_owned())),
            Some(("err", error)) => Ok(Err(error.to_owned())),
            _ => Err(lost.to_owned()),
        }
    }
}

pub(super) fn request(command: &str) -> Result<String, String> {
    let mut link = LINK
        .lock()
        .map_err(|_| "control de energía bloqueado".to_owned())?;
    if link.client.is_none() {
        // El modo se consulta cada dos segundos: no se pide autorización en cada lectura.
        if let Some((when, error)) = &link.failure
            && when.elapsed() < RETRY_DELAY
        {
            return Err(error.clone());
        }
        match connect() {
            Ok(client) => link.client = Some(client),
            Err(error) => {
                link.failure = Some((Instant::now(), error.clone()));
                return Err(error);
            }
        }
    }
    let reply = link
        .client
        .as_mut()
        .expect("conexión recién creada")
        .request(command);
    reply.unwrap_or_else(|error| {
        link.client = None;
        link.failure = Some((Instant::now(), error.clone()));
        Err(error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(name: &str) -> Machine {
        let root = std::env::temp_dir().join(format!("voyager-{name}-{}", std::process::id()));
        let machine = Machine::new(&root);
        for (path, value) in [
            ("sys/class/dmi/id/product_name", "Voyager a1600"),
            ("sys/devices/system/cpu/cpufreq/boost", "1"),
            ("sys/devices/system/cpu/cpu0/acpi_cppc/nominal_freq", "3200"),
        ] {
            put(&machine, path, value);
        }
        for (file, value) in [
            ("cpuinfo_max_freq", "4900000"),
            ("cpuinfo_min_freq", "400000"),
            ("scaling_max_freq", "4900000"),
        ] {
            put(&machine, &format!("{CPU}/cpufreq/policy0/{file}"), value);
        }
        machine
    }

    fn put(machine: &Machine, path: &str, value: &str) {
        let path = machine.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }

    fn cpu(machine: &Machine) -> (String, String) {
        let read = |path: &str| text(&machine.root.join(CPU).join(path)).unwrap();
        (
            read("cpufreq/boost"),
            read("cpufreq/policy0/scaling_max_freq"),
        )
    }

    #[test]
    fn cpu_limit_uses_the_nominal_frequency_and_restores_the_original() {
        let mut machine = machine("cpu");
        let original = cpu(&machine);
        assert_eq!(machine.handle("cpu").unwrap(), "off");
        machine.handle("cpu 100").unwrap();
        assert_eq!(cpu(&machine), ("0".into(), "3200000".into()));
        machine.handle("cpu 50").unwrap();
        assert_eq!(cpu(&machine), ("0".into(), "1600000".into()));
        assert_eq!(machine.handle("cpu").unwrap(), "50");
        put(&machine, "sys/devices/system/cpu/cpufreq/boost", "1");
        assert_eq!(machine.handle("cpu").unwrap(), "changed");
        machine.handle("cpu off").unwrap();
        assert_eq!(cpu(&machine), original);
        fs::remove_dir_all(&machine.root).unwrap();
    }

    #[test]
    fn rejects_other_computers_and_values_outside_the_list() {
        let mut machine = machine("reject");
        for order in [
            "mode 32",
            "mode 0x10",
            "cpu 49",
            "cpu 101",
            "cpu -1",
            "ec 1",
            "",
        ] {
            assert!(machine.handle(order).is_err(), "{order}");
        }
        assert_eq!(cpu(&machine).0, "1");
        put(&machine, "sys/class/dmi/id/product_name", "Voyager a1700");
        assert!(machine.handle("cpu 90").is_err());
        fs::remove_dir_all(&machine.root).unwrap();
    }

    #[test]
    fn ec_replies_must_be_one_byte() {
        assert_eq!(parse_ec_reply("0x80\0\n"), Ok(0x80));
        for reply in ["not called", "Error: AE_NOT_FOUND", "0x100", ""] {
            assert!(parse_ec_reply(reply).is_err(), "{reply}");
        }
    }
}

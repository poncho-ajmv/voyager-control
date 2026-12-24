//! Uso y temperatura de la GPU AMD dedicada desde amdgpu.
use super::status::text;
use std::path::{Path, PathBuf};

pub struct GpuReader(PathBuf);

fn number(path: &Path) -> Option<u64> {
    text(path)?.parse().ok()
}

impl GpuReader {
    pub fn open() -> Option<Self> {
        Self::open_in(Path::new("/"))
    }

    /// La dedicada es la que tiene más memoria propia.
    fn open_in(root: &Path) -> Option<Self> {
        std::fs::read_dir(root.join("sys/class/drm"))
            .ok()?
            .flatten()
            .map(|entry| entry.path().join("device"))
            .filter(|device| device.join("gpu_busy_percent").exists())
            .max_by_key(|device| number(&device.join("mem_info_vram_total")))
            .map(Self)
    }

    pub fn read(&self) -> Option<(u8, Option<u8>)> {
        // Apagada por ahorro de energía: consultarla la encendería.
        if text(&self.0.join("power/runtime_status")).as_deref() == Some("suspended") {
            return Some((0, None));
        }
        let load = number(&self.0.join("gpu_busy_percent"))?.min(100) as u8;
        let temperature = std::fs::read_dir(self.0.join("hwmon"))
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|chip| number(&chip.path().join("temp1_input")))
            .and_then(|value| u8::try_from(value / 1000).ok());
        Some((load, temperature))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_dedicated_gpu_and_does_not_wake_it() {
        let root = std::env::temp_dir().join(format!("voyager-gpu-{}", std::process::id()));
        let put = |path: &str, value: &str| {
            let path = root.join("sys/class/drm").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, value).unwrap();
        };
        put("card0/device/gpu_busy_percent", "9");
        put("card0/device/mem_info_vram_total", "536870912");
        put("card1/device/gpu_busy_percent", "75");
        put("card1/device/mem_info_vram_total", "12868124672");
        put("card1/device/hwmon/hwmon4/temp1_input", "58000");
        let gpu = GpuReader::open_in(&root).unwrap();
        assert_eq!(gpu.read(), Some((75, Some(58))));
        put("card1/device/power/runtime_status", "suspended");
        assert_eq!(gpu.read(), Some((0, None)));
        std::fs::remove_dir_all(root).unwrap();
    }
}

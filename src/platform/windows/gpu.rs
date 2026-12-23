//! Sensores de GPU por ADL (AMD): uso y temperatura vía PMLOG.
//! Se enlaza en tiempo de ejecución contra atiadlxx.dll del driver; sin DLL no hay lector.

use std::ffi::c_void;

const ADL_OK: i32 = 0;
const ADL_MAX_ADAPTERS: i32 = 40;
const PMLOG_MAX_SENSORS: usize = 256;
const PMLOG_TEMPERATURE_EDGE: usize = 8;
const PMLOG_ACTIVITY_GFX: usize = 19;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PmlogSensor {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct PmlogOutput {
    size: i32,
    sensors: [PmlogSensor; PMLOG_MAX_SENSORS],
}

type AllocCallback = unsafe extern "C" fn(u32) -> *mut c_void;
type MainControlCreate = unsafe extern "system" fn(AllocCallback, i32, *mut *mut c_void) -> i32;
type MainControlDestroy = unsafe extern "system" fn(*mut c_void) -> i32;
type AdapterCountGet = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
type QueryPmlogGet = unsafe extern "system" fn(*mut c_void, i32, *mut PmlogOutput) -> i32;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

unsafe extern "system" {
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

unsafe extern "C" fn adl_alloc(size: u32) -> *mut c_void {
    unsafe { malloc(size as usize) }
}

struct AdlLibrary(*mut c_void);

impl AdlLibrary {
    fn open() -> Option<Self> {
        use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut};

        let required = unsafe { GetSystemDirectoryW(null_mut(), 0) };
        if required == 0 {
            return None;
        }
        let mut path = vec![0_u16; required as usize];
        let written = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), required) };
        if written == 0 || written >= required {
            return None;
        }
        path.truncate(written as usize);
        path.push(b'\\' as u16);
        path.extend(OsStr::new("atiadlxx.dll").encode_wide());
        path.push(0);

        let module = unsafe { LoadLibraryW(path.as_ptr()) };
        (!module.is_null()).then(|| Self(module))
    }
}

impl Drop for AdlLibrary {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

pub struct GpuReader {
    _library: AdlLibrary,
    destroy: MainControlDestroy,
    query: QueryPmlogGet,
    context: *mut c_void,
    adapter: i32,
}

impl GpuReader {
    pub fn open() -> Option<Self> {
        unsafe {
            let library = AdlLibrary::open()?;
            let module = library.0;
            let create = load_symbol::<MainControlCreate>(module, c"ADL2_Main_Control_Create")?;
            let destroy = load_symbol::<MainControlDestroy>(module, c"ADL2_Main_Control_Destroy")?;
            let count =
                load_symbol::<AdapterCountGet>(module, c"ADL2_Adapter_NumberOfAdapters_Get")?;
            let query = load_symbol::<QueryPmlogGet>(module, c"ADL2_New_QueryPMLogData_Get")?;
            let mut context: *mut c_void = std::ptr::null_mut();
            if create(adl_alloc, 1, &mut context) != ADL_OK || context.is_null() {
                return None;
            }
            let mut reader = Self {
                _library: library,
                destroy,
                query,
                context,
                adapter: 0,
            };
            let mut adapters = 0;
            if count(context, &mut adapters) != ADL_OK {
                return None;
            }
            reader.adapter = (0..adapters.clamp(1, ADL_MAX_ADAPTERS)).find(|&index| {
                query_pmlog(query, context, index)
                    .is_some_and(|output| is_discrete_gpu(&output.sensors))
            })?;
            Some(reader)
        }
    }

    pub fn read(&self) -> Option<(u8, Option<u8>)> {
        let output = unsafe { query_pmlog(self.query, self.context, self.adapter) }?;
        let load = output.sensors[PMLOG_ACTIVITY_GFX];
        if load.supported != 1 {
            return None;
        }
        let temperature = output.sensors[PMLOG_TEMPERATURE_EDGE];
        Some((
            load.value.clamp(0, 100) as u8,
            (temperature.supported == 1 && (1..=125).contains(&temperature.value))
                .then_some(temperature.value as u8),
        ))
    }
}

impl Drop for GpuReader {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.context) };
    }
}

unsafe fn load_symbol<T: Copy>(module: *mut c_void, name: &std::ffi::CStr) -> Option<T> {
    let address = unsafe { GetProcAddress(module, name.as_ptr().cast()) };
    if address.is_null() {
        return None;
    }
    Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&address) })
}

unsafe fn query_pmlog(
    query: QueryPmlogGet,
    context: *mut c_void,
    adapter: i32,
) -> Option<PmlogOutput> {
    let mut output = PmlogOutput {
        size: std::mem::size_of::<PmlogOutput>() as i32,
        sensors: [PmlogSensor::default(); PMLOG_MAX_SENSORS],
    };
    (unsafe { query(context, adapter, &mut output) } == ADL_OK).then_some(output)
}

// Solo GPU dedicada: la integrada expone temperatura por otros sensores y sin actividad GFX.
fn is_discrete_gpu(sensors: &[PmlogSensor; PMLOG_MAX_SENSORS]) -> bool {
    let temperature = sensors[PMLOG_TEMPERATURE_EDGE];
    temperature.supported == 1
        && (1..=125).contains(&temperature.value)
        && sensors[PMLOG_ACTIVITY_GFX].supported == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discrete_gpu_needs_edge_temperature_and_activity() {
        let mut sensors = [PmlogSensor::default(); PMLOG_MAX_SENSORS];
        assert!(!is_discrete_gpu(&sensors));
        sensors[PMLOG_TEMPERATURE_EDGE] = PmlogSensor {
            supported: 1,
            value: 42,
        };
        assert!(
            !is_discrete_gpu(&sensors),
            "sin sensor de actividad no sirve"
        );
        sensors[PMLOG_ACTIVITY_GFX] = PmlogSensor {
            supported: 1,
            value: 7,
        };
        assert!(is_discrete_gpu(&sensors));
        sensors[PMLOG_TEMPERATURE_EDGE].value = 0;
        assert!(!is_discrete_gpu(&sensors), "temperatura 0 = GPU apagada");
    }
}

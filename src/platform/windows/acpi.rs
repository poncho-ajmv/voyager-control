use std::{error::Error, io, sync::OnceLock};
const ACPI_DRIVER: &str = r"\\.\ACPIDriver";
const IOCTL_READ_EC: u32 = 0x9C40_A488;
const IOCTL_WRITE_EC: u32 = 0x9C40_A48C;

static MODEL_VERIFIED: OnceLock<()> = OnceLock::new();

fn ensure_voyager_model() -> Result<(), Box<dyn Error>> {
    if MODEL_VERIFIED.get().is_none() {
        check_voyager_model()?;
        let _ = MODEL_VERIFIED.set(());
    }
    Ok(())
}

fn check_voyager_model() -> Result<(), Box<dyn Error>> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut};

    type Hkey = *mut std::ffi::c_void;
    const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002_u32 as isize as Hkey;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: Hkey,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut std::ffi::c_void,
            data_size: *mut u32,
        ) -> i32;
    }

    let sub_key: Vec<u16> = OsStr::new("HARDWARE\\DESCRIPTION\\System\\BIOS")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("SystemProductName")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut product_name = [0_u16; 128];
    let mut size_bytes = std::mem::size_of_val(&product_name) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            product_name.as_mut_ptr().cast(),
            &mut size_bytes,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status).into());
    }
    let chars = (size_bytes as usize / 2)
        .saturating_sub(1)
        .min(product_name.len());
    let product_name = String::from_utf16_lossy(&product_name[..chars]);
    if !product_name.eq_ignore_ascii_case("Voyager a1600") {
        return Err(format!(
            "Se esperaba una Corsair Voyager a1600, pero Windows informa `{product_name}`; no se cambiará el modo"
        )
        .into());
    }
    Ok(())
}

pub(crate) const EC_SOURCE: &str = r"\\.\ACPIDriver";
pub(crate) const ZONES_SOURCE: &str =
    "Contador WMI (Win32_PerfFormattedData_Counters_ThermalZoneInformation)";

pub(crate) fn read_ec(address: u32) -> Result<[u8; 4], Box<dyn Error>> {
    ensure_voyager_model()?;
    let mut output = [0_u8; 4];
    device_io_control(IOCTL_READ_EC, address, 0, &mut output)?;
    Ok(output)
}

pub(crate) fn write_ec(address: u32, value: u32) -> Result<(), Box<dyn Error>> {
    ensure_voyager_model()?;
    let mut ignored_output = [0_u8; 4];
    device_io_control(IOCTL_WRITE_EC, address, value, &mut ignored_output)
}

fn device_io_control(
    code: u32,
    address: u32,
    value: u32,
    output: &mut [u8; 4],
) -> Result<(), Box<dyn Error>> {
    use std::{
        ffi::OsStr,
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };

    type Handle = *mut std::ffi::c_void;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: Handle = -1_isize as Handle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const std::ffi::c_void,
            creation: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn DeviceIoControl(
            handle: Handle,
            code: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut std::ffi::c_void,
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    let wide_name: Vec<u16> = OsStr::new(ACPI_DRIVER)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let handle = unsafe {
        CreateFileW(
            wide_name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error().into());
    }

    let input = [address.to_le_bytes(), value.to_le_bytes()].concat();
    let mut returned = 0_u32;
    let succeeded = unsafe {
        DeviceIoControl(
            handle,
            code,
            input.as_ptr(),
            input.len() as u32,
            output.as_mut_ptr(),
            output.len() as u32,
            &mut returned,
            null_mut(),
        )
    };
    let last_error = if succeeded == 0 {
        Some(io::Error::last_os_error())
    } else if returned != output.len() as u32 {
        Some(io::Error::other(format!(
            "respuesta IOCTL incompleta: {returned} bytes"
        )))
    } else {
        None
    };
    unsafe { CloseHandle(handle) };
    if let Some(error) = last_error {
        return Err(error.into());
    }
    Ok(())
}

pub(crate) fn query_thermal_zone_counters() -> Result<String, Box<dyn Error>> {
    let script = "Get-CimInstance -Namespace root/cimv2 \
        -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation \
        | Select-Object Name,Temperature,HighPrecisionTemperature \
        | ConvertTo-Csv -NoTypeInformation";
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| format!("No se pudo ejecutar PowerShell: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("PowerShell terminó con error: {}", stderr.trim()).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

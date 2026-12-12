use std::path::{Path, PathBuf};

pub fn cache_icon(input: &Path) -> Option<String> {
    let cache = cache_dir()?;
    std::fs::create_dir_all(&cache).ok()?;

    let key = hash_path(input);
    let out = cache.join(format!("{:016x}.png", key));

    if out.exists() {
        return Some(out.to_string_lossy().into_owned());
    }

    extract_to_png(input, &out).ok()?;
    if out.exists() {
        Some(out.to_string_lossy().into_owned())
    } else {
        None
    }
}

fn hash_path(p: &Path) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    p.to_string_lossy().hash(&mut h);
    if let Ok(md) = std::fs::metadata(p) {
        if let Ok(mtime) = md.modified() {
            if let Ok(dur) = mtime.duration_since(std::time::UNIX_EPOCH) {
                dur.as_secs().hash(&mut h);
            }
        }
    }
    h.finish()
}

fn cache_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library").join("Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base: Option<PathBuf> = None;

    base.map(|b| b.join("gamelib").join("covers"))
}

#[cfg(windows)]
fn extract_to_png(input: &Path, output: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
        CreateCompatibleDC, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let wide: Vec<u16> = input.as_os_str().encode_wide().chain(std::iter::once(0)).collect();

    let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || shfi.hIcon.is_null() {
        return Err("SHGetFileInfoW failed".into());
    }
    let hicon = shfi.hIcon;

    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetIconInfo(hicon, &mut info) } == 0 {
        unsafe { DestroyIcon(hicon) };
        return Err("GetIconInfo failed".into());
    }

    let mut bm: BITMAP = unsafe { std::mem::zeroed() };
    unsafe {
        GetObjectW(
            info.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut _,
        )
    };
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight as u32;
    if w == 0 || h == 0 {
        unsafe {
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
            DestroyIcon(hicon);
        }
        return Err("empty bitmap".into());
    }

    let hdc = unsafe { CreateCompatibleDC(0) };
    let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w as i32;
    bmi.bmiHeader.biHeight = -(h as i32);
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB as u32;

    let mut pixels = vec![0u8; (w * h * 4) as usize];
    unsafe {
        GetDIBits(
            hdc,
            info.hbmColor,
            0,
            h,
            pixels.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS as u32,
        );
    }
    for chunk in pixels.chunks_exact_mut(4) {
        chunk.swap(0, 2); // BGRA -> RGBA
    }
    if !pixels.chunks_exact(4).any(|p| p[3] > 0) {
        for chunk in pixels.chunks_exact_mut(4) {
            chunk[3] = 255;
        }
    }

    unsafe {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        DeleteDC(hdc);
        DestroyIcon(hicon);
    }

    let img = image::RgbaImage::from_raw(w, h, pixels).ok_or("build image failed")?;
    img.save(output).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn extract_to_png(input: &Path, output: &Path) -> Result<(), String> {
    use std::process::Command;

    if input.extension().and_then(|e| e.to_str()) == Some("app") {
        let plist = input.join("Contents/Info.plist");
        if plist.exists() {
            if let Ok(out) = Command::new("plutil")
                .args(["-extract", "CFBundleIconFile", "raw", "-o", "-"])
                .arg(&plist)
                .output()
            {
                if out.status.success() {
                    let mut name = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !name.ends_with(".icns") {
                        name.push_str(".icns");
                    }
                    let icns = input.join("Contents/Resources").join(&name);
                    if icns.exists() {
                        if let Ok(s) = Command::new("sips")
                            .args(["-s", "format", "png", "-z", "256", "256"])
                            .arg(&icns)
                            .arg("--out")
                            .arg(output)
                            .status()
                        {
                            if s.success() && output.exists() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }

    let tmp = output.parent().ok_or("no parent")?;
    let _ = std::fs::remove_file(output);
    let status = Command::new("qlmanage")
        .args(["-t", "-s", "256", "-o"])
        .arg(tmp)
        .arg(input)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("qlmanage failed".into());
    }

    let fname = input.file_name().ok_or("no filename")?.to_string_lossy().to_string();
    for cand in [
        tmp.join(format!("{}.png", fname)),
        tmp.join(format!(
            "{}.png",
            input.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default()
        )),
    ] {
        if cand.exists() {
            std::fs::rename(&cand, output).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("qlmanage produced no output".into())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn extract_to_png(_input: &Path, _output: &Path) -> Result<(), String> {
    Err("unsupported platform".into())
}
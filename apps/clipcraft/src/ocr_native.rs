//! The system's own text recognisers (#227), and the power state the background reading waits
//! on. Nothing here talks to a network: each recogniser runs on this computer.
//!
//! - macOS: the Vision framework (`VNRecognizeTextRequest`), through `objc2-vision`. Its
//!   bindings for what is used here are safe functions, so this part has no `unsafe`.
//! - Windows: `Windows.Media.Ocr`, through the `windows` crate, with the user's profile
//!   languages. The one `unsafe` call is `RoInitialize` (see `win::init_winrt`); the calls into
//!   the recogniser are safe wrappers.
//! - Linux: the `tesseract` program, when it is installed (nothing is bundled). It is started
//!   with an argument list, never a shell; the picture goes in on its standard input as a PNG
//!   and the text comes back on its standard output.
//!
//! The Windows part and the Linux part are checked by the tests that run on every system with a
//! fake recogniser, and by a type check for the Windows target; they could not be run on a real
//! Windows computer from the development machine (see the pull request).

use crate::ocr::{Engine, OcrError, Picture};
use std::sync::Arc;

/// The recogniser of this system, if it has one.
pub fn system() -> Option<Arc<dyn Engine>> {
    imp::system()
}

/// Is the computer running on battery now? The background reading waits while it is. Unknown
/// counts as no (a desktop computer has no battery).
pub fn on_battery() -> bool {
    imp::on_battery()
}

/// The picture as a PNG, for the recognisers that take a file's bytes.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn png(pic: &Picture<'_>) -> Result<Vec<u8>, OcrError> {
    let img = image::RgbaImage::from_raw(pic.width as u32, pic.height as u32, pic.rgba.to_vec())
        .ok_or_else(|| OcrError::Engine("the picture's pixels do not fit its size".into()))?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| OcrError::Engine(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::AnyThread;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{
        VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
        VNRequestTextRecognitionLevel,
    };

    pub fn system() -> Option<Arc<dyn Engine>> {
        Some(Arc::new(Vision))
    }

    struct Vision;

    impl Engine for Vision {
        fn recognise(&self, pic: &Picture<'_>) -> Result<String, OcrError> {
            let data = NSData::with_bytes(&super::png(pic)?);
            let options: Retained<NSDictionary<VNImageOption, AnyObject>> = NSDictionary::new();
            let handler = VNImageRequestHandler::initWithData_options(
                VNImageRequestHandler::alloc(),
                &data,
                &options,
            );
            let request = VNRecognizeTextRequest::new();
            request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
            request.setUsesLanguageCorrection(true);
            request.setAutomaticallyDetectsLanguage(true);
            let as_request: Retained<VNRequest> =
                Retained::into_super(Retained::into_super(request.clone()));
            let requests = NSArray::from_retained_slice(&[as_request]);
            handler
                .performRequests_error(&requests)
                .map_err(|e| OcrError::Engine(e.localizedDescription().to_string()))?;
            let mut lines = Vec::new();
            if let Some(found) = request.results() {
                for observation in &found {
                    if let Some(best) = observation.topCandidates(1).iter().next() {
                        lines.push(best.string().to_string());
                    }
                }
            }
            Ok(lines.join("\n"))
        }
    }

    /// `pmset -g batt` says "Now drawing from 'Battery Power'" or "'AC Power'". It is asked at
    /// most once a minute.
    pub fn on_battery() -> bool {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
        let mut last = crate::sync::LockExt::lock_or_recover(&LAST);
        if let Some((at, answer)) = *last
            && at.elapsed() < Duration::from_secs(60)
        {
            return answer;
        }
        let answer = std::process::Command::new("/usr/bin/pmset")
            .args(["-g", "batt"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("Battery Power"))
            .unwrap_or(false);
        *last = Some((Instant::now(), answer));
        answer
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    pub fn system() -> Option<Arc<dyn Engine>> {
        Some(Arc::new(WindowsOcr))
    }

    struct WindowsOcr;

    /// Why Windows can't read (shown translated in Settings and About, #325).
    const NO_LANGUAGE: &str =
        "Windows has no text recognition language installed (Settings, Time & language)";

    fn fail(e: windows::core::Error) -> OcrError {
        OcrError::Engine(e.message())
    }

    /// WinRT wants the thread it is used from to be set up. Asking twice, or on a thread that
    /// is already set up, is answered with an error code that is fine to ignore.
    #[allow(unsafe_code, reason = "RoInitialize has no safe wrapper")]
    fn init_winrt() {
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
        // SAFETY: called with a valid apartment type, from the thread that then makes the WinRT
        // calls below; nothing is passed by pointer.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    }

    impl Engine for WindowsOcr {
        fn unavailable(&self) -> Option<&'static str> {
            init_winrt();
            OcrEngine::TryCreateFromUserProfileLanguages()
                .is_err()
                .then_some(NO_LANGUAGE)
        }

        fn recognise(&self, pic: &Picture<'_>) -> Result<String, OcrError> {
            init_winrt();
            let engine = OcrEngine::TryCreateFromUserProfileLanguages()
                .map_err(|_| OcrError::Engine(NO_LANGUAGE.into()))?;
            let largest = OcrEngine::MaxImageDimension().map_err(fail)? as usize;
            if pic.width > largest || pic.height > largest {
                return Err(OcrError::TooLarge);
            }
            // BGRA on white: the recogniser takes no transparency.
            let mut bgra = Vec::with_capacity(pic.rgba.len());
            for px in pic.rgba.as_chunks::<4>().0 {
                let a = u32::from(px[3]);
                let over = |c: u8| ((u32::from(c) * a + 255 * (255 - a)) / 255) as u8;
                bgra.extend_from_slice(&[over(px[2]), over(px[1]), over(px[0]), 255]);
            }
            let writer = DataWriter::new().map_err(fail)?;
            writer.WriteBytes(&bgra).map_err(fail)?;
            let buffer = writer.DetachBuffer().map_err(fail)?;
            let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
                &buffer,
                BitmapPixelFormat::Bgra8,
                pic.width as i32,
                pic.height as i32,
                BitmapAlphaMode::Ignore,
            )
            .map_err(fail)?;
            let result = engine
                .RecognizeAsync(&bitmap)
                .map_err(fail)?
                .join()
                .map_err(fail)?;
            Ok(result.Text().map_err(fail)?.to_string())
        }
    }

    /// `GetSystemPowerStatus`: `ACLineStatus` 0 is "off line", running on battery.
    #[allow(unsafe_code, reason = "GetSystemPowerStatus is a Win32 call")]
    pub fn on_battery() -> bool {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut status = SYSTEM_POWER_STATUS {
            ACLineStatus: 255,
            BatteryFlag: 0,
            BatteryLifePercent: 0,
            SystemStatusFlag: 0,
            BatteryLifeTime: 0,
            BatteryFullLifeTime: 0,
        };
        // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS for the call's duration.
        let ok = unsafe { GetSystemPowerStatus(&raw mut status) };
        ok != 0 && status.ACLineStatus == 0
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    pub fn system() -> Option<Arc<dyn Engine>> {
        let program = find_in_path("tesseract", std::env::var_os("PATH").as_deref())?;
        Some(Arc::new(Tesseract { program }))
    }

    /// The first executable file called `name` in the `PATH`.
    pub(super) fn find_in_path(name: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
        use std::os::unix::fs::PermissionsExt;
        std::env::split_paths(path?)
            .map(|d| d.join(name))
            .find(|p| {
                p.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    }

    struct Tesseract {
        program: PathBuf,
    }

    impl Engine for Tesseract {
        fn recognise(&self, pic: &Picture<'_>) -> Result<String, OcrError> {
            let bytes = super::png(pic)?;
            // `tesseract stdin stdout`: the picture in, the text out, no files, no network.
            let mut child = Command::new(&self.program)
                .args(["stdin", "stdout"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| OcrError::Engine(e.to_string()))?;
            let mut stdin = child.stdin.take();
            let mut stdout = child.stdout.take();
            let feed = std::thread::spawn(move || {
                if let Some(mut s) = stdin.take() {
                    let _ = s.write_all(&bytes);
                }
            });
            let drain = std::thread::spawn(move || {
                let mut text = String::new();
                if let Some(mut o) = stdout.take() {
                    // Capped (a few times what is kept); the rest is read and dropped so the
                    // program is never left blocked on a full pipe.
                    let _ = o.by_ref().take(1 << 20).read_to_string(&mut text);
                    let _ = std::io::copy(&mut o, &mut std::io::sink());
                }
                text
            });
            // The caller stops waiting after the time limit; the program must not outlive it.
            let deadline = Instant::now() + crate::ocr::TIME_LIMIT + Duration::from_secs(5);
            let status = loop {
                match child.try_wait() {
                    Ok(Some(s)) => break s,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    Ok(None) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(OcrError::TimedOut);
                    }
                    Err(e) => return Err(OcrError::Engine(e.to_string())),
                }
            };
            let _ = feed.join();
            let text = drain.join().unwrap_or_default();
            if status.success() {
                Ok(text)
            } else {
                Err(OcrError::Engine(
                    "tesseract could not read the picture".into(),
                ))
            }
        }
    }

    /// Battery state from the kernel's power supplies: any battery that says "Discharging" and
    /// no mains supply that is online.
    pub fn on_battery() -> bool {
        let Ok(dir) = std::fs::read_dir("/sys/class/power_supply") else {
            return false;
        };
        let (mut discharging, mut mains) = (false, false);
        for entry in dir.flatten() {
            let read = |f: &str| {
                std::fs::read_to_string(entry.path().join(f))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            match read("type").as_str() {
                "Battery" => discharging |= read("status") == "Discharging",
                "Mains" | "USB" => mains |= read("online") == "1",
                _ => {}
            }
        }
        discharging && !mains
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod imp {
    use super::*;

    pub fn system() -> Option<Arc<dyn Engine>> {
        None
    }

    pub fn on_battery() -> bool {
        false
    }
}

/// A picture of `text` drawn in black on white with the app's own font, for the test that runs
/// the real recogniser: (width, height, RGBA).
#[cfg(test)]
pub fn sample_picture(text: &str) -> (usize, usize, Vec<u8>) {
    use ab_glyph::{Font, FontRef, ScaleFont};
    let font = FontRef::try_from_slice(include_bytes!("../../../assets/fonts/inter-regular.otf"))
        .expect("the bundled font reads");
    let scaled = font.as_scaled(ab_glyph::PxScale::from(72.0));
    let (w, h) = (1100usize, 160usize);
    let mut gray = vec![255u8; w * h];
    let mut x = 40.0_f32;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        let glyph = id.with_scale_and_position(72.0, ab_glyph::point(x, 40.0 + scaled.ascent()));
        x += scaled.h_advance(id);
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            outline.draw(|gx, gy, cov| {
                let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if (0..w as i32).contains(&px) && (0..h as i32).contains(&py) {
                    let i = py as usize * w + px as usize;
                    gray[i] = gray[i].min((255.0 * (1.0 - cov)) as u8);
                }
            });
        }
    }
    let rgba = gray.iter().flat_map(|g| [*g, *g, *g, 255]).collect();
    (w, h, rgba)
}

#[cfg(test)]
mod linux_tests {
    #[cfg(target_os = "linux")]
    use super::imp::find_in_path;
    #[cfg(target_os = "linux")]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(target_os = "linux")]
    #[test]
    fn tesseract_is_found_only_as_an_executable_file_in_the_path() {
        let dir = std::env::temp_dir().join(format!("clipcraft-ocr-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("tesseract");
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        let path = std::env::join_paths([&dir]).unwrap();
        assert_eq!(
            find_in_path("tesseract", Some(&path)),
            None,
            "not executable yet"
        );
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find_in_path("tesseract", Some(&path)), Some(file));
        assert_eq!(find_in_path("tesseract", None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_a_png_of_the_same_size() {
        let (w, h, rgba) = sample_picture("Hi");
        let bytes = png(&Picture {
            width: w,
            height: h,
            rgba: &rgba,
        })
        .unwrap();
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width() as usize, back.height() as usize), (w, h));
        assert!(
            png(&Picture {
                width: 3,
                height: 3,
                rgba: &[0; 4]
            })
            .is_err()
        );
    }

    #[test]
    fn the_power_state_can_be_asked() {
        // Only that it answers without a crash: the answer depends on the computer.
        let _ = on_battery();
    }
}

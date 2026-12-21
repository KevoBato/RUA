//! RetroBat's own SDL3 (`emulationstation\SDL3.dll`), loaded when a game
//! starts, as RetroBat's emulatorLauncher does: to see the pads the way an
//! SDL3 emulator will (their GUIDs, order and button layout), and to watch
//! for the exit hotkey while the game runs.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

use libloading::Library;

const SDL_INIT_GAMEPAD: u32 = 0x2000;
/// SDL_GamepadButton
pub const BUTTON_BACK: c_int = 4;
pub const BUTTON_START: c_int = 6;

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlGuid {
    data: [u8; 16],
}

/// One device SDL3 lists, in its order.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// Its place in SDL's list.
    pub order: usize,
    pub name: String,
    pub path: String,
    /// SDL's GUID string, 32 lowercase hex digits.
    pub guid: String,
    pub vendor: u16,
    pub product: u16,
    /// Its SDL3 gamepad mapping ("<guid>,<name>,a:b0,b:b1,..."), None for a
    /// joystick SDL has no mapping for.
    pub mapping: Option<String>,
}

pub struct Sdl {
    lib: Library,
}

/// How RetroBat sets SDL3 up before listing pads (its "RetroBat" profile),
/// and which drivers to leave out for an emulator with an older SDL3.
/// Without raw input, SDL3's own defaults (RetroBat's "Sdl3Default").
fn retrobat_hints(emulator_sdl: Option<(u32, u32)>, raw_input: bool) -> Vec<(&'static str, &'static str)> {
    let mut hints = vec![
        ("SDL_JOYSTICK_HIDAPI", "1"),
        ("SDL_JOYSTICK_RAWINPUT", if raw_input { "1" } else { "0" }),
        ("SDL_JOYSTICK_ENHANCED_REPORTS", if raw_input { "0" } else { "1" }),
        ("SDL_JOYSTICK_HIDAPI_COMBINE_JOY_CONS", "1"),
    ];
    // SDL 3.4 moved some pads to new drivers, which changes their GUID and
    // place: an emulator below 3.4 (or of an unknown version) sees them the
    // 3.2 way
    let below = |minor: u32| emulator_sdl.map_or(true, |(major, m)| major == 3 && m < minor);
    if below(4) {
        for h in [
            "SDL_JOYSTICK_HIDAPI_8BITDO",
            "SDL_JOYSTICK_HIDAPI_FLYDIGI",
            "SDL_JOYSTICK_HIDAPI_SINPUT",
            "SDL_JOYSTICK_HIDAPI_ZUIKI",
            "SDL_JOYSTICK_HIDAPI_SWITCH2",
            "SDL_JOYSTICK_HIDAPI_GIP",
            "SDL_JOYSTICK_HIDAPI_GAMESIR",
            "SDL_JOYSTICK_GAMEINPUT_RAW",
        ] {
            hints.push((h, "0"));
        }
    } else if below(5) {
        hints.push(("SDL_JOYSTICK_HIDAPI_GAMESIR", "0"));
    }
    hints
}

/// The SDL3 version built into an emulator, from its `SDL-3.x.y` revision
/// string (or an SDL3.dll next to it is left to the caller). None if not found.
pub fn emulator_sdl_version(exe: &Path) -> Option<(u32, u32)> {
    let bytes = std::fs::read(exe).ok()?;
    let mut at = 0;
    while let Some(i) = bytes[at..].windows(4).position(|w| w == b"SDL-") {
        let start = at + i + 4;
        let rest = &bytes[start..bytes.len().min(start + 40)];
        let text: String = rest.iter().take_while(|b| b.is_ascii_graphic()).map(|&b| b as char).collect();
        let text = text.strip_prefix("release-").unwrap_or(&text);
        let mut parts = text.split(|c: char| !c.is_ascii_digit());
        if let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) {
            if let (Ok(major), Ok(minor), false) = (a.parse::<u32>(), b.parse::<u32>(), c.is_empty()) {
                if major == 3 && text.starts_with(&format!("{a}.{b}.{c}")) {
                    return Some((major, minor));
                }
            }
        }
        at = start;
    }
    None
}

impl Sdl {
    pub fn load(dll: &Path) -> Option<Sdl> {
        // SAFETY: RetroBat's own SDL3.dll, whose functions are called with
        // the C signatures of SDL3's API below
        unsafe { Library::new(dll).ok().map(|lib| Sdl { lib }) }
    }

    unsafe fn f<T: Copy>(&self, name: &[u8]) -> Option<T> {
        self.lib.get::<T>(name).ok().map(|s| *s)
    }

    fn set_hint(&self, name: &str, value: &str) {
        unsafe {
            if let (Some(f), Ok(n), Ok(v)) = (
                self.f::<unsafe extern "C" fn(*const c_char, *const c_char) -> bool>(b"SDL_SetHint\0"),
                CString::new(name),
                CString::new(value),
            ) {
                f(n.as_ptr(), v.as_ptr());
            }
        }
    }

    fn string(p: *const c_char) -> String {
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }

    /// The devices, listed the way RetroBat lists them for an emulator with
    /// this SDL3 version.
    pub fn devices(&self, emulator_sdl: Option<(u32, u32)>, raw_input: bool) -> Vec<Device> {
        for (k, v) in retrobat_hints(emulator_sdl, raw_input) {
            self.set_hint(k, v);
        }
        unsafe { self.list() }.unwrap_or_default()
    }

    unsafe fn list(&self) -> Option<Vec<Device>> {
        type Id = u32;
        let init = self.f::<unsafe extern "C" fn(u32) -> bool>(b"SDL_InitSubSystem\0")?;
        let quit = self.f::<unsafe extern "C" fn(u32)>(b"SDL_QuitSubSystem\0")?;
        let pump = self.f::<unsafe extern "C" fn()>(b"SDL_PumpEvents\0")?;
        let joysticks = self.f::<unsafe extern "C" fn(*mut c_int) -> *mut Id>(b"SDL_GetJoysticks\0")?;
        let name = self.f::<unsafe extern "C" fn(Id) -> *const c_char>(b"SDL_GetJoystickNameForID\0")?;
        let path = self.f::<unsafe extern "C" fn(Id) -> *const c_char>(b"SDL_GetJoystickPathForID\0")?;
        let vendor = self.f::<unsafe extern "C" fn(Id) -> u16>(b"SDL_GetJoystickVendorForID\0")?;
        let product = self.f::<unsafe extern "C" fn(Id) -> u16>(b"SDL_GetJoystickProductForID\0")?;
        let is_gamepad = self.f::<unsafe extern "C" fn(Id) -> bool>(b"SDL_IsGamepad\0")?;
        let mapping = self.f::<unsafe extern "C" fn(Id) -> *mut c_char>(b"SDL_GetGamepadMappingForID\0")?;
        let guid = self.f::<unsafe extern "C" fn(Id) -> SdlGuid>(b"SDL_GetJoystickGUIDForID\0")?;
        let free = self.f::<unsafe extern "C" fn(*mut c_void)>(b"SDL_free\0")?;

        if !init(SDL_INIT_GAMEPAD) {
            return None;
        }
        // Windows lists pads after init, as device-added events
        let mut count: c_int = 0;
        for _ in 0..20 {
            pump();
            let ids = joysticks(&mut count);
            if !ids.is_null() {
                free(ids as *mut c_void);
            }
            if count > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut out = Vec::new();
        let ids = joysticks(&mut count);
        if !ids.is_null() {
            for (order, &id) in std::slice::from_raw_parts(ids, count.max(0) as usize).iter().enumerate() {
                let map = if is_gamepad(id) {
                    let p = mapping(id);
                    let m = (!p.is_null()).then(|| Self::string(p));
                    if !p.is_null() {
                        free(p as *mut c_void);
                    }
                    m
                } else {
                    None
                };
                out.push(Device {
                    order,
                    name: Self::string(name(id)),
                    path: Self::string(path(id)),
                    guid: guid(id).data.iter().map(|b| format!("{b:02x}")).collect(),
                    vendor: vendor(id),
                    product: product(id),
                    mapping: map,
                });
            }
            free(ids as *mut c_void);
        }
        quit(SDL_INIT_GAMEPAD);
        Some(out)
    }

    /// Waits until `stop()` says so or a pad holds Back and Start together for
    /// half a second (RetroBat's exit hotkey: Select + Start). True for the
    /// hotkey. Works while the game has the focus.
    pub fn wait_for_exit_hotkey(&self, stop: &dyn Fn() -> bool) -> bool {
        self.set_hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        unsafe { self.watch(stop) }.unwrap_or(false)
    }

    unsafe fn watch(&self, stop: &dyn Fn() -> bool) -> Option<bool> {
        type Id = u32;
        let init = self.f::<unsafe extern "C" fn(u32) -> bool>(b"SDL_InitSubSystem\0")?;
        let quit = self.f::<unsafe extern "C" fn(u32)>(b"SDL_QuitSubSystem\0")?;
        let pump = self.f::<unsafe extern "C" fn()>(b"SDL_PumpEvents\0")?;
        let gamepads = self.f::<unsafe extern "C" fn(*mut c_int) -> *mut Id>(b"SDL_GetGamepads\0")?;
        let open = self.f::<unsafe extern "C" fn(Id) -> *mut c_void>(b"SDL_OpenGamepad\0")?;
        let close = self.f::<unsafe extern "C" fn(*mut c_void)>(b"SDL_CloseGamepad\0")?;
        let button = self.f::<unsafe extern "C" fn(*mut c_void, c_int) -> bool>(b"SDL_GetGamepadButton\0")?;
        let free = self.f::<unsafe extern "C" fn(*mut c_void)>(b"SDL_free\0")?;

        if !init(SDL_INIT_GAMEPAD) {
            return None;
        }
        let mut open_pads: Vec<(Id, *mut c_void)> = Vec::new();
        let mut held = 0u32;
        let mut tick = 0u32;
        let mut hit = false;
        while !stop() {
            pump();
            // New pads every second
            if tick % 20 == 0 {
                let mut n: c_int = 0;
                let ids = gamepads(&mut n);
                if !ids.is_null() {
                    for &id in std::slice::from_raw_parts(ids, n.max(0) as usize) {
                        if !open_pads.iter().any(|(i, _)| *i == id) {
                            let pad = open(id);
                            if !pad.is_null() {
                                open_pads.push((id, pad));
                            }
                        }
                    }
                    free(ids as *mut c_void);
                }
            }
            tick = tick.wrapping_add(1);
            let pressed = open_pads.iter().any(|&(_, p)| button(p, BUTTON_BACK) && button(p, BUTTON_START));
            held = if pressed { held + 1 } else { 0 };
            if held >= 10 {
                hit = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        for (_, p) in open_pads {
            close(p);
        }
        quit(SDL_INIT_GAMEPAD);
        Some(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sdl_version_built_into_an_emulator() {
        let d = std::env::temp_dir().join(format!("rua-sdl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("emu.exe");
        std::fs::write(&exe, b"xxSDL-2.30.1-abc\0yySDL-release-3.4.2-deadbeef\0").unwrap();
        assert_eq!(emulator_sdl_version(&exe), Some((3, 4)));
        std::fs::write(&exe, b"nothing here SDL-").unwrap();
        assert_eq!(emulator_sdl_version(&exe), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn older_emulators_see_pads_the_sdl_3_2_way() {
        let off = |v| retrobat_hints(v, true).iter().any(|(k, val)| *k == "SDL_JOYSTICK_HIDAPI_8BITDO" && *val == "0");
        assert!(off(Some((3, 2))) && off(None));
        assert!(!off(Some((3, 4))));
        assert!(retrobat_hints(Some((3, 4)), true).iter().any(|(k, _)| *k == "SDL_JOYSTICK_HIDAPI_GAMESIR"));
        assert!(!retrobat_hints(Some((3, 5)), true).iter().any(|(k, _)| *k == "SDL_JOYSTICK_HIDAPI_GAMESIR"));
    }
}

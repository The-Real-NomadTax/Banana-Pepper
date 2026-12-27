//! One Windows adapter for native Windows and Wine. No physical drivers.
#![allow(non_snake_case, dead_code)]
#[path = "../../../../guest/win32/controllers.rs"]
mod controllers;
#[path = "../../../../guest/win32/dinput.rs"]
mod dinput;
#[path = "../../../../crates/banana-input/src/pad.rs"]
mod pad;
#[path = "../../../../guest/win32/rt.rs"]
mod rt;
#[path = "../../../../guest/win32/xinput.rs"]
mod xinput;
use core::ptr;
#[link(
    name = "kernel32",
    kind = "raw-dylib",
    import_name_type = "undecorated"
)]
unsafe extern "system" {
    fn VirtualProtect(p: *mut u8, n: usize, protect: u32, old: *mut u32) -> i32;
    fn FlushInstructionCache(p: isize, address: *const u8, n: usize) -> i32;
    fn GetCurrentProcess() -> isize;
    fn GetCurrentProcessId() -> u32;
    fn GetTickCount() -> u32;
    fn GetEnvironmentVariableA(name: *const u8, value: *mut u8, n: u32) -> u32;
    fn DisableThreadLibraryCalls(module: isize) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn CreateFileA(
        name: *const u8,
        access: u32,
        share: u32,
        security: *mut u8,
        creation: u32,
        flags: u32,
        template: isize,
    ) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn WriteFile(
        file: isize,
        data: *const u8,
        n: u32,
        written: *mut u32,
        overlapped: *mut u8,
    ) -> i32;
}
#[link(name = "user32", kind = "raw-dylib", import_name_type = "undecorated")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
    fn MapVirtualKeyA(code: u32, kind: u32) -> u32;
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
}
static mut VTABLE: [usize; 32] = [0; 32];
static mut OBJECT: [usize; 20] = [0; 20];
static mut KEYS: [(u32, u32); 64] = [(0, 0); 64];
static mut KEY_COUNT: usize = 0;
static mut PADS: [(u32, u32); 64] = [(0, 0); 64];
static mut PAD_COUNT: usize = 0;
static mut MOVES: pad::Movement = pad::Movement::STEERING;
static mut FRAME: u32 = u32::MAX;
static mut TICK: u32 = 0;
static mut HELD: u32 = 0;
static mut PRESSED: u32 = 0;
static mut RELEASED: u32 = 0;
static mut STEER: i32 = 0;
static mut THROTTLE: i32 = 0;
fn log(message: &[u8]) {
    unsafe {
        let f = CreateFileA(
            c"h2overdrive-hook.log".as_ptr().cast(),
            4,
            3,
            ptr::null_mut(),
            4,
            0x80,
            0,
        );
        if f != -1 {
            let mut n = 0;
            WriteFile(
                f,
                message.as_ptr(),
                message.len() as u32,
                &mut n,
                ptr::null_mut(),
            );
            CloseHandle(f);
        }
    }
}
unsafe fn env<'a>(name: &[u8], buffer: &'a mut [u8; 1024]) -> &'a [u8] {
    let n = unsafe { GetEnvironmentVariableA(name.as_ptr(), buffer.as_mut_ptr(), 1024) } as usize;
    &buffer[..if n < 1024 { n } else { 0 }]
}
unsafe fn initialize_controls() {
    unsafe {
        let mut b = [0; 1024];
        let text = env(b"ARCADE_H2OVERDRIVE_KEYS\0", &mut b);
        KEY_COUNT = pad::parse_bindings(text, &mut *ptr::addr_of_mut!(KEYS));
        if KEY_COUNT == 0 {
            log(b"Missing H2Overdrive key bindings\r\n");
            ExitProcess(71);
        }
        for i in 0..KEY_COUNT {
            let scan = KEYS[i].1;
            let scan = if scan & 0x80 != 0 {
                0xe000 | (scan & 0x7f)
            } else {
                scan
            };
            KEYS[i].1 = MapVirtualKeyA(scan, 3);
        }
        PAD_COUNT =
            pad::parse_bindings(env(b"ARCADE_PAD\0", &mut b), &mut *ptr::addr_of_mut!(PADS));
        MOVES = pad::Movement::parse(Some(env(b"ARCADE_MOVE\0", &mut b)), pad::Movement::STEERING);
        TICK = GetTickCount();
    }
}
unsafe fn update() {
    unsafe {
        // The engine's keyboard/input history counter advances once per input frame.
        let frame = ptr::read_volatile(0x6aca18 as *const u32);
        if FRAME == frame {
            return;
        }
        FRAME = frame;
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let focused = pid == GetCurrentProcessId();
        let state = controllers::read();
        if focused
            && (GetAsyncKeyState(27) < 0 || (state.held(pad::BACK) && state.held(pad::START)))
        {
            ExitProcess(0);
        }
        let mut held = 0u32;
        let mut keyboard = 0u32;
        if focused {
            for &(target, key) in &(&*ptr::addr_of!(KEYS))[..KEY_COUNT] {
                if target < 32 && key != 0 && GetAsyncKeyState(key as i32) < 0 {
                    held |= 1 << target;
                }
            }
            keyboard = held;
            for target in 1..=21 {
                if pad::target_held(&state, &(&*ptr::addr_of!(PADS))[..PAD_COUNT], target) {
                    held |= 1 << target;
                }
            }
        }
        PRESSED = held & !HELD;
        RELEASED = HELD & !held;
        HELD = held;
        let now = GetTickCount();
        let delta = now.wrapping_sub(TICK).min(50) as i32;
        TICK = now;
        let (x, y) = if focused {
            state.movement(&*ptr::addr_of!(MOVES))
        } else {
            (0, 0)
        };
        let left = held & (1 << 1) != 0;
        let right = held & (1 << 2) != 0;
        if left != right {
            STEER = (STEER + if left { -delta * 12 } else { delta * 12 }).clamp(-4096, 4096);
        } else if x != 0 {
            STEER = x * 4096 / pad::AXIS_MAX;
        } else {
            let step = delta * 20;
            STEER = if STEER > 0 {
                (STEER - step).max(0)
            } else {
                (STEER + step).min(0)
            };
        }
        let bound = &(&*ptr::addr_of!(PADS))[..PAD_COUNT];
        let gas = if keyboard & (1 << 3) != 0 {
            255
        } else if focused {
            pad::target_level(&state, bound, 3) as i32
        } else {
            0
        };
        let reverse = if keyboard & (1 << 4) != 0 {
            255
        } else if focused {
            pad::target_level(&state, bound, 4) as i32
        } else {
            0
        };
        THROTTLE = (gas - reverse) * 4096 / 255;
        if y != 0 && THROTTLE == 0 {
            THROTTLE = (-y * 4096 / pad::AXIS_MAX).clamp(-4096, 4096);
        }
        // Populate the engine's keypad queue and held flag as its controller
        // update does for registered physical devices. ESI is its argument.
        core::arch::asm!(
            "push esi",
            "mov esi, {object}",
            "call {poll}",
            "pop esi",
            object = in(reg) ptr::addr_of_mut!(OBJECT).cast::<u8>(),
            poll = in(reg) 0x508e50usize,
            clobber_abi("C"),
        );
    }
}
unsafe extern "system" fn controls(device: i32) -> *mut usize {
    unsafe {
        update();
    }
    if device == 3 {
        ptr::addr_of_mut!(OBJECT).cast()
    } else {
        ptr::null_mut()
    }
}
unsafe extern "C" fn board_init() -> i32 {
    log(b"Virtual desktop cabinet ready\r\n");
    1
}
unsafe extern "thiscall" fn kind(_this: *mut u8) -> i32 {
    3
}
unsafe extern "thiscall" fn steer(_this: *mut u8, _raw: i32) -> f32 {
    unsafe {
        update();
        STEER as f32 / 4096.0
    }
}
unsafe extern "thiscall" fn throttle(_this: *mut u8, _raw: i32) -> f32 {
    unsafe {
        update();
        THROTTLE as f32 / 4096.0
    }
}
macro_rules! button {
    ($name:ident,$state:ident,$target:expr) => {
        unsafe extern "thiscall" fn $name(_this: *mut u8) -> i32 {
            unsafe {
                update();
                i32::from($state & (1 << $target) != 0)
            }
        }
    };
}
button!(start_held, HELD, 5);
button!(start_pressed, PRESSED, 5);
button!(start_released, RELEASED, 5);
button!(view_held, HELD, 6);
button!(view_pressed, PRESSED, 6);
button!(view_released, RELEASED, 6);
macro_rules! keypad {
    ($name:ident, $state:ident) => {
        unsafe extern "thiscall" fn $name(_this: *mut u8, digit: u32) -> i32 {
            unsafe {
                update();
                let target = match digit {
                    0..=8 => 11 + digit,
                    9 => 20,  // Telephone keypad '*': back up.
                    10 => 10, // Telephone keypad '0'.
                    11 => 21, // Telephone keypad '#': done.
                    _ => return 0,
                };
                i32::from($state & (1 << target) != 0)
            }
        }
    };
}
keypad!(pin_held, HELD);
keypad!(pin_pressed, PRESSED);
keypad!(pin_released, RELEASED);
unsafe fn redirect(address: usize, target: usize) -> bool {
    unsafe {
        let mut old = 0;
        if VirtualProtect(address as *mut u8, 7, 0x40, &mut old) == 0 {
            return false;
        }
        let mut bytes = [0xb8, 0, 0, 0, 0, 0xff, 0xe0];
        bytes[1..5].copy_from_slice(&(target as u32).to_le_bytes());
        ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, 7);
        FlushInstructionCache(GetCurrentProcess(), address as *const u8, 7);
        let mut ignored = 0;
        VirtualProtect(address as *mut u8, 7, old, &mut ignored) != 0
    }
}
unsafe fn install() -> bool {
    unsafe {
        for (address, expected) in [
            (
                0x483110usize,
                &[0xa1, 0x70, 0xca, 0x74, 0, 0x8b, 0x50, 0x40][..],
            ),
            (
                0x509d30,
                &[
                    0x53, 0x8b, 0x5c, 0x24, 8, 0x56, 0x8b, 0x35, 0x54, 0x2b, 0x79, 0,
                ][..],
            ),
        ] {
            if core::slice::from_raw_parts(address as *const u8, expected.len()) != expected {
                log(b"Incompatible H2Overdrive cabinet instructions\r\n");
                return false;
            }
        }
        if core::slice::from_raw_parts(0x508e50 as *const u8, 7)
            != [0x8b, 6, 0x8b, 0x50, 0x0c, 0x53, 0x57]
        {
            return false;
        }
        if ptr::read(0x657b94 as *const u32) != 0x51e450
            || ptr::read(0x657bb0 as *const u32) != 0x4859c0
        {
            return false;
        }
        for i in 0..32 {
            VTABLE[i] = ptr::read((0x657b94 + i * 4) as *const u32) as usize;
        }
        VTABLE[6] = kind as *const () as usize;
        VTABLE[7] = steer as *const () as usize;
        VTABLE[8] = throttle as *const () as usize;
        for (i, f) in [
            (11, start_held as *const ()),
            (12, start_released as *const ()),
            (13, start_pressed as *const ()),
            (17, view_held as *const ()),
            (18, view_pressed as *const ()),
            (19, view_released as *const ()),
            (20, view_held as *const ()),
            (21, view_pressed as *const ()),
            (22, view_released as *const ()),
            (26, start_held as *const ()),
            (27, start_pressed as *const ()),
            (28, start_released as *const ()),
        ] {
            VTABLE[i] = f as usize;
        }
        VTABLE[29] = pin_held as *const () as usize;
        VTABLE[30] = pin_pressed as *const () as usize;
        VTABLE[31] = pin_released as *const () as usize;
        OBJECT[0] = ptr::addr_of!(VTABLE) as usize;
        initialize_controls();
        redirect(0x483110, board_init as *const () as usize)
            && redirect(0x509d30, controls as *const () as usize)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn cbDeclareRevision(_revision: *mut f32) -> i32 {
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn cbGetErrMsg(_code: i32, output: *mut u8) -> i32 {
    if !output.is_null() {
        unsafe {
            *output = 0;
        }
    }
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn cbAOut(_board: i32, _channel: i32, _range: i32, _value: u16) -> i32 {
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn _DllMainCRTStartup(
    module: isize,
    reason: u32,
    _reserved: *mut u8,
) -> i32 {
    unsafe {
        if reason == 1 {
            DisableThreadLibraryCalls(module);
            if !install() {
                log(b"H2Overdrive adapter failed to initialize\r\n");
                return 0;
            }
            log(b"H2Overdrive desktop adapter installed\r\n");
        }
        1
    }
}
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(72) }
}

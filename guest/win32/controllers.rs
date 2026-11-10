//! Every game controller a session's input methods read, for the 32-bit
//! Windows adapters: XInput (`xinput.rs`) and DirectInput (`dinput.rs`),
//! merged per player by [`pad::Inputs`] (`ARCADE_PLAYERS`, `ARCADE_INPUTS`
//! from settings.cfg). Water adds Raw Input mice itself.
//!
//! No `std` use; the including module provides `pad`, `xinput` and `dinput`
//! as siblings.
use super::pad::{self, Pad};
use core::ptr;

#[cfg_attr(
    target_arch = "x86",
    link(
        name = "kernel32",
        kind = "raw-dylib",
        import_name_type = "undecorated"
    )
)]
#[cfg_attr(not(target_arch = "x86"), link(name = "kernel32", kind = "raw-dylib"))]
unsafe extern "system" {
    #[link_name = "GetEnvironmentVariableA"]
    fn controllers_get_env(name: *const u8, value: *mut u8, size: u32) -> u32;
    #[link_name = "CreateFileW"]
    fn controllers_open(
        path: *const u16,
        access: u32,
        share: u32,
        security: usize,
        creation: u32,
        flags: u32,
        template: usize,
    ) -> usize;
    #[link_name = "ReadFile"]
    fn controllers_read(
        file: usize,
        bytes: *mut u8,
        size: u32,
        read: *mut u32,
        overlapped: usize,
    ) -> i32;
    #[link_name = "SetFilePointer"]
    fn controllers_seek(file: usize, offset: i32, high: usize, method: u32) -> u32;
    #[link_name = "GetTickCount"]
    fn controllers_ticks() -> u32;
}

static mut INPUTS: Option<pad::Inputs> = None;

/// An environment variable's bytes (at most 63), if set.
fn env<'a>(name: &[u8], buffer: &'a mut [u8; 64]) -> Option<&'a [u8]> {
    let n = unsafe { controllers_get_env(name.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
    (n > 0 && (n as usize) < buffer.len()).then(|| &buffer[..n as usize])
}

/// Who plays with which device (settings.cfg `players`, `p1_input`,
/// `p2_input`), read once.
pub fn inputs() -> pad::Inputs {
    // Each adapter polls from a single game/message thread.
    let cached = unsafe { &mut *ptr::addr_of_mut!(INPUTS) };
    *cached.get_or_insert_with(|| {
        let (mut players, mut inputs) = ([0u8; 64], [0u8; 64]);
        pad::Inputs::parse(
            env(b"ARCADE_PLAYERS\0", &mut players),
            env(b"ARCADE_INPUTS\0", &mut inputs),
        )
    })
}

/// Android/Wine reads the same session snapshot as Linux. Only device reading
/// differs; each title keeps its existing controller behavior and bindings.
fn streamed() -> Option<pad::Snapshot> {
    struct Stream {
        file: usize,
        sequence: u32,
        changed: u32,
    }
    static mut STREAM: Stream = Stream {
        file: usize::MAX,
        sequence: 0,
        changed: 0,
    };
    // Like the native device readers, adapters poll this on one game thread.
    let stream = unsafe { &mut *ptr::addr_of_mut!(STREAM) };
    if stream.file == usize::MAX {
        let mut path = [0; 64];
        stream.file = if env(b"ARCADE_PAD_FILE\0", &mut path).is_some() {
            let mut wide = [0u16; 64];
            for (dest, src) in wide.iter_mut().zip(path) {
                *dest = u16::from(src);
            }
            let file = unsafe { controllers_open(wide.as_ptr(), 0x80000000, 7, 0, 3, 128, 0) };
            if file == usize::MAX { 0 } else { file }
        } else {
            0
        };
        stream.changed = unsafe { controllers_ticks() };
    }
    if stream.file == 0 {
        return None;
    }
    let mut bytes = [0; pad::SNAPSHOT_SIZE];
    let mut after = [0; 4];
    let mut count = 0;
    unsafe {
        if controllers_seek(stream.file, 0, 0, 0) == u32::MAX
            || controllers_read(
                stream.file,
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                &mut count,
                0,
            ) == 0
            || count != bytes.len() as u32
            || controllers_seek(stream.file, 4, 0, 0) == u32::MAX
            || controllers_read(stream.file, after.as_mut_ptr(), 4, &mut count, 0) == 0
            || count != 4
        {
            return None;
        }
    }
    let snapshot = pad::Snapshot::decode(&bytes, after)?;
    let now = unsafe { controllers_ticks() };
    if snapshot.sequence != stream.sequence {
        stream.sequence = snapshot.sequence;
        stream.changed = now;
    }
    (now.wrapping_sub(stream.changed) <= 1000).then_some(snapshot)
}

/// Each player's XInput and DirectInput controllers.
pub fn read_players(inputs: &pad::Inputs) -> [Pad; pad::MAX_PLAYERS] {
    let x = super::xinput::read_players(inputs);
    let d = super::dinput::read_players(inputs);
    let streamed = streamed().map(|s| s.pad).unwrap_or_default();
    [x[0].merge(d[0]).merge(streamed), x[1].merge(d[1])]
}

/// Player one's controllers (the single-seat racers).
pub fn read() -> Pad {
    read_players(&inputs())[0]
}

/// Controllers being read (XInput slots and DirectInput devices).
pub fn connected() -> u32 {
    super::xinput::connected()
        + super::dinput::connected()
        + u32::from(streamed().is_some_and(|s| s.connected))
}

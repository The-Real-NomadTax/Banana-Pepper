//! Bifröst ELF64 execution backed by Banana-Pepper's session view.

use crate::vfs::File;
use bifrost_runtime::{
    RuntimeProfile,
    core::ExecMode,
    process::{
        FileProvider, Io, LinuxServices, LinuxStartup, OpenFile, OpenOptions, RunOptions,
        StackAuxv, UnknownSyscalls,
    },
};
use std::io::{self, Write};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};

struct SessionFiles;

impl FileProvider for SessionFiles {
    fn open_file(&self, path: &[u8], options: OpenOptions) -> io::Result<Box<dyn OpenFile + '_>> {
        let path = std::str::from_utf8(path).map_err(|_| io::ErrorKind::InvalidInput)?;
        let file = File::open(path, options)?;
        Ok(Box::new(file))
    }
}

pub(crate) fn run(image: &[u8], argv: &[String]) -> Result<u32, String> {
    let args = argv.iter().map(String::as_bytes).collect::<Vec<_>>();
    let mut random = [0; 16];
    // SAFETY: Windows fills exactly the writable length of this array.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            random.as_mut_ptr(),
            random.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(format!(
            "Cannot generate guest startup randomness ({status:#x})"
        ));
    }
    let startup = LinuxStartup {
        args: &args,
        environment: &[b"LANG=C.UTF-8"],
        auxv: StackAuxv {
            entries: &[(11, 1000), (12, 1000), (13, 1000), (14, 1000), (23, 0)],
            random: Some(random),
            executable: args.first().copied(),
        },
    };
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let services = LinuxServices::with_files(
        Io {
            input: &[],
            stdout: &mut stdout,
            stderr: &mut stderr,
        },
        &SessionFiles,
    )
    .with_unknown_syscalls(UnknownSyscalls::Enosys);
    // The session host enforces the wall-clock timeout and can cancel this worker.
    let options = RunOptions {
        execution: ExecMode::Interpreter,
        instruction_limit: u64::MAX,
    };
    let guest_status = RuntimeProfile::default()
        .prepare_linux_with_services(image, startup, services, options)
        .and_then(|mut process| process.run(&mut ()));
    stdout.flush().map_err(|error| error.to_string())?;
    stderr.flush().map_err(|error| error.to_string())?;
    guest_status.map_err(|error| error.to_string())
}

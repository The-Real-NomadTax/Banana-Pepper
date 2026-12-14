//! Runs supported Linux programs in a dedicated worker on Windows.
//!
//! - `bifrost-linux-x86`: ELF32 programs through Bifröst's 32-bit Windows host adapter,
//!   with its Linux dynamic linker, builtins, and optional preload adapter ([`extension`]).
//! - `bifrost-linux-x64`: static x86-64 ELF programs interpreted by Bifröst.
//!
//! Each missing capability is reported, never silently skipped. This is a
//! compatibility runtime, not a security sandbox for untrusted executables.
use banana_api::{Availability, BackendKind, ExecutionBackend};

pub mod vfs;
pub use bifrost_linux_i386::extension;

#[cfg(all(windows, target_arch = "x86"))]
pub mod native_elf32;

#[cfg(all(windows, target_pointer_width = "64"))]
mod bifrost;

pub fn run_elf64(image: &[u8], argv: &[String]) -> Result<u32, String> {
    #[cfg(all(windows, target_pointer_width = "64"))]
    return bifrost::run(image, argv);
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    {
        let _ = (image, argv);
        Err("The Bifröst ELF64 worker requires a 64-bit Windows host".into())
    }
}

/// Where a plan places the optional ELF32 preload adapter in the view.
/// The guest path stays stable across releases.
pub const ADAPTER: &str = ".banana/water-adapter.dll";

/// Bifröst workers as a registered execution backend.
pub struct Bifrost;
pub static BACKEND: Bifrost = Bifrost;

impl ExecutionBackend for Bifrost {
    fn kind(&self) -> BackendKind {
        BackendKind::Water
    }
    fn name(&self) -> &'static str {
        "Bifröst (Linux to Windows)"
    }
    fn formats(&self) -> &'static [&'static str] {
        &["ELF"]
    }
    fn availability(&self) -> Availability {
        if cfg!(windows) {
            Availability::Available
        } else {
            Availability::Unsupported
        }
    }
    fn check(&self, p: &banana_api::LaunchPlan) -> Result<(), banana_api::CapabilityError> {
        banana_api::check_host(self, p)?;
        let supported = if p.binary.bits == 32 {
            &["elf32-fixed-imports"][..]
        } else {
            &[][..]
        };
        let mut missing = p
            .requirements
            .iter()
            .filter(|r| !supported.contains(&r.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if p.binary.bits == 64 {
            #[cfg(not(all(windows, target_pointer_width = "64")))]
            missing.push("The Bifröst ELF64 worker requires a 64-bit Windows host".into());
            #[cfg(all(windows, target_pointer_width = "64"))]
            if let Some(bytes) = p.generated.get(&p.executable) {
                if let Err(error) = bifrost_runtime::process::inspect(bytes) {
                    missing.push(error.to_string());
                }
            } else if p.binary.interpreter.is_some() || !p.binary.libraries.is_empty() {
                missing.push(
                    "ELF64 dynamic linking and TLS are not implemented".into(),
                );
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(banana_api::CapabilityError {
                backend: self.name().into(),
                missing,
            })
        }
    }
    fn launch(
        &self,
        s: banana_api::PreparedSession,
    ) -> Result<Box<dyn banana_api::SessionHandle>, String> {
        self.check(&s.plan).map_err(|e| e.to_string())?;
        let name = if s.plan.binary.bits == 32 {
            "bifrost-linux-x86.exe"
        } else {
            "bifrost-linux-x64.exe"
        };
        let worker = s.resources.join("helpers").join(name);
        if !worker.is_file() {
            return Err(format!(
                "Missing Linux worker {}; rebuild with just build",
                worker.display()
            ));
        }
        let mut c = std::process::Command::new(worker);
        c.arg("--image")
            .arg(&s.plan.executable)
            .arg("--state")
            .arg(&s.state);
        if s.plan.binary.bits == 32 && s.plan.adapters.iter().any(|a| a.destination == ADAPTER) {
            // An optional preload adapter. Windows loads DLLs from files:
            // stage it (our own build artifact, not game content) in the
            // session state.
            let adapter = s.state.join("water-adapter.dll");
            let bytes = s
                .view
                .read(ADAPTER, 64 * 1024 * 1024)
                    .map_err(|e| format!("Missing ELF32 preload adapter: {e}"))?;
            std::fs::write(&adapter, bytes).map_err(|e| e.to_string())?;
            c.arg("--adapter").arg(adapter);
        }
        for name in [
            "ARCADE_NATIVE_PROBE",
            "ARCADE_NATIVE_FIRE_PROBE",
            "ARCADE_NATIVE_CAPTURE_ALL",
            "ARCADE_NATIVE_TRACE",
        ] {
            c.env_remove(name);
        }
        c.envs(&s.plan.env).current_dir(&s.state);
        let log = std::fs::File::create(s.state.join("game.log")).map_err(|e| e.to_string())?;
        c.stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
        serve_and_spawn(&mut c, &s)
    }
}

/// Start the worker connected to the session view over private pipes.
#[cfg(windows)]
fn serve_and_spawn(
    c: &mut std::process::Command,
    s: &banana_api::PreparedSession,
) -> Result<Box<dyn banana_api::SessionHandle>, String> {
    let pipes = banana_api::process::ViewPipes::new().map_err(|e| e.to_string())?;
    c.arg("--view").arg(pipes.child_spec());
    c.arg("--").args(&s.plan.args);
    pipes
        .spawn(s.view.clone(), || {
            banana_api::process::ProcessSession::spawn(c, s.plan.timeout_ms)
        })
        .map_err(|e| e.to_string())?
}
#[cfg(not(windows))]
fn serve_and_spawn(
    _: &mut std::process::Command,
    _: &banana_api::PreparedSession,
) -> Result<Box<dyn banana_api::SessionHandle>, String> {
    Err("The Bifröst Linux workers run on Windows hosts".into())
}

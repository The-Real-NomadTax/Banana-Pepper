//! Per-user library downloads for native Linux sessions.
use super::{PHYSX, THEORA, has_elf32, legacy_directory, lock_cache, with_legacy_cache};
use crate::process::checked;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const ARCH_PACKAGES: [(&str, &str); 4] = [
    ("lib32-glu", "libGLU.so.1"),
    ("lib32-freeglut", "libglut.so.3"),
    ("lib32-libogg", "libogg.so.0"),
    ("lib32-libpulse", "libpulse-simple.so.0"),
];
const ARCH_PACKAGE_LIMIT: u64 = 256 * 1024 * 1024;
const SYSTEM_LIB32: &str = "/usr/lib32";

#[derive(Clone, Copy)]
pub enum Download {
    Theora,
    PhysX,
    ArchLibraries,
}

impl Download {
    pub fn available(self) -> bool {
        match self {
            Self::Theora | Self::PhysX => cfg!(target_arch = "x86_64"),
            Self::ArchLibraries => {
                cfg!(target_arch = "x86_64") && Path::new("/usr/bin/pacman").is_file()
            }
        }
    }

    pub fn ready(self, data: &Path) -> bool {
        let legacy = legacy_directory(data);
        match self {
            Self::Theora => has_elf32(&legacy.join(THEORA)),
            Self::PhysX => PHYSX.iter().all(|name| has_elf32(&legacy.join(name))),
            Self::ArchLibraries => {
                let local = data
                    .join("dependencies")
                    .join(banana_api::LINUX_X86_LIBRARIES);
                arch_libraries_present(Path::new(SYSTEM_LIB32), &local)
            }
        }
    }

    pub fn stage(self, data: &Path) -> Result<(), String> {
        if !self.available() {
            return Err("This download is unavailable on this Linux host".into());
        }
        match self {
            Self::Theora => with_legacy_cache(data, super::setup_theora),
            Self::PhysX => with_legacy_cache(data, super::setup_physx),
            Self::ArchLibraries => setup_arch(data),
        }
    }
}

fn arch_libraries_present(system: &Path, local: &Path) -> bool {
    ARCH_PACKAGES
        .iter()
        .all(|(_, file)| system.join(file).is_file() || local.join(file).is_file())
}

fn setup_arch(data: &Path) -> Result<(), String> {
    if !Path::new(SYSTEM_LIB32).join("ld-linux.so.2").is_file() {
        return Err("The host needs its 32-bit Linux loader (Arch package lib32-glibc)".into());
    }
    let dependencies = data.join("dependencies");
    let cache = dependencies.join("linux-x86-packages");
    let _lock = lock_cache(&cache)?;
    if Download::ArchLibraries.ready(data) {
        return Ok(());
    }

    let packages = checked(
        Command::new("/usr/bin/pacman")
            .args(["-Sp", "--print-format", "%n\t%f\t%l\t%h"])
            .args(ARCH_PACKAGES.iter().map(|(package, _)| package)),
    )
    .map_err(|error| format!("Could not resolve Arch libraries. Check the multilib repository and package databases. {error}"))?;
    let listing = String::from_utf8(packages.stdout).map_err(|error| error.to_string())?;
    let staging = cache.join("staging");
    remove_staging(&staging)?;
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = (|| {
        stage_arch_packages(&listing, &cache, &staging)?;
        let prepared = staging.join("usr/lib32");
        if !arch_libraries_present(Path::new(SYSTEM_LIB32), &prepared) {
            return Err("The Arch packages did not provide all required 32-bit libraries".into());
        }
        fs::rename(prepared, dependencies.join(banana_api::LINUX_X86_LIBRARIES))
            .map_err(|error| error.to_string())
    })();
    let _ = remove_staging(&staging);
    result
}

fn remove_staging(path: &Path) -> Result<(), String> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn stage_arch_packages(listing: &str, cache: &Path, staging: &Path) -> Result<(), String> {
    for line in listing.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, filename, url, sha256] = fields.as_slice() else {
            return Err("Unexpected package information from Pacman".into());
        };
        // The session uses the host's ELF loader and its matching libc.
        if !name.starts_with("lib32-") || *name == "lib32-glibc" {
            continue;
        }
        if Path::new(filename)
            .file_name()
            .and_then(|name| name.to_str())
            != Some(filename)
            || !filename.contains(".pkg.tar.")
        {
            return Err(format!("Invalid Arch package filename {filename}"));
        }
        let archive = arch_package(cache, filename, url, sha256)?;
        checked(
            Command::new("bsdtar")
                .arg("-xf")
                .arg(archive)
                .args([
                    "--no-same-owner",
                    "--no-same-permissions",
                    "--include",
                    "usr/lib32/*.so*",
                ])
                .arg("-C")
                .arg(staging),
        )?;
    }
    Ok(())
}

fn arch_package(cache: &Path, filename: &str, url: &str, sha256: &str) -> Result<PathBuf, String> {
    let archive = cache.join(filename);
    if let Some(path) = url.strip_prefix("file://") {
        // Pacman can resolve an archive already in the host's package cache.
        // Verify an owned copy before opening it so it stays stable while read.
        let source = Path::new(path);
        if !source.is_absolute() || source.file_name() != archive.file_name() {
            return Err(format!("Invalid cached package location for {filename}"));
        }
        let input = fs::File::open(source).map_err(|error| error.to_string())?;
        use std::io::Read;
        let mut bytes = Vec::new();
        input
            .take(ARCH_PACKAGE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > ARCH_PACKAGE_LIMIT || super::sha256(&bytes) != sha256 {
            return Err(format!(
                "Arch package checksum or size mismatch for {filename}"
            ));
        }
        fs::write(&archive, bytes).map_err(|error| error.to_string())?;
    } else {
        super::download(url, sha256, &archive, ARCH_PACKAGE_LIMIT)
            .map_err(|error| format!("Could not download {filename}: {error}"))?;
    }
    Ok(archive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_verified_arch_libraries_with_soname_links_and_subdirectories() {
        if Command::new("bsdtar").arg("--version").output().is_err() {
            return;
        }
        let workspace = tempfile::tempdir().unwrap();
        let source = workspace.path().join("source");
        let cache = workspace.path().join("cache");
        let staging = workspace.path().join("staging");
        let libraries = source.join("usr/lib32");
        fs::create_dir_all(libraries.join("pulseaudio")).unwrap();
        fs::create_dir_all(source.join("usr/bin")).unwrap();
        fs::create_dir(&cache).unwrap();
        fs::create_dir(&staging).unwrap();
        fs::write(libraries.join("libpulse-simple.so.0.1"), b"runtime").unwrap();
        std::os::unix::fs::symlink(
            "libpulse-simple.so.0.1",
            libraries.join("libpulse-simple.so.0"),
        )
        .unwrap();
        fs::write(libraries.join("pulseaudio/libpulsecommon.so"), b"common").unwrap();
        fs::write(source.join("usr/bin/pulseaudio"), b"executable").unwrap();
        let filename = "lib32-libpulse-test.pkg.tar.zst";
        let package = workspace.path().join(filename);
        checked(
            Command::new("tar")
                .arg("-cf")
                .arg(&package)
                .arg("-C")
                .arg(&source)
                .arg("usr"),
        )
        .unwrap();
        let record = format!("lib32-libpulse\t{filename}\tfile://{}", package.display());
        assert!(stage_arch_packages(&format!("{record}\tbad"), &cache, &staging).is_err());
        assert!(!staging.join("usr").exists());

        let digest = super::super::sha256(&fs::read(&package).unwrap());
        stage_arch_packages(&format!("{record}\t{digest}"), &cache, &staging).unwrap();
        let installed = staging.join("usr/lib32");
        assert_eq!(
            fs::read(installed.join("libpulse-simple.so.0")).unwrap(),
            b"runtime"
        );
        assert_eq!(
            fs::read(installed.join("pulseaudio/libpulsecommon.so")).unwrap(),
            b"common"
        );
        assert!(!staging.join("usr/bin").exists());
    }
}

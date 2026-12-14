//! Connects Bifröst's Windows i386 host adapter to the served game view.

use crate::vfs::{self, File};
use bifrost_linux_i386::{Host, HostFile, NativeOptions, OpenOptions};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

struct SessionHost;

impl Host for SessionHost {
    fn open_file(&self, path: &str, options: OpenOptions) -> io::Result<Box<dyn HostFile>> {
        Ok(Box::new(File::open(path, options)?))
    }

    fn read_library(&self, path: &str, limit: u64) -> io::Result<Vec<u8>> {
        vfs::view()?.read_all(&vfs::resolve(path)?, limit)
    }

    fn remove_file(&self, path: &str) -> io::Result<()> {
        vfs::remove(path)
    }

    fn rename_file(&self, from: &str, to: &str) -> io::Result<()> {
        vfs::rename(from, to)
    }

    fn linux_errno(&self, error: &io::Error) -> i32 {
        vfs::errno(error)
    }

    fn capture_path(&self, state: &Path, name: &str) -> io::Result<PathBuf> {
        Ok(state.join(banana_content::path(name)?))
    }
}

impl Read for File {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        Self::read(self, output)
    }
}

impl Write for File {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Self::write(self, bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        // The view acknowledges each write before returning.
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        Self::seek(self, to)
    }
}

impl HostFile for File {
    fn position(&self) -> u64 {
        Self::position(self)
    }
}

pub fn run(
    image: &[u8],
    argv: Vec<String>,
    state: &Path,
    adapter: Option<&Path>,
    guest_root: String,
) -> Result<(), String> {
    let probe = std::env::var_os("ARCADE_NATIVE_PROBE").is_some();
    let options = NativeOptions {
        guest_root,
        library_paths: std::env::var("LD_LIBRARY_PATH")
            .unwrap_or_default()
            .split(':')
            .filter(|directory| !directory.is_empty())
            .map(str::to_owned)
            .collect(),
        trace_imports: std::env::var_os("ARCADE_NATIVE_TRACE").is_some(),
        software_gl: std::env::var("ARCADE_RENDERER").is_ok_and(|value| value == "software"),
        vsync: !std::env::var("ARCADE_VSYNC").is_ok_and(|value| value == "off"),
        audio: !probe && !std::env::var("ARCADE_AUDIO").is_ok_and(|value| value == "0"),
        capture_probe_frames: probe,
        capture_periodic_frames: std::env::var_os("ARCADE_NATIVE_CAPTURE_ALL").is_some(),
    };
    bifrost_linux_i386::launch(image, argv, state, adapter, Box::new(SessionHost), options)
}

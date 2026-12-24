//! Discs with files are mounted by the system's disk service, like the file manager does.
use std::collections::HashMap;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";

fn filesystem(device: &Path) -> zbus::Result<Proxy<'static>> {
    let name = device.file_name().unwrap_or_default().to_string_lossy();
    let path = format!("/org/freedesktop/UDisks2/block_devices/{name}");
    Proxy::new(&Connection::system()?, "org.freedesktop.UDisks2", path, FILESYSTEM)
}

fn mounted(files: &Proxy) -> zbus::Result<Option<PathBuf>> {
    let points: Vec<Vec<u8>> = files.get_property("MountPoints")?;
    Ok(points.into_iter().next().map(|mut bytes| {
        // They end with a zero.
        bytes.retain(|b| *b != 0);
        PathBuf::from(std::ffi::OsString::from_vec(bytes))
    }))
}

/// Where the disc's files are.
pub fn mount(device: &Path) -> zbus::Result<PathBuf> {
    let files = filesystem(device)?;
    match mounted(&files)? {
        Some(path) => Ok(path),
        None => files.call::<_, _, String>("Mount", &(HashMap::<&str, Value>::new(),)).map(PathBuf::from),
    }
}

/// Audio discs have nothing to unmount.
pub fn unmount(device: &Path) -> zbus::Result<()> {
    let files = filesystem(device)?;
    match mounted(&files) {
        Ok(Some(_)) => files.call("Unmount", &(HashMap::<&str, Value>::new(),)),
        _ => Ok(()),
    }
}

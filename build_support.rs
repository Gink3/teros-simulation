//! Build-time source identity; shared with boundary tests, never runs at CLI startup.
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

fn collect(
    root: &Path,
    directory: &str,
    extension: &str,
    files: &mut Vec<String>,
) -> io::Result<()> {
    reject_symlink(&root.join(directory))?;
    for entry in fs::read_dir(root.join(directory))? {
        let entry = entry?;
        let relative = format!(
            "{directory}/{}",
            entry.file_name().to_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Non-UTF8 source path")
            })?
        );
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Source symlinks are unsupported",
            ));
        }
        if kind.is_dir() {
            collect(root, &relative, extension, files)?;
        } else if entry.path().extension().and_then(|s| s.to_str()) == Some(extension) {
            files.push(relative);
        }
    }
    Ok(())
}

fn reject_symlink(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Source symlinks are unsupported",
        ));
    }
    Ok(())
}

/// Hash ordered relative paths and exact bytes, with length framing and a domain tag.
/// This identifies declared build inputs, not the linked executable or host libraries.
pub fn source_identity(root: &Path) -> io::Result<(String, usize)> {
    let mut files = ["Cargo.toml", "Cargo.lock", "build.rs", "build_support.rs"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    collect(root, "src", "rs", &mut files)?;
    collect(root, "data", "json", &mut files)?;
    files.sort();
    let mut hash = Sha256::new();
    hash.update(b"teros-simulation/source/v1\0");
    for file in &files {
        reject_symlink(&root.join(file))?;
        let bytes = fs::read(root.join(file))?;
        hash.update((file.len() as u64).to_le_bytes());
        hash.update(file.as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    Ok((format!("{:x}", hash.finalize()), files.len()))
}

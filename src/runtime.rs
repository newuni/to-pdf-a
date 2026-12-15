use std::{
    env,
    ffi::OsString,
    fmt::Write as _,
    fs::{self, File},
    io::{self, Cursor},
    path::{Path, PathBuf},
};

use directories::BaseDirs;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use zip::ZipArchive;

use crate::error::AppError;

include!(concat!(env!("OUT_DIR"), "/bundled_ghostscript.rs"));

const MAX_UNCOMPRESSED_SIZE: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub struct EmbeddedRuntime {
    pub program: PathBuf,
    pub environment: Vec<(OsString, OsString)>,
    _temporary: Option<TempDir>,
}

pub fn resolve() -> Result<Option<EmbeddedRuntime>, AppError> {
    let Some(bundle) = BUNDLED_GHOSTSCRIPT else {
        return Ok(None);
    };

    let digest = hex_digest(bundle);
    if let Some(cache) = cache_directory() {
        let parent = cache.join("ghostscript");
        if fs::create_dir_all(&parent).is_ok() {
            let target = parent.join(&digest);
            if is_ready(&target, &digest) {
                return runtime_from_root(target, None).map(Some);
            }

            if !target.exists() {
                let staging = tempfile::Builder::new()
                    .prefix(".extract-")
                    .tempdir_in(&parent)
                    .map_err(|source| AppError::RuntimeIo {
                        path: parent.clone(),
                        source,
                    })?;
                extract(bundle, staging.path())?;
                mark_ready(staging.path(), &digest)?;

                match fs::rename(staging.path(), &target) {
                    Ok(()) => return runtime_from_root(target, None).map(Some),
                    Err(_) if is_ready(&target, &digest) => {
                        return runtime_from_root(target, None).map(Some);
                    }
                    Err(_) => {
                        return runtime_from_root(staging.path().to_path_buf(), Some(staging))
                            .map(Some);
                    }
                }
            }
        }
    }

    let temporary = tempfile::tempdir().map_err(|source| AppError::RuntimeIo {
        path: env::temp_dir(),
        source,
    })?;
    extract(bundle, temporary.path())?;
    runtime_from_root(temporary.path().to_path_buf(), Some(temporary)).map(Some)
}

fn hex_digest(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    let mut result = String::with_capacity(hash.len() * 2);
    for byte in hash {
        write!(&mut result, "{byte:02x}").expect("writing to a String cannot fail");
    }
    result
}

fn cache_directory() -> Option<PathBuf> {
    env::var_os("PDF2PDFA_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| BaseDirs::new().map(|directories| directories.cache_dir().join("pdf2pdfa")))
}

fn is_ready(root: &Path, digest: &str) -> bool {
    let marker = fs::read_to_string(root.join(".ready"));
    marker.is_ok_and(|content| content.trim() == digest) && find_program(root).is_ok()
}

fn mark_ready(root: &Path, digest: &str) -> Result<(), AppError> {
    let path = root.join(".ready");
    fs::write(&path, format!("{digest}\n")).map_err(|source| AppError::RuntimeIo { path, source })
}

fn extract(bundle: &[u8], destination: &Path) -> Result<(), AppError> {
    let cursor = Cursor::new(bundle);
    let mut archive =
        ZipArchive::new(cursor).map_err(|error| AppError::RuntimeArchive(error.to_string()))?;
    let mut total_size = 0_u64;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| AppError::RuntimeArchive(error.to_string()))?;
        let name = entry
            .name()
            .map_err(|error| AppError::RuntimeArchive(error.to_string()))?
            .into_owned();
        total_size = total_size
            .checked_add(entry.size())
            .ok_or_else(|| AppError::RuntimeArchive("runtime size overflow".to_owned()))?;
        if total_size > MAX_UNCOMPRESSED_SIZE {
            return Err(AppError::RuntimeArchive(format!(
                "runtime expands beyond {} MiB",
                MAX_UNCOMPRESSED_SIZE / 1024 / 1024
            )));
        }

        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(AppError::RuntimeArchive(format!(
                "symbolic links are not allowed: {name}"
            )));
        }

        let relative = entry
            .enclosed_name()
            .ok_or_else(|| AppError::RuntimeArchive(format!("unsafe archive path: {name}")))?;
        let output = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output).map_err(|source| AppError::RuntimeIo {
                path: output,
                source,
            })?;
            continue;
        }

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|source| AppError::RuntimeIo {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let mut file = File::create(&output).map_err(|source| AppError::RuntimeIo {
            path: output.clone(),
            source,
        })?;
        io::copy(&mut entry, &mut file).map_err(|source| AppError::RuntimeIo {
            path: output.clone(),
            source,
        })?;

        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&output, fs::Permissions::from_mode(mode & 0o777)).map_err(
                |source| AppError::RuntimeIo {
                    path: output.clone(),
                    source,
                },
            )?;
        }
    }

    Ok(())
}

fn runtime_from_root(
    root: PathBuf,
    temporary: Option<TempDir>,
) -> Result<EmbeddedRuntime, AppError> {
    let program = find_program(&root)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).map_err(|source| {
            AppError::RuntimeIo {
                path: program.clone(),
                source,
            }
        })?;
    }

    let search_paths = ghostscript_search_paths(&root);
    let mut environment = Vec::new();
    if !search_paths.is_empty() {
        let joined = env::join_paths(search_paths).map_err(|error| {
            AppError::RuntimeArchive(format!("invalid Ghostscript resource path: {error}"))
        })?;
        environment.push((OsString::from("GS_LIB"), joined));
    }

    Ok(EmbeddedRuntime {
        program,
        environment,
        _temporary: temporary,
    })
}

fn find_program(root: &Path) -> Result<PathBuf, AppError> {
    let names: &[&str] = if cfg!(windows) {
        &["gswin64c.exe", "gswin32c.exe", "gs.exe"]
    } else {
        &["gs"]
    };
    for name in names {
        let candidate = root.join("bin").join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(AppError::RuntimeArchive(
        "archive has no Ghostscript command in bin/".to_owned(),
    ))
}

fn ghostscript_search_paths(root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![root.to_path_buf()];
    let share = root.join("share").join("ghostscript");
    if share.is_dir() {
        roots.push(share.clone());
        if let Ok(entries) = fs::read_dir(&share) {
            roots.extend(
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir()),
            );
        }
    }

    let suffixes = [
        "Resource/Init",
        "lib",
        "Resource/Font",
        "Resource/CMap",
        "Resource/CIDFont",
        "fonts",
        "iccprofiles",
    ];
    let mut paths = Vec::new();
    for base in roots {
        for suffix in suffixes {
            let path = base.join(suffix);
            if path.is_dir() && !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;
    use zip::{ZipWriter, write::SimpleFileOptions};

    #[test]
    fn bundle_digest_is_stable() {
        assert_eq!(
            hex_digest(b"pdf2pdfa"),
            "7b5d90216b5914f1c93e52034b702fab2ca8a1d1e4d688bdade076ee854510d0"
        );
    }

    #[test]
    fn extraction_rejects_parent_directory_entries() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("../outside", SimpleFileOptions::default())
            .expect("start unsafe entry");
        writer.write_all(b"escape").expect("write unsafe entry");
        let bundle = writer.finish().expect("finish archive").into_inner();
        let destination = tempfile::tempdir().expect("temporary directory");

        let error = extract(&bundle, destination.path()).expect_err("entry must be rejected");

        assert!(error.to_string().contains("unsafe archive path"));
    }

    #[test]
    fn extraction_rejects_symbolic_links() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .add_symlink("bin/gs", "../../outside", SimpleFileOptions::default())
            .expect("add symbolic link");
        let bundle = writer.finish().expect("finish archive").into_inner();
        let destination = tempfile::tempdir().expect("temporary directory");

        let error = extract(&bundle, destination.path()).expect_err("link must be rejected");

        assert!(error.to_string().contains("symbolic links are not allowed"));
    }
}

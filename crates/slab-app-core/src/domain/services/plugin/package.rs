use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Url;
use slab_utils::path::ensure_within_root_or_nearest;
use uuid::Uuid;
use zip::ZipArchive;

use crate::error::AppCoreError;

/// Largest package accepted from a URL; the same limit the import endpoint names.
const MAX_PACKAGE_BYTES: usize = 1024 * 1024 * 1024;

/// Long enough for a large pack on a slow link, short enough to bound a stalled one.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// Downloads a plugin package from an absolute http(s) URL.
///
/// Anything else — a `file://` URL, a local or UNC path — is refused: it would
/// let whoever reaches the install endpoint read files on the server or point
/// it at arbitrary hosts. The body is streamed and cut off at the limit rather
/// than read whole and measured afterwards.
pub(super) async fn load_package_bytes(source: &str) -> Result<Vec<u8>, AppCoreError> {
    load_package_bytes_limited(source, MAX_PACKAGE_BYTES).await
}

pub(super) async fn load_package_bytes_limited(
    source: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, AppCoreError> {
    let url = Url::parse(source)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .ok_or_else(|| {
            AppCoreError::BadRequest(format!(
                "plugin packageUrl must be an absolute http(s) URL, got '{source}'"
            ))
        })?;
    let client = reqwest::Client::builder().timeout(DOWNLOAD_TIMEOUT).build().map_err(|error| {
        AppCoreError::Internal(format!("failed to build the plugin package HTTP client: {error}"))
    })?;
    let mut response = client.get(url).send().await.map_err(|error| {
        AppCoreError::Internal(format!("failed to download plugin package: {error}"))
    })?;
    let status = response.status();
    if !status.is_success() {
        return Err(AppCoreError::BadRequest(format!(
            "plugin package download failed with HTTP {status}"
        )));
    }
    let too_large =
        || AppCoreError::BadRequest(format!("plugin package exceeds the {max_bytes} byte limit"));

    if response.content_length().is_some_and(|length| length > max_bytes as u64) {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        AppCoreError::Internal(format!("failed to read downloaded plugin package bytes: {error}"))
    })? {
        if body.len() + chunk.len() > max_bytes {
            return Err(too_large());
        }
        body.try_reserve(chunk.len()).map_err(|error| {
            AppCoreError::Internal(format!("plugin package does not fit in memory: {error}"))
        })?;
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// How long `bun install` may take: it fetches the dependencies over the network.
const BUN_INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

/// Installs the production dependencies of a plugin that ships a NodePackage
/// language server.
///
/// Lifecycle scripts never run (`--ignore-scripts`): `package.json` comes from
/// the plugin pack, so `postinstall` and friends would be arbitrary code
/// executed outside the plugin sandbox with the user's privileges, whatever
/// the manifest declares.
pub(super) async fn run_bun_install(dir: &Path) {
    use tracing::{info, warn};

    let install = tokio::process::Command::new("bun")
        .arg("install")
        .arg("--production")
        .arg("--ignore-scripts")
        .current_dir(dir)
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(BUN_INSTALL_TIMEOUT, install).await {
        Ok(Ok(output)) if output.status.success() => {
            info!("bun install succeeded in {}", dir.display());
        }
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("bun install failed in {}: {stderr}", dir.display());
        }
        Ok(Err(error)) => {
            warn!("bun install could not be launched in {}: {error}", dir.display());
        }
        Err(_) => {
            warn!("bun install timed out in {} after {BUN_INSTALL_TIMEOUT:?}", dir.display());
        }
    }
}

pub(super) fn create_staging_dir(plugins_dir: &Path) -> Result<PathBuf, AppCoreError> {
    let path = plugins_dir.join(format!(".staging-{}", Uuid::new_v4()));
    fs::create_dir_all(&path).map_err(|error| {
        AppCoreError::Internal(format!(
            "failed to create plugin staging directory {}: {error}",
            path.display()
        ))
    })?;
    Ok(path)
}

pub(super) fn extract_plugin_pack_archive(bytes: &[u8], dest: &Path) -> Result<(), AppCoreError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| {
        AppCoreError::BadRequest(format!("failed to open .plugin.slab archive: {error}"))
    })?;

    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|error| {
            AppCoreError::BadRequest(format!(
                "failed to access .plugin.slab entry #{index}: {error}"
            ))
        })?;
        let Some(path) = file.enclosed_name().map(|value| value.to_path_buf()) else {
            continue;
        };
        let target = dest.join(path);
        if file.is_dir() {
            fs::create_dir_all(&target).map_err(|error| {
                AppCoreError::Internal(format!(
                    "failed to create plugin directory {}: {error}",
                    target.display()
                ))
            })?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                AppCoreError::Internal(format!(
                    "failed to create plugin parent directory {}: {error}",
                    parent.display()
                ))
            })?;
        }
        let mut output = fs::File::create(&target).map_err(|error| {
            AppCoreError::Internal(format!(
                "failed to create extracted plugin file {}: {error}",
                target.display()
            ))
        })?;
        std::io::copy(&mut file, &mut output).map_err(|error| {
            AppCoreError::Internal(format!(
                "failed to write extracted plugin file {}: {error}",
                target.display()
            ))
        })?;
    }

    Ok(())
}

pub(super) fn locate_plugin_root(staging_root: &Path) -> Result<PathBuf, AppCoreError> {
    if staging_root.join("plugin.json").is_file() {
        return Ok(staging_root.to_path_buf());
    }

    let mut manifests = Vec::new();
    collect_manifest_parents(staging_root, &mut manifests)?;
    manifests.sort();
    manifests.dedup();

    match manifests.as_slice() {
        [only] => Ok(only.clone()),
        [] => Err(AppCoreError::BadRequest("plugin pack does not contain plugin.json".to_owned())),
        _ => Err(AppCoreError::BadRequest(
            "plugin pack contains multiple plugin.json files".to_owned(),
        )),
    }
}

fn collect_manifest_parents(root: &Path, output: &mut Vec<PathBuf>) -> Result<(), AppCoreError> {
    for entry in fs::read_dir(root).map_err(|error| {
        AppCoreError::Internal(format!(
            "failed to scan extracted plugin directory {}: {error}",
            root.display()
        ))
    })? {
        let entry = entry.map_err(|error| {
            AppCoreError::Internal(format!("failed to read extracted plugin entry: {error}"))
        })?;
        let path = entry.path();
        if path.is_dir() {
            if path.join("plugin.json").is_file() {
                output.push(path.clone());
            }
            collect_manifest_parents(&path, output)?;
        }
    }
    Ok(())
}

pub(super) fn move_directory(from: &Path, to: &Path) -> Result<(), AppCoreError> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            AppCoreError::Internal(format!(
                "failed to create plugin destination {}: {error}",
                parent.display()
            ))
        })?;
    }
    fs::rename(from, to).map_err(|error| {
        AppCoreError::Internal(format!(
            "failed to move plugin directory from {} to {}: {error}",
            from.display(),
            to.display()
        ))
    })
}

pub(super) fn safe_remove_dir(path: &Path) -> Result<(), AppCoreError> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|error| {
            AppCoreError::Internal(format!(
                "failed to remove plugin directory {}: {error}",
                path.display()
            ))
        })?;
    }
    Ok(())
}

pub(super) fn ensure_path_within(path: &Path, root: &Path) -> Result<(), AppCoreError> {
    ensure_within_root_or_nearest(root, path).map(|_| ()).map_err(|error| match error {
        slab_utils::path::EnsureWithinRootError::RootCanonicalize { path, source } => {
            AppCoreError::Internal(format!(
                "failed to resolve plugins root {}: {source}",
                path.display()
            ))
        }
        slab_utils::path::EnsureWithinRootError::PathCanonicalize { path, source } => {
            AppCoreError::Internal(format!(
                "failed to resolve plugin path {}: {source}",
                path.display()
            ))
        }
        slab_utils::path::EnsureWithinRootError::OutsideRoot { root, path } => {
            AppCoreError::BadRequest(format!(
                "plugin path {} escapes plugins root {}",
                path.display(),
                root.display()
            ))
        }
    })
}

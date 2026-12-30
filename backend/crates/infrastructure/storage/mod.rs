//! Storage worker: manages uploaded files and images on the company server
//! upload directory (`[storage] upload_dir`).
//!
//! Client portal documents live under `<upload_dir>/portal/<client_id>/`.

use std::path::PathBuf;

/// Directory that holds one portal client's uploaded documents and images.
pub fn portal_client_dir(upload_dir: &str, client_id: &str) -> PathBuf {
    PathBuf::from(upload_dir).join("portal").join(client_id)
}

/// Creates the client's upload directory when it does not exist yet.
pub async fn prepare_portal_client_dir(upload_dir: &str, client_id: &str) -> std::io::Result<PathBuf> {
    let dir = portal_client_dir(upload_dir, client_id);
    tokio::fs::create_dir_all(&dir).await?;
    Ok(dir)
}

/// Writes an uploaded file into the client's directory and returns its path.
pub async fn save_portal_file(
    dir: &std::path::Path,
    disk_name: &str,
    bytes: &[u8],
) -> std::io::Result<PathBuf> {
    let disk_path = dir.join(disk_name);
    tokio::fs::write(&disk_path, bytes).await?;
    Ok(disk_path)
}

/// Moves a stored upload to the file name recorded in its storage key.
pub async fn rename_portal_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    tokio::fs::rename(from, to).await
}

/// Reads a stored portal document or image. The file name is the last segment
/// of the storage key, or the original file name when the key has no segment.
pub async fn read_portal_file(
    upload_dir: &str,
    client_id: &str,
    storage_key: &str,
    file_name: &str,
) -> std::io::Result<Vec<u8>> {
    let disk_name = storage_key.rsplit('/').next().unwrap_or(file_name);
    let path = portal_client_dir(upload_dir, client_id).join(disk_name);
    tokio::fs::read(&path).await
}

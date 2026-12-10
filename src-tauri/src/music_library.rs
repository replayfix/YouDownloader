use base64::Engine;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(serde::Serialize, specta::Type)]
pub struct LocalSong {
    path: String,
    title: String,
    folder: String,
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "mp3" | "m4a" | "aac" | "ogg" | "opus" | "wav" | "flac"
            )
        })
}

#[tauri::command]
#[specta::specta]
pub async fn list_local_music(app: AppHandle) -> Result<Vec<LocalSong>, String> {
    let settings = crate::ytdlp::settings::get_settings(&app).map_err(|error| error.to_string())?;
    let root = PathBuf::from(settings.download_path);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let mut pending = vec![root.clone()];
    let mut songs = Vec::new();
    while let Some(folder) = pending.pop() {
        let mut entries = tokio::fs::read_dir(&folder)
            .await
            .map_err(|error| error.to_string())?;
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|error| error.to_string())?
        {
            let kind = entry.file_type().await.map_err(|error| error.to_string())?;
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && is_audio(&path) {
                app.asset_protocol_scope()
                    .allow_file(&path)
                    .map_err(|error| error.to_string())?;
                songs.push(LocalSong {
                    title: path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    folder: folder
                        .strip_prefix(&root)
                        .unwrap_or(&folder)
                        .to_string_lossy()
                        .into_owned(),
                    path: path.to_string_lossy().into_owned(),
                });
            }
        }
    }
    songs.sort_by_key(|song| song.title.to_lowercase());
    Ok(songs)
}

#[tauri::command]
#[specta::specta]
pub async fn local_music_cover(app: AppHandle, path: String) -> Result<Option<String>, String> {
    let settings = crate::ytdlp::settings::get_settings(&app).map_err(|error| error.to_string())?;
    let root = PathBuf::from(settings.download_path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let path = PathBuf::from(path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !path.starts_with(root) || !is_audio(&path) || !path.is_file() {
        return Err("La canción debe estar en la carpeta de descargas.".into());
    }
    let Some(ffmpeg) = crate::ytdlp::binary::resolve_ffmpeg_path_with_app(&app).await else {
        return Ok(None);
    };
    let binary = PathBuf::from(ffmpeg).join(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });
    let mut command = tokio::process::Command::new(binary);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let output = command
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-vf",
            "scale=300:300:force_original_aspect_ratio=decrease",
            "-f",
            "image2pipe",
            "-c:v",
            "mjpeg",
            "pipe:1",
        ])
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(std::time::Duration::from_secs(10), output)
        .await
        .map_err(|_| "La portada tardó demasiado.".to_string())?
        .map_err(|error| error.to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(output.stdout)
    )))
}

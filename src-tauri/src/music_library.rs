use base64::Engine;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Manager};

#[derive(serde::Serialize, specta::Type)]
pub struct LocalSong {
    path: String,
    title: String,
    artist: String,
    album: String,
    folder: String,
}

#[derive(Clone, Default)]
struct MusicTags {
    title: String,
    artist: String,
    album: String,
}

type TagCache = HashMap<PathBuf, (u64, Option<std::time::SystemTime>, MusicTags)>;
static MUSIC_TAGS: LazyLock<Mutex<TagCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

async fn read_music_tags(path: &Path, ffprobe: Option<&Path>) -> MusicTags {
    let Some(ffprobe) = ffprobe else {
        return MusicTags::default();
    };
    let Ok(metadata) = tokio::fs::metadata(path).await else {
        return MusicTags::default();
    };
    let modified = metadata.modified().ok();
    if let Ok(cache) = MUSIC_TAGS.lock() {
        if let Some((size, date, tags)) = cache.get(path) {
            if *size == metadata.len() && *date == modified {
                return tags.clone();
            }
        }
    }
    let mut command = tokio::process::Command::new(ffprobe);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let output = command
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags=title,artist,album",
            "-of",
            "json",
        ])
        .arg(path)
        .kill_on_drop(true)
        .output();
    let Ok(Ok(output)) = tokio::time::timeout(std::time::Duration::from_secs(5), output).await
    else {
        return MusicTags::default();
    };
    if !output.status.success() {
        return MusicTags::default();
    }
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return MusicTags::default();
    };
    let mut tags = MusicTags::default();
    if let Some(values) = data
        .pointer("/format/tags")
        .and_then(serde_json::Value::as_object)
    {
        for (key, value) in values {
            let value = value.as_str().unwrap_or_default().trim().to_owned();
            match key.to_ascii_lowercase().as_str() {
                "title" => tags.title = value,
                "artist" => tags.artist = value,
                "album" => tags.album = value,
                _ => {}
            }
        }
    }
    if let Ok(mut cache) = MUSIC_TAGS.lock() {
        cache.insert(path.to_owned(), (metadata.len(), modified, tags.clone()));
    }
    tags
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
    let ffprobe = crate::ytdlp::binary::resolve_ffmpeg_path_with_app(&app)
        .await
        .map(|folder| {
            PathBuf::from(folder).join(if cfg!(windows) {
                "ffprobe.exe"
            } else {
                "ffprobe"
            })
        });
    let ffprobe = ffprobe.filter(|path| path.is_file());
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
                let tags = read_music_tags(&path, ffprobe.as_deref()).await;
                app.asset_protocol_scope()
                    .allow_file(&path)
                    .map_err(|error| error.to_string())?;
                songs.push(LocalSong {
                    title: if tags.title.is_empty() {
                        path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    } else {
                        tags.title
                    },
                    artist: tags.artist,
                    album: tags.album,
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

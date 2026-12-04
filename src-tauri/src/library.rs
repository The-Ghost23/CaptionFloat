use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::Manager;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    name: String,
    path: PathBuf,
    pair: String,
    saved_at: u64,
    captions: serde_json::Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    id: String,
    name: String,
    pair: String,
    missing: bool,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum OpenedVideo {
    Missing,
    Opened {
        name: String,
        path: String,
        pair: String,
        captions: serde_json::Value,
    },
}

pub fn directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join("video-library"))
        .map_err(|error| error.to_string())
}

fn fingerprint(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn entry_path(directory: &Path, id: &str) -> Result<PathBuf, String> {
    let Some((hash, pair)) = id.split_once('_') else {
        return Err("Invalid saved-video ID.".into());
    };
    if hash.len() != 64
        || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !crate::languages::supports_pair(pair)
    {
        return Err("Invalid saved-video ID.".into());
    }
    Ok(directory.join(format!("{id}.json")))
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn write_entry(directory: &Path, entry: &Entry) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut temporary, entry).map_err(|error| error.to_string())?;
    temporary
        .flush()
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    temporary
        .persist(entry_path(directory, &entry.id)?)
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn read_entry(directory: &Path, id: &str) -> Result<Entry, String> {
    let file = File::open(entry_path(directory, id)?).map_err(|error| error.to_string())?;
    serde_json::from_reader(file).map_err(|error| error.to_string())
}

pub fn save(directory: &Path, path: PathBuf, pair: String, captions: &str) -> Result<(), String> {
    let id = format!("{}_{pair}", fingerprint(&path)?);
    let captions: serde_json::Value =
        serde_json::from_str(captions).map_err(|error| error.to_string())?;
    if !captions.as_array().is_some_and(|cues| !cues.is_empty()) {
        return Err("There are no captions to save.".into());
    }
    write_entry(
        directory,
        &Entry {
            id,
            name: name(&path),
            path,
            pair,
            saved_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            captions,
        },
    )
}

fn list(directory: &Path) -> Result<Vec<Summary>, String> {
    let files = match fs::read_dir(directory) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut entries: Vec<Entry> = files
        .filter_map(Result::ok)
        .map(|file| file.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .filter_map(|path| serde_json::from_reader(File::open(path).ok()?).ok())
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.saved_at));
    Ok(entries
        .into_iter()
        .map(|entry| Summary {
            id: entry.id,
            name: entry.name,
            pair: entry.pair,
            missing: !entry.path.is_file(),
        })
        .collect())
}

fn locate(directory: &Path, mut entry: Entry, replacement: PathBuf) -> Result<Entry, String> {
    let expected = entry.id.split_once('_').ok_or("Invalid saved-video ID.")?.0;
    if fingerprint(&replacement)? != expected {
        return Err(
            "This is a different video. Choose the original file or an unchanged copy.".into(),
        );
    }
    if entry.path != replacement {
        entry.name = name(&replacement);
        entry.path = replacement;
        write_entry(directory, &entry)?;
    }
    Ok(entry)
}

#[tauri::command]
pub async fn list_saved_videos(app: tauri::AppHandle) -> Result<Vec<Summary>, String> {
    let directory = directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || list(&directory))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_saved_video(
    app: tauri::AppHandle,
    id: String,
    relink: bool,
) -> Result<Option<OpenedVideo>, String> {
    let directory = directory(&app)?;
    let entry = read_entry(&directory, &id)?;
    let replacement = if relink {
        let Some(path) = crate::video::pick_video().await? else {
            return Ok(None);
        };
        path
    } else if !entry.path.is_file() {
        return Ok(Some(OpenedVideo::Missing));
    } else {
        entry.path.clone()
    };
    let entry =
        tauri::async_runtime::spawn_blocking(move || locate(&directory, entry, replacement))
            .await
            .map_err(|error| error.to_string())??;
    let path = crate::video::select_path(&app, entry.path)?;
    Ok(Some(OpenedVideo::Opened {
        name: entry.name,
        path: path.1,
        pair: entry.pair,
        captions: entry.captions,
    }))
}

fn delete_entry(directory: &Path, id: &str) -> Result<(), String> {
    match fs::remove_file(entry_path(directory, id)?) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub fn delete_saved_video(app: tauri::AppHandle, id: String) -> Result<(), String> {
    delete_entry(&directory(&app)?, &id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_saved_captions_preserves_the_original_and_other_pairs() {
        let sandbox = tempfile::tempdir().unwrap();
        let directory = sandbox.path().join("library");
        let original = sandbox.path().join("original.mp4");
        fs::write(&original, "original video").unwrap();
        let captions = r#"[{"start":1.0,"end":2.0,"text":"Caption"}]"#;
        for pair in ["es-en", "en-ar"] {
            save(&directory, original.clone(), pair.into(), captions).unwrap();
        }
        let id = list(&directory)
            .unwrap()
            .into_iter()
            .find(|entry| entry.pair == "es-en")
            .unwrap()
            .id;
        delete_entry(&directory, &id).unwrap();
        delete_entry(&directory, &id).unwrap();
        assert!(delete_entry(&directory, "../original.mp4").is_err());
        assert_eq!(fs::read_to_string(original).unwrap(), "original video");
        let remaining = list(&directory).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].pair, "en-ar");
    }

    #[test]
    fn saved_captions_reopen_and_follow_only_the_original_file() {
        let sandbox = tempfile::tempdir().unwrap();
        let directory = sandbox.path().join("library");
        let original = sandbox.path().join("original.mp4");
        fs::write(&original, "original video bytes").unwrap();
        let captions = r#"[{"start":1.0,"end":2.0,"text":"Saved caption"}]"#;
        save(&directory, original.clone(), "es-en".into(), captions).unwrap();

        let entries = list(&directory).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].missing);
        let id = &entries[0].id;
        let reopened = read_entry(&directory, id).unwrap();
        assert_eq!(reopened.captions[0]["text"], "Saved caption");

        let moved = sandbox.path().join("renamed.mp4");
        fs::rename(&original, &moved).unwrap();
        assert!(list(&directory).unwrap()[0].missing);

        let unrelated = sandbox.path().join("different.mp4");
        fs::write(&unrelated, "different video bytes").unwrap();
        assert!(locate(&directory, reopened, unrelated).is_err());
        assert!(list(&directory).unwrap()[0].missing);

        let restored = locate(
            &directory,
            read_entry(&directory, id).unwrap(),
            moved.clone(),
        )
        .unwrap();
        assert_eq!(restored.path, moved);
        assert_eq!(restored.captions[0]["start"], 1.0);
        let entries = list(&directory).unwrap();
        assert_eq!(entries[0].name, "renamed.mp4");
        assert!(!entries[0].missing);
    }
}

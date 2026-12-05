use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};
use tauri::{Manager, Url};

fn parse_link(link: &str) -> Result<Url, String> {
    let url =
        Url::parse(link.trim()).map_err(|_| "Enter a full video link starting with https://.")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Choose a public HTTP or HTTPS video link.".into());
    }
    Ok(url)
}

fn keep_download(downloads: &Path, source: &Path) -> Result<PathBuf, String> {
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Video");
    for index in 0..1000 {
        let name = if index == 0 {
            format!("{stem}.mp4")
        } else {
            format!("{stem} ({index}).mp4")
        };
        let destination = downloads.join(name);
        match fs::hard_link(source, &destination) {
            Ok(()) => return Ok(destination),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not save the video: {error}")),
        }
    }
    Err("Too many downloads have the same name.".into())
}

const MAX_BYTES: u64 = 1_000_000_000;
const MP4_FORMAT: &str = "bv[ext=mp4]+ba[ext=m4a]/b[ext=mp4]";

#[derive(serde::Serialize)]
pub struct Quality {
    id: String,
    label: String,
    bytes: Option<u64>,
    estimated: bool,
}

fn tools_dir() -> Result<PathBuf, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let parent = executable
        .parent()
        .ok_or("Could not locate CaptionFloat.")?;
    Ok(if parent.ends_with("Contents/MacOS") {
        parent.join("../Resources/tools")
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.local-demo/tools")
    })
}

fn downloader(tools: &Path) -> Result<Command, String> {
    let binary = tools.join("yt-dlp");
    if !binary.is_file() {
        return Err(
            "The downloader is missing. Reinstall CaptionFloat or run the development setup."
                .into(),
        );
    }
    let mut command = Command::new(binary);
    command.args([
        "--ignore-config",
        "--no-cache-dir",
        "--no-playlist",
        "--playlist-items",
        "1",
        "--socket-timeout",
        "12",
        "--retries",
        "1",
        "--extractor-retries",
        "1",
    ]);
    let node = tools.join("node");
    if node.is_file() {
        command
            .arg("--js-runtimes")
            .arg(format!("node:{}", node.display()));
    }
    Ok(command)
}

fn error_detail(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("ERROR:").map(str::trim))
        .unwrap_or("The source did not provide a downloadable video.")
        .to_owned()
}

fn valid_format(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

fn inspect(tools: &Path, link: Url) -> Result<Vec<Quality>, String> {
    let output = downloader(tools)?
        .args([
            "--dump-single-json",
            "--skip-download",
            "--format",
            MP4_FORMAT,
            "--",
        ])
        .arg(link.as_str())
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Could not check the link. {}",
            error_detail(&output.stderr)
        ));
    }
    let data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Could not read the available qualities.")?;
    qualities(&data, tools.join("ffmpeg").is_file())
}

fn media_size(format: &serde_json::Value, duration: Option<f64>) -> (Option<u64>, bool) {
    let exact = format["filesize"].as_u64().filter(|&size| size > 0);
    let size = exact
        .or_else(|| format["filesize_approx"].as_u64().filter(|&size| size > 0))
        .or_else(|| {
            Some((duration? * format["tbr"].as_f64()? * 125.0) as u64).filter(|&size| size > 0)
        });
    (size, exact.is_none())
}

fn qualities(data: &serde_json::Value, can_merge: bool) -> Result<Vec<Quality>, String> {
    let formats = data["formats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(data));
    let duration = data["duration"].as_f64();
    let audio = formats
        .iter()
        .filter(|item| {
            item["ext"] == "m4a"
                && item["vcodec"] == "none"
                && item["acodec"]
                    .as_str()
                    .is_some_and(|codec| codec.starts_with("mp4a"))
                && item["format_id"].as_str().is_some_and(valid_format)
                && item["has_drm"] != true
        })
        .max_by_key(|item| item["abr"].as_f64().map_or(0, |rate| rate as u32));
    let mut results = BTreeMap::new();
    for video in formats {
        let Some(id) = video["format_id"].as_str().filter(|id| valid_format(id)) else {
            continue;
        };
        if video["ext"] != "mp4" || video["vcodec"] == "none" || video["has_drm"] == true {
            continue;
        }
        let split = video["acodec"] == "none";
        let (mut bytes, mut estimated) = media_size(video, duration);
        let selector = if split {
            let Some(audio) = audio.filter(|_| can_merge) else {
                continue;
            };
            let (audio_bytes, audio_estimated) = media_size(audio, duration);
            bytes = bytes
                .zip(audio_bytes)
                .and_then(|(video, audio)| video.checked_add(audio));
            estimated |= audio_estimated;
            format!("{id}+{}", audio["format_id"].as_str().unwrap())
        } else {
            id.to_owned()
        };
        if bytes.is_some_and(|size| size > MAX_BYTES) {
            continue;
        }
        let height = video["height"].as_u64().unwrap_or(0);
        let fps = video["fps"].as_f64().unwrap_or(0.0);
        let avc = video["vcodec"]
            .as_str()
            .is_some_and(|codec| codec.starts_with("avc"));
        let rank = (
            avc,
            fps.round() as u32,
            !split,
            video["tbr"].as_f64().unwrap_or(0.0) as u32,
        );
        let option = Quality {
            id: selector,
            label: if height == 0 {
                "Original MP4".into()
            } else if fps >= 50.0 {
                format!("{height}p / {:.0} fps", fps)
            } else {
                format!("{height}p")
            },
            bytes,
            estimated,
        };
        if results
            .get(&height)
            .is_none_or(|(current, _)| rank > *current)
        {
            results.insert(height, (rank, option));
        }
    }
    if results.is_empty() {
        return Err("No compatible video was found under the 1 GB limit.".into());
    }
    Ok(results
        .into_values()
        .rev()
        .map(|(_, option)| option)
        .collect())
}

fn format_selector(format: &str, can_merge: bool) -> Result<String, String> {
    if let Some((video, audio)) = format.split_once('+') {
        if can_merge && valid_format(video) && valid_format(audio) {
            return Ok(format!(
                "{video}[ext=mp4][acodec=none]+{audio}[ext=m4a][vcodec=none]"
            ));
        }
    } else if valid_format(format) {
        return Ok(format!("{format}[ext=mp4][acodec!=?none][vcodec!=?none]"));
    }
    Err("Choose a listed video quality.".into())
}

#[derive(Default)]
pub struct ActiveDownload(Mutex<Option<DownloadJob>>);

struct DownloadJob {
    pid: libc::pid_t,
    canceled: bool,
}

impl ActiveDownload {
    pub fn cancel(&self) -> Result<(), String> {
        let mut active = self.0.lock().map_err(|error| error.to_string())?;
        if let Some(job) = active.as_mut().filter(|job| !job.canceled) {
            // Terminate the downloader and any helpers, such as FFmpeg.
            if unsafe { libc::kill(-job.pid, libc::SIGKILL) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(format!("Could not cancel the download: {error}"));
                }
            }
            job.canceled = true;
        }
        Ok(())
    }
}

#[tauri::command]
pub fn cancel_download(active: tauri::State<'_, ActiveDownload>) -> Result<(), String> {
    active.cancel()
}

fn download(
    tools: &Path,
    downloads: &Path,
    url: Url,
    format: &str,
    active: &ActiveDownload,
    progress: impl Fn(String),
) -> Result<PathBuf, String> {
    let ffmpeg = tools.join("ffmpeg");
    let selector = format_selector(format, ffmpeg.is_file())?;
    fs::create_dir_all(downloads).map_err(|error| error.to_string())?;
    let workspace = tempfile::Builder::new()
        .prefix(".captionfloat-")
        .tempdir_in(downloads)
        .map_err(|error| error.to_string())?;
    let stderr = workspace.path().join("downloader.log");
    let error_log = fs::File::create(&stderr).map_err(|error| error.to_string())?;
    let mut command = downloader(tools)?;
    if ffmpeg.is_file() {
        command
            .arg("--ffmpeg-location")
            .arg(&ffmpeg)
            .args(["--merge-output-format", "mp4"]);
    }
    let mut slot = active.0.lock().map_err(|error| error.to_string())?;
    if slot.is_some() {
        return Err("A download is already running.".into());
    }
    let mut child = command
        .process_group(0)
        .args([
            "--newline",
            "--progress",
            "--progress-template",
            "download:CF %(info.format_id)s %(progress._percent_str)s",
            "--restrict-filenames",
            "--max-filesize",
            "1000000000",
            "--format",
        ])
        .arg(selector)
        .args(["--output", "%(title).100B [%(id).24B].%(ext)s", "--"])
        .arg(url.as_str())
        .current_dir(workspace.path())
        .stdout(Stdio::piped())
        .stderr(error_log)
        .spawn()
        .map_err(|error| format!("Could not start the downloader: {error}"))?;
    *slot = Some(DownloadJob {
        pid: child.id() as libc::pid_t,
        canceled: false,
    });
    drop(slot);
    progress(String::new());
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(value) = line.strip_prefix("CF ") {
                if let Some((id, percent)) = value.trim().split_once(' ') {
                    if let Some((video, _)) = format.split_once('+') {
                        if let Ok(number) = percent.trim().trim_end_matches('%').parse::<f64>() {
                            let offset = if id == video { 0.0 } else { 50.0 };
                            progress(format!("{:.0}%", (offset + number / 2.0).min(99.0)));
                        }
                    } else {
                        progress(percent.trim().to_owned());
                    }
                }
            }
        }
    }
    let (result, mut slot) = loop {
        let slot = active.0.lock().map_err(|error| error.to_string())?;
        match child.try_wait() {
            Ok(None) => {
                drop(slot);
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(Some(status)) => break (Ok(status), slot),
            Err(error) => break (Err(error), slot),
        }
    };
    let canceled = slot.take().is_some_and(|job| job.canceled);
    let status = result.map_err(|error| error.to_string())?;
    if canceled {
        workspace.close().map_err(|error| {
            format!("Download canceled, but temporary files could not be removed: {error}")
        })?;
        return Err("Download canceled.".into());
    }
    if !status.success() {
        return Err(format!(
            "Download failed. {}",
            error_detail(&fs::read(stderr).unwrap_or_default())
        ));
    }
    let source = fs::read_dir(workspace.path())
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|file| file.path())
        .find(|file| file.is_file() && file.extension().is_some_and(|extension| extension == "mp4"))
        .ok_or("The source did not provide an MP4 within the 1 GB download limit.")?;
    if fs::metadata(&source)
        .map_err(|error| error.to_string())?
        .len()
        > MAX_BYTES
    {
        return Err("The finished video exceeds the 1 GB download limit.".into());
    }
    keep_download(downloads, &source)
}

#[tauri::command]
pub async fn inspect_video_link(link: String) -> Result<Vec<Quality>, String> {
    let url = parse_link(&link)?;
    let tools = tools_dir()?;
    tauri::async_runtime::spawn_blocking(move || inspect(&tools, url))
        .await
        .map_err(|error| error.to_string())?
}

fn download_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .download_dir()
        .map_err(|error| error.to_string())?
        .join("CaptionFloat"))
}

#[tauri::command]
pub async fn download_video(
    app: tauri::AppHandle,
    link: String,
    format: String,
    progress: tauri::ipc::Channel<String>,
) -> Result<(String, String), String> {
    let url = parse_link(&link)?;
    let tools = tools_dir()?;
    let folder = download_folder(&app)?;
    let path = tauri::async_runtime::spawn_blocking(move || {
        let active = app.state::<ActiveDownload>();
        download(&tools, &folder, url, &format, &active, |value| {
            let _ = progress.send(value);
        })
    })
    .await
    .map_err(|error| error.to_string())??;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok((name, path.to_string_lossy().into_owned()))
}

#[derive(serde::Serialize)]
pub struct DownloadedVideo {
    name: String,
    path: String,
    bytes: u64,
}

fn is_mp4(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mp4"))
}

#[tauri::command]
pub fn list_downloaded_videos(app: tauri::AppHandle) -> Result<Vec<DownloadedVideo>, String> {
    let folder = download_folder(&app)?;
    let files = match fs::read_dir(&folder) {
        Ok(files) => files,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut videos: Vec<_> = files
        .filter_map(Result::ok)
        .filter_map(|file| {
            let path = file.path();
            if !is_mp4(&path) || !file.file_type().ok()?.is_file() {
                return None;
            }
            let metadata = file.metadata().ok()?;
            Some((
                metadata.modified().ok(),
                DownloadedVideo {
                    name: file.file_name().to_string_lossy().into_owned(),
                    path: path.to_string_lossy().into_owned(),
                    bytes: metadata.len(),
                },
            ))
        })
        .collect();
    videos.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    Ok(videos.into_iter().map(|(_, video)| video).collect())
}

fn checked_download(folder: &Path, path: &Path) -> Result<PathBuf, String> {
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    let canonical = path.canonicalize().map_err(|error| error.to_string())?;
    if canonical.parent() != Some(folder.as_path())
        || !is_mp4(&canonical)
        || !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
    {
        return Err("Select an MP4 in Downloads → CaptionFloat.".into());
    }
    Ok(canonical)
}

#[tauri::command]
pub fn open_downloaded_video(
    app: tauri::AppHandle,
    path: PathBuf,
) -> Result<(String, String), String> {
    let path = checked_download(&download_folder(&app)?, &path)?;
    crate::video::select_path(&app, path)
}

#[tauri::command]
pub fn delete_downloaded_video(app: tauri::AppHandle, path: PathBuf) -> Result<(), String> {
    let path = checked_download(&download_folder(&app)?, &path)?;
    fs::remove_file(path).map_err(|error| format!("Could not delete the video: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_local_and_credential_links() {
        for link in [
            "file:///tmp/video.mp4",
            "https://user:pass@example.com",
            "javascript:alert(1)",
        ] {
            assert!(parse_link(link).is_err());
        }
        assert!(parse_link("https://example.com/example.mp4").is_ok());
    }

    #[test]
    fn a_second_download_preserves_the_first_file() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("clip.mp4");
        fs::write(&source, b"video").unwrap();
        let output = keep_download(directory.path(), &source).unwrap();
        assert_eq!(output.file_name().unwrap(), "clip (1).mp4");
        assert_eq!(fs::read(source).unwrap(), b"video");
    }

    #[test]
    fn quality_options_include_split_tracks_and_total_size() {
        let data = serde_json::json!({"duration": 20, "formats": [
            {"format_id":"18","ext":"mp4","height":360,"vcodec":"avc1","acodec":"mp4a","filesize":1_000_000},
            {"format_id":"137","ext":"mp4","height":1080,"vcodec":"avc1","acodec":"none","filesize":5_000_000},
            {"format_id":"140","ext":"m4a","vcodec":"none","acodec":"mp4a","filesize_approx":250_000},
            {"format_id":"drm","ext":"mp4","height":2160,"has_drm":true}
        ]});
        let list = qualities(&data, true).unwrap();
        assert_eq!(list[0].id, "137+140");
        assert_eq!(list[0].bytes, Some(5_250_000));
        assert!(list[0].estimated);
        assert_eq!(list[1].label, "360p");
        assert_eq!(qualities(&data, false).unwrap().len(), 1);
        assert!(format_selector("137+140+40", true).is_err());
        assert!(format_selector("137+140", false).is_err());
    }

    #[test]
    fn download_access_rejects_files_outside_the_download_folder() {
        let root = tempfile::tempdir().unwrap();
        let downloads = root.path().join("downloads");
        fs::create_dir(&downloads).unwrap();
        let own = downloads.join("clip.mp4");
        let outside = root.path().join("outside.mp4");
        fs::write(&own, b"video").unwrap();
        fs::write(&outside, b"video").unwrap();
        assert!(checked_download(&downloads, &own).is_ok());
        assert!(checked_download(&downloads, &outside).is_err());
        let link = downloads.join("link.mp4");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(checked_download(&downloads, &link).is_err());
    }

    #[test]
    fn cancel_removes_partial_download_and_allows_retry() {
        use std::{os::unix::fs::PermissionsExt, sync::mpsc, thread};

        let tools = tempfile::tempdir().unwrap();
        let downloads = tempfile::tempdir().unwrap();
        let binary = tools.path().join("yt-dlp");
        fs::write(
            &binary,
            "#!/bin/sh\ntouch unfinished.mp4.part\necho 'CF 18 1%'\nsleep 30 &\nwait\n",
        )
        .unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(downloads.path().join("existing.mp4"), b"existing").unwrap();
        let url = parse_link("https://example.com/video").unwrap();
        let active = ActiveDownload::default();

        thread::scope(|scope| {
            let (send, receive) = mpsc::channel();
            let job = scope.spawn(|| {
                download(
                    tools.path(),
                    downloads.path(),
                    url.clone(),
                    "18",
                    &active,
                    move |value| {
                        if value == "1%" {
                            let _ = send.send(());
                        }
                    },
                )
            });
            let started = receive.recv_timeout(Duration::from_secs(3));
            active.cancel().unwrap();
            started.unwrap();
            assert_eq!(job.join().unwrap().unwrap_err(), "Download canceled.");
        });

        assert_eq!(fs::read_dir(downloads.path()).unwrap().count(), 1);
        assert_eq!(
            fs::read(downloads.path().join("existing.mp4")).unwrap(),
            b"existing"
        );
        fs::write(&binary, "#!/bin/sh\ntouch retry.mp4\n").unwrap();
        let saved = download(tools.path(), downloads.path(), url, "18", &active, |_| {}).unwrap();
        assert_eq!(saved, downloads.path().join("retry.mp4"));
    }

    #[test]
    #[ignore = "requires the local downloader and the public internet"]
    fn downloads_public_mp4() {
        let tools = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.local-demo/tools");
        let directory = tempfile::tempdir().unwrap();
        let link = std::env::var("CAPTIONFLOAT_TEST_URL").unwrap_or_else(|_| {
            "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4".into()
        });
        let url = parse_link(&link).unwrap();
        let options = inspect(&tools, url.clone()).unwrap();
        if std::env::var_os("CAPTIONFLOAT_TEST_QUALITIES_ONLY").is_some() {
            for option in &options {
                eprintln!("{}: {} {:?}", option.label, option.id, option.bytes);
            }
            assert!(options
                .iter()
                .any(|option| option.label.starts_with("1080p")));
            return;
        }
        let quality = options
            .iter()
            .find(|item| item.id == "18")
            .unwrap_or(&options[0]);
        eprintln!(
            "Selected {} ({}), bytes: {:?}",
            quality.label, quality.id, quality.bytes
        );
        let path = download(
            &tools,
            directory.path(),
            url,
            &quality.id,
            &ActiveDownload::default(),
            |_| {},
        )
        .unwrap();
        assert!(fs::metadata(path).unwrap().len() > 1000);
    }
}

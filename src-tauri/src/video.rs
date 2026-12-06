#[cfg(target_os = "macos")]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};
use tauri::Manager;
use tempfile::TempDir;

#[derive(Default)]
pub struct SelectedVideo(Mutex<Option<PathBuf>>);

#[cfg(target_os = "macos")]
pub async fn pick_video() -> Result<Option<PathBuf>, String> {
    let output = tauri::async_runtime::spawn_blocking(|| {
        Command::new("/usr/bin/osascript")
            .args(["-e", concat!(
                "try\n",
                "set chosenFile to choose file with prompt \"Choose a video for CaptionFloat\" of type {\"public.movie\"}\n",
                "return POSIX path of chosenFile\n",
                "on error number -128\n",
                "return \"\"\n",
                "end try"
            )])
            .output()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("macOS could not open the video picker.".into());
    }
    let path = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    let path = path.strip_suffix('\n').unwrap_or(&path);
    if path.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    Ok(Some(path))
}

#[cfg(windows)]
pub async fn pick_video() -> Result<Option<PathBuf>, String> {
    let output = tauri::async_runtime::spawn_blocking(|| {
        Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-Command", r#"
                $ErrorActionPreference = 'Stop'
                [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
                Add-Type -AssemblyName System.Windows.Forms
                $dialog = New-Object System.Windows.Forms.OpenFileDialog
                try {
                    $dialog.Title = 'Choose a video for CaptionFloat'
                    $dialog.Filter = 'Video files|*.mp4;*.mov;*.mkv;*.webm;*.avi;*.m4v|All files|*.*'
                    if ($dialog.ShowDialog() -eq 'OK') {
                        [Console]::Write($dialog.FileName)
                    }
                } finally {
                    $dialog.Dispose()
                }
            "#])
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .output()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("Windows could not open the video picker.".into());
    }
    let path = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    Ok((!path.is_empty()).then(|| PathBuf::from(path)))
}

#[tauri::command]
pub async fn choose_video(app: tauri::AppHandle) -> Result<Option<(String, String)>, String> {
    pick_video()
        .await?
        .map(|path| select_path(&app, path))
        .transpose()
}

pub fn select_path(app: &tauri::AppHandle, path: PathBuf) -> Result<(String, String), String> {
    app.asset_protocol_scope()
        .allow_file(&path)
        .map_err(|error| error.to_string())?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let url_path = path.to_string_lossy().into_owned();
    let state = app.state::<SelectedVideo>();
    *state.0.lock().map_err(|error| error.to_string())? = Some(path);
    Ok((name, url_path))
}

#[derive(Default)]
pub struct ProcessingVideo(Mutex<Option<Arc<Mutex<Job>>>>);

struct SaveTarget {
    directory: PathBuf,
    video: PathBuf,
    pair: String,
}

struct Job {
    child: Child,
    save: Option<SaveTarget>,
    save_warning: Option<String>,
    temporary: Option<TempDir>,
    state: &'static str,
    message: String,
}

impl Job {
    fn cancel(&mut self) -> Result<(), String> {
        if self.state != "running" {
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            // The worker and its media/model subprocesses are in their own group.
            let result = unsafe { libc::kill(-(self.child.id() as libc::pid_t), libc::SIGKILL) };
            if result != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(format!("Could not cancel processing: {error}"));
                }
            }
        }
        #[cfg(windows)]
        {
            let pid = self.child.id().to_string();
            let status = Command::new("taskkill.exe")
                .args(["/F", "/T", "/PID", &pid])
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|error| format!("Could not cancel processing: {error}"))?;
            if !status.success() && self.child.try_wait().map_err(|e| e.to_string())?.is_none() {
                return Err("Could not cancel the Windows subtitle worker.".into());
            }
        }
        self.state = "canceling";
        self.message = "Canceling…".into();
        Ok(())
    }

    fn finish(&mut self, outcome: Option<(bool, String)>) {
        if self.temporary.is_none() {
            return;
        }
        let status = self.child.wait();
        let cleanup = self
            .temporary
            .take()
            .expect("temporary workspace exists")
            .close();
        let (state, message) = match (self.state, status, cleanup, outcome) {
            (_, _, Err(error), _) => (
                "failed",
                format!("Could not remove temporary audio: {error}"),
            ),
            ("canceling", _, _, _) => {
                ("canceled", "Processing canceled. You can try again.".into())
            }
            (_, Ok(exit), _, Some((true, cues))) if exit.success() => ("ready", cues),
            (_, _, _, Some((false, message))) => ("failed", message),
            _ => (
                "failed",
                "The local subtitle engine stopped unexpectedly.".into(),
            ),
        };
        self.state = if state == "ready" && self.save.is_some() {
            "saving"
        } else {
            state
        };
        self.message = message;
    }
}

impl ProcessingVideo {
    pub fn stop_on_close(&self) {
        if let Ok(current) = self.0.lock() {
            if let Some(job) = current.as_ref() {
                if let Ok(mut job) = job.lock() {
                    if job.cancel().is_ok() {
                        job.finish(None);
                    }
                }
            }
        }
    }
}

fn spawn_processing(
    command: &mut Command,
    temporary: TempDir,
    save: Option<SaveTarget>,
) -> Result<Arc<Mutex<Job>>, String> {
    #[cfg(target_os = "macos")]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let job = Arc::new(Mutex::new(Job {
        child,
        save,
        save_warning: None,
        temporary: Some(temporary),
        state: "running",
        message: "Opening video…".into(),
    }));
    let reader_job = Arc::clone(&job);
    std::thread::spawn(move || {
        let mut outcome = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Some((tag, payload)) = line.split_once('\t') else {
                continue;
            };
            match tag {
                "stage" => {
                    if let Ok(mut job) = reader_job.lock() {
                        if job.state == "running" {
                            job.message = payload.into();
                        }
                    }
                }
                "ready" => outcome = Some((true, payload.into())),
                "error" => outcome = Some((false, payload.into())),
                _ => {}
            }
        }
        let pending = {
            let Ok(mut job) = reader_job.lock() else {
                return;
            };
            job.finish(outcome);
            if job.state == "saving" {
                job.save.take().map(|target| (target, job.message.clone()))
            } else {
                None
            }
        };
        if let Some((target, captions)) = pending {
            let warning =
                crate::library::save(&target.directory, target.video, target.pair, &captions).err();
            if let Ok(mut job) = reader_job.lock() {
                job.save_warning = warning;
                job.state = "ready";
            }
        }
    });
    Ok(job)
}

#[tauri::command]
pub fn start_processing(
    app: tauri::AppHandle,
    pair: String,
    selection: tauri::State<'_, SelectedVideo>,
    processing: tauri::State<'_, ProcessingVideo>,
) -> Result<(), String> {
    if !crate::languages::supports_pair(&pair) {
        return Err("Choose an available language pair.".into());
    }
    let mut current = processing.0.lock().map_err(|error| error.to_string())?;
    if let Some(job) = current.as_ref() {
        if matches!(
            job.lock().map_err(|error| error.to_string())?.state,
            "running" | "canceling" | "saving"
        ) {
            return Err("Wait for the current video to finish.".into());
        }
    }
    let path = selection
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone()
        .ok_or("Choose a video first.")?;
    let temp = tempfile::Builder::new()
        .prefix("captionfloat-video-")
        .tempdir()
        .map_err(|error| error.to_string())?;
    #[cfg(target_os = "macos")]
    let (mut command, extractor) = {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let macos_dir = executable
            .parent()
            .ok_or("Could not locate CaptionFloat.")?;
        let resources = macos_dir.join("../Resources");
        let worker = resources.join("worker/captionfloat-worker");
        if worker.is_file() {
            let runtime = resources.join("models");
            if !runtime.is_dir() {
                return Err("The bundled models are missing. Reinstall CaptionFloat.".into());
            }
            let tools = resources.join("tools");
            let mut command = Command::new(worker);
            command
                .env("CAPTIONFLOAT_MODELS", runtime)
                .env("CAPTIONFLOAT_TOOLS", &tools);
            (command, tools.join("captionfloat-extract"))
        } else {
            if macos_dir.ends_with("Contents/MacOS") {
                return Err(
                    "The bundled subtitle engine is missing. Reinstall CaptionFloat.".into(),
                );
            }
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
            let runtime = root.join(".local-demo");
            let python = std::fs::read_to_string(runtime.join("python-path"))
                .map_err(|_| "The local subtitle engine is missing.".to_string())?;
            let mut command = Command::new(python.trim());
            command
                .arg(root.join("scripts/video.py"))
                .env("PYTHONPATH", runtime.join("site-packages"));
            (command, PathBuf::from(env!("CAPTIONFLOAT_EXTRACTOR")))
        }
    };
    #[cfg(windows)]
    let (mut command, extractor) = {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let runtime = root.join(".local-demo");
        let python = runtime.join("venv/Scripts/python.exe");
        if !python.is_file() {
            return Err("Run the Windows development setup to install the subtitle engine.".into());
        }
        let mut command = Command::new(python);
        command
            .arg(root.join("scripts/video.py"))
            .env("CAPTIONFLOAT_MODELS", &runtime)
            .env("CAPTIONFLOAT_TOOLS", runtime.join("tools"))
            .env("PYTHONUTF8", "1");
        (command, PathBuf::from("ffmpeg.exe"))
    };
    command
        .arg(extractor)
        .arg(&path)
        .arg(&pair)
        .arg(temp.path());
    let save = SaveTarget {
        directory: crate::library::directory(&app)?,
        video: path,
        pair,
    };
    *current = Some(spawn_processing(&mut command, temp, Some(save))?);
    Ok(())
}

#[tauri::command]
pub fn processing_status(
    processing: tauri::State<'_, ProcessingVideo>,
) -> Result<(&'static str, String, Option<String>), String> {
    let current = processing.0.lock().map_err(|error| error.to_string())?;
    let job = current.as_ref().ok_or("No video is processing.")?;
    let job = job.lock().map_err(|error| error.to_string())?;
    if job.state == "saving" {
        return Ok(("saving", "Saving captions locally…".into(), None));
    }
    Ok((job.state, job.message.clone(), job.save_warning.clone()))
}

#[tauri::command]
pub fn cancel_processing(processing: tauri::State<'_, ProcessingVideo>) -> Result<(), String> {
    let current = processing.0.lock().map_err(|error| error.to_string())?;
    if let Some(job) = current.as_ref() {
        job.lock().map_err(|error| error.to_string())?.cancel()?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_player_fullscreen(window: tauri::WebviewWindow, active: bool) -> Result<(), String> {
    window
        .set_fullscreen(active)
        .map_err(|error| error.to_string())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_for(job: &Arc<Mutex<Job>>, predicate: impl Fn(&Job) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if predicate(&job.lock().unwrap()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("worker did not reach the expected state");
    }

    #[test]
    fn cancel_kills_child_and_cleans_workspace_then_can_run_again() {
        let check = tempfile::tempdir().unwrap();
        let marker = check.path().join("orphan-work");
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().to_owned();
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                r#"printf data > "$1/audio.wav"
(sleep 1; printf orphan > "$2") &
printf 'stage\tTranscribing speech…\n'
wait"#,
                "captionfloat-test",
            ])
            .arg(&workspace)
            .arg(&marker);
        let job = spawn_processing(&mut command, temporary, None).unwrap();

        wait_for(&job, |job| job.message == "Transcribing speech…");
        assert!(workspace.join("audio.wav").exists());
        job.lock().unwrap().cancel().unwrap();
        wait_for(&job, |job| job.state == "canceled");
        assert!(!workspace.exists());

        let next = tempfile::tempdir().unwrap();
        let next_path = next.path().to_owned();
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "printf 'ready\\t[]\\n'"]);
        let next_job = spawn_processing(&mut command, next, None).unwrap();
        wait_for(&next_job, |job| job.state == "ready");
        assert_eq!(next_job.lock().unwrap().message, "[]");
        assert!(!next_path.exists());

        std::thread::sleep(Duration::from_millis(1100));
        assert!(!marker.exists(), "a child process survived cancellation");
    }
}

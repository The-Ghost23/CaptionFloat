use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};

#[derive(Default)]
pub struct LiveState(Mutex<Option<Arc<Mutex<Session>>>>);

struct Session {
    child: Child,
    status: String,
    caption: String,
    ended: bool,
}

impl LiveState {
    pub fn stop(&self) -> Result<(), String> {
        if let Some(session) = self.0.lock().map_err(|e| e.to_string())?.take() {
            let mut session = session.lock().map_err(|e| e.to_string())?;
            if !session.ended {
                let _ = session.child.kill();
            }
        }
        Ok(())
    }
}

#[tauri::command]
pub fn live_start(pair: String, state: tauri::State<'_, LiveState>) -> Result<(), String> {
    if !matches!(pair.as_str(), "english" | "spanish") {
        return Err("Choose one of the available language pairs.".into());
    }
    let mut current = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(session) = current.as_ref() {
        if !session.lock().map_err(|e| e.to_string())?.ended {
            return Err("Stop the current caption session first.".into());
        }
    }

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let runtime = root.join(".local-demo");
    let python = std::fs::read_to_string(runtime.join("python-path"))
        .map_err(|_| "The local caption runtime is missing.".to_string())?;
    let mut child = Command::new(python.trim())
        .arg(root.join("scripts/live.py"))
        .arg(env!("CAPTIONFLOAT_CAPTURE_HELPER"))
        .arg(pair)
        .arg(env!("CAPTIONFLOAT_WHISPER_BRIDGE"))
        .env("PYTHONPATH", runtime.join("site-packages"))
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let session = Arc::new(Mutex::new(Session {
        child,
        status: "Choose an app in the macOS picker.".into(),
        caption: String::new(),
        ended: false,
    }));
    *current = Some(Arc::clone(&session));
    std::thread::spawn(move || {
        let mut final_status = "Audio capture ended.".to_string();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Some((kind, text)) = line.split_once('\t') else {
                continue;
            };
            let Ok(mut state) = session.lock() else {
                return;
            };
            match kind {
                "status" => state.status = text.into(),
                "caption" => state.caption = text.into(),
                "ending" | "error" => final_status = text.into(),
                _ => {}
            }
        }
        if let Ok(mut state) = session.lock() {
            let _ = state.child.wait();
            state.ended = true;
            state.status = final_status;
            state.caption.clear();
        }
    });
    Ok(())
}

#[tauri::command]
pub fn live_poll(state: tauri::State<'_, LiveState>) -> Result<(String, String, bool), String> {
    let current = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(session) = current.as_ref() {
        let session = session.lock().map_err(|e| e.to_string())?;
        Ok((
            session.status.clone(),
            session.caption.clone(),
            session.ended,
        ))
    } else {
        Ok(("Stopped.".into(), String::new(), true))
    }
}

#[tauri::command]
pub fn live_stop(state: tauri::State<'_, LiveState>) -> Result<(), String> {
    state.stop()
}

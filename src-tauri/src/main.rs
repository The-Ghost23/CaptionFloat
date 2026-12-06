#[cfg(target_os = "macos")]
mod download;
#[cfg(any(target_os = "macos", windows))]
mod languages;
#[cfg(any(target_os = "macos", windows))]
mod library;
#[cfg(any(target_os = "macos", windows))]
mod video;

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = {
        use tauri::Manager;
        builder
            .manage(video::SelectedVideo::default())
            .manage(video::ProcessingVideo::default())
            .manage(download::ActiveDownload::default())
            .on_window_event(|window, event| {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    window.state::<video::ProcessingVideo>().stop_on_close();
                    let _ = window.state::<download::ActiveDownload>().cancel();
                }
            })
            .invoke_handler(tauri::generate_handler![
                video::choose_video,
                download::inspect_video_link,
                download::download_video,
                download::cancel_download,
                download::open_downloaded_video,
                download::list_downloaded_videos,
                download::delete_downloaded_video,
                video::start_processing,
                video::processing_status,
                video::cancel_processing,
                video::set_player_fullscreen,
                library::list_saved_videos,
                library::open_saved_video,
                library::delete_saved_video,
                languages::supported_languages
            ])
    };
    #[cfg(windows)]
    let builder = {
        use tauri::Manager;
        builder
            .manage(video::SelectedVideo::default())
            .manage(video::ProcessingVideo::default())
            .on_window_event(|window, event| {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    window.state::<video::ProcessingVideo>().stop_on_close();
                }
            })
            .invoke_handler(tauri::generate_handler![
                video::choose_video,
                video::start_processing,
                video::processing_status,
                video::cancel_processing,
                video::set_player_fullscreen,
                library::list_saved_videos,
                library::open_saved_video,
                library::delete_saved_video,
                languages::supported_languages
            ])
    };
    builder
        .run(tauri::generate_context!())
        .expect("failed to launch CaptionFloat");
}

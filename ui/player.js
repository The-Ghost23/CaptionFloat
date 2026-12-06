const isWindows = navigator.userAgent.includes("Windows");
const { invoke, convertFileSrc, Channel } = window.__TAURI__.core;

const choose = document.querySelector("#choose");
const generate = document.querySelector("#generate");
const cancel = document.querySelector("#cancel");
const sourceLanguage = document.querySelector("#source-language");
const targetLanguage = document.querySelector("#target-language");
const swapLanguages = document.querySelector("#swap-languages");
const status = document.querySelector("#status");
const languageNote = document.querySelector("#language-note");
const progress = document.querySelector("#progress");
const selectedFileLabel = document.querySelector("#selected-file-label");
const selectedFileHint = document.querySelector("#selected-file-hint");

const player = document.querySelector("#player");
const playerTitle = document.querySelector("#player-title");
const playerPair = document.querySelector("#player-pair");
const video = document.querySelector("#video");
const clearVideo = document.querySelector("#clear-video");
const fullscreen = document.querySelector("#fullscreen");

const libraryStatus = document.querySelector("#library-status");
const libraryList = document.querySelector("#library-list");
const filterButtons = Array.from(document.querySelectorAll(".filter-pill"));

const deleteDialog = document.querySelector("#delete-dialog");
const deleteDescription = document.querySelector("#delete-description");

const navButtons = Array.from(document.querySelectorAll(".nav-item"));
if (isWindows) {
  document.querySelector('[data-view="downloads"]').hidden = true;
  document.querySelector(".studio-download-field").hidden = true;
}
const viewPanels = {
  studio: document.querySelector("#view-studio"),
  activity: document.querySelector("#view-activity"),
  styles: document.querySelector("#view-styles"),
  downloads: document.querySelector("#view-downloads"),
};
const navQueueBadge = document.querySelector("#nav-queue-badge");

const activityHeading = document.querySelector("#activity-heading");
const activityBadge = document.querySelector("#activity-badge");
const activityDetail = document.querySelector("#activity-detail");
const activityProgress = document.querySelector("#activity-progress");
const activityCancel = document.querySelector("#activity-cancel");
const activityBack = document.querySelector("#activity-back");

const cueSizeButtons = Array.from(document.querySelectorAll("[data-cue-size]"));
const cueBgButtons = Array.from(document.querySelectorAll("[data-cue-bg]"));
const cuePreviewSample = document.querySelector("#cue-preview-sample");

let pendingDelete;
let languages;
let selection;
let savedEntries = [];
let activeFilter = "all";

const languageNames = new Intl.DisplayNames(["en"], { type: "language" });
function languageName(code) {
  if (code === "bn") return "Bengali (Bangla)";
  return languageNames.of(code === "jw" ? "jv" : code);
}

const track = video.addTextTrack("subtitles", "CaptionFloat");

function setView(name) {
  if (name === "downloads") refreshDownloads();
  for (const [key, panel] of Object.entries(viewPanels)) {
    panel.hidden = key !== name;
  }
  for (const button of navButtons) {
    const active = button.dataset.view === name;
    button.classList.toggle("is-active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
}

for (const button of navButtons) {
  button.addEventListener("click", () => setView(button.dataset.view));
}
activityBack.addEventListener("click", () => setView("studio"));

function applyCueStyle(size, bg) {
  video.classList.remove("cue-size-sm", "cue-size-md", "cue-size-lg", "cue-bg-dark", "cue-bg-translucent", "cue-bg-clear");
  video.classList.add(`cue-size-${size}`, `cue-bg-${bg}`);
  cuePreviewSample.className = `cue-preview-text size-${size} bg-${bg}`;
  for (const btn of cueSizeButtons) {
    const active = btn.dataset.cueSize === size;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-pressed", String(active));
  }
  for (const btn of cueBgButtons) {
    const active = btn.dataset.cueBg === bg;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-pressed", String(active));
  }
}

let cueSize = localStorage.getItem("captionfloat.cueSize") || "md";
let cueBg = localStorage.getItem("captionfloat.cueBg") || "dark";
if (!["sm", "md", "lg"].includes(cueSize)) cueSize = "md";
if (!["dark", "translucent", "clear"].includes(cueBg)) cueBg = "dark";
applyCueStyle(cueSize, cueBg);

for (const btn of cueSizeButtons) {
  btn.addEventListener("click", () => {
    cueSize = btn.dataset.cueSize;
    localStorage.setItem("captionfloat.cueSize", cueSize);
    applyCueStyle(cueSize, cueBg);
  });
}
for (const btn of cueBgButtons) {
  btn.addEventListener("click", () => {
    cueBg = btn.dataset.cueBg;
    localStorage.setItem("captionfloat.cueBg", cueBg);
    applyCueStyle(cueSize, cueBg);
  });
}

video.addEventListener("error", () => {
  if (video.getAttribute("src")) {
    status.textContent = "Captions are ready, but macOS could not play this format. Try an H.264/AAC MP4.";
  }
});

let changingFullscreen = false;

async function setFullscreen(active) {
  if (changingFullscreen) return;
  changingFullscreen = true;
  try {
    await invoke("set_player_fullscreen", { active });
    document.body.classList.toggle("player-fullscreen", active);
    fullscreen.setAttribute("aria-pressed", String(active));
    fullscreen.textContent = active ? "Exit full screen" : "Full screen";
    if (!active) fullscreen.focus();
  } catch (error) {
    status.textContent = String(error);
  } finally {
    changingFullscreen = false;
  }
}

function toggleFullscreen() {
  if (player.hidden || video.error || !video.getAttribute("src")) return;
  setFullscreen(!document.body.classList.contains("player-fullscreen"));
}

fullscreen.addEventListener("click", toggleFullscreen);
video.addEventListener("dblclick", event => {
  event.preventDefault();
  toggleFullscreen();
});
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && document.body.classList.contains("player-fullscreen")) {
    event.preventDefault();
    setFullscreen(false);
    return;
  }
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (event.target.closest?.("input, textarea, select, button, [contenteditable], dialog")) return;
  if (viewPanels.studio.hidden || player.hidden || !Number.isFinite(video.duration)) return;
  event.preventDefault();
  const offset = event.key === "ArrowRight" ? 5 : -5;
  video.currentTime = Math.max(0, Math.min(video.duration, video.currentTime + offset));
}, true);

function clearPlayer() {
  track.mode = "hidden";
  for (const cue of Array.from(track.cues ?? [])) track.removeCue(cue);
  video.pause();
  video.removeAttribute("src");
  video.load();
  player.hidden = true;
}

clearVideo.addEventListener("click", () => {
  if (studioBusy || changingFullscreen || player.hidden) return;
  clearPlayer();
  selection = undefined;
  studioDownload.value = "";
  updateSelectionSummary();
  setBusy(false);
  status.textContent = "Video cleared. Choose a video to get started.";
  choose.focus();
});

function findSwappedPair() {
  if (!languages) return null;
  const src = sourceLanguage.value;
  const tgt = targetLanguage.value;
  const mappedSrc = languages.speech_to_translation_source[src];
  if (!mappedSrc || !languages.subtitle_targets.includes(mappedSrc)) return null;
  const nextSource = Object.entries(languages.speech_to_translation_source)
    .find(([code, mapped]) => code === tgt || mapped === tgt)?.[0];
  if (!nextSource) return null;
  return [nextSource, mappedSrc];
}

function updateSelectionSummary() {
  if (!selection) {
    selectedFileLabel.textContent = "Choose a video file to caption";
    selectedFileHint.textContent = "Supports local videos on your computer. H.264 video with AAC audio in an MP4 is recommended.";
    return;
  }
  selectedFileLabel.textContent = selection[0];
  selectedFileHint.textContent = "Selected local file. Choose languages below and generate captions.";
}

const downloadForm = document.querySelector("#download-form");
const downloadLink = document.querySelector("#download-link");
const checkLink = document.querySelector("#check-link");
const downloadOptions = document.querySelector("#download-options");
const downloadQuality = document.querySelector("#download-quality");
const downloadButton = document.querySelector("#download-button");
const cancelDownload = document.querySelector("#cancel-download");
const downloadProgress = document.querySelector("#download-progress");
const downloadStatus = document.querySelector("#download-status");
const studioDownload = document.querySelector("#studio-download");
const downloadsList = document.querySelector("#download-library-list");
const downloadsStatus = document.querySelector("#download-library-status");
const deleteDownloadDialog = document.querySelector("#delete-download-dialog");
const deleteDownloadDescription = document.querySelector("#delete-download-description");
let downloadedVideos = [];
let pendingDownloadDeletion;
let studioBusy = false;

function formatDownloadSize(bytes) {
  return bytes < 1e6 ? `${Math.ceil(bytes / 1000)} KB` : `${(bytes / 1e6).toFixed(1)} MB`;
}

function setDownloadBusy(busy) {
  checkLink.disabled = downloadLink.disabled = downloadQuality.disabled = downloadButton.disabled = busy;
  downloadProgress.hidden = !busy;
  if (busy) downloadProgress.removeAttribute("value");
}

downloadLink.addEventListener("input", () => {
  downloadOptions.hidden = true;
  downloadStatus.textContent = "Check the link to see available qualities.";
});

downloadForm.addEventListener("submit", async event => {
  event.preventDefault();
  if (checkLink.disabled) return;
  setDownloadBusy(true);
  downloadOptions.hidden = true;
  downloadStatus.textContent = "Checking video qualities and sizes…";
  try {
    const options = await invoke("inspect_video_link", { link: downloadLink.value.trim() });
    downloadQuality.replaceChildren(...options.map(option => {
      const size = option.bytes
        ? `${option.estimated ? "about " : ""}${formatDownloadSize(option.bytes)}`
        : "size unavailable";
      return new Option(`${option.label} · ${size}`, option.id);
    }));
    downloadOptions.hidden = false;
    downloadStatus.textContent = "Choose a quality to download.";
  } catch (error) {
    downloadStatus.textContent = String(error);
  } finally {
    setDownloadBusy(false);
  }
});

cancelDownload.addEventListener("click", async () => {
  cancelDownload.disabled = true;
  downloadStatus.textContent = "Canceling download…";
  try {
    await invoke("cancel_download");
  } catch (error) {
    if (cancelDownload.hidden) return;
    downloadStatus.textContent = String(error);
    cancelDownload.disabled = false;
  }
});

downloadButton.addEventListener("click", async () => {
  cancelDownload.disabled = false;
  setDownloadBusy(true);
  downloadStatus.textContent = "Starting the download… You can keep using Studio.";
  try {
    const progress = new Channel();
    progress.onmessage = value => {
      cancelDownload.hidden = false;
      if (cancelDownload.disabled) return;
      const percent = Number.parseFloat(value);
      if (Number.isFinite(percent)) {
        downloadProgress.max = 100;
        downloadProgress.value = percent;
        downloadStatus.textContent = `Downloading… ${percent.toFixed(0)}%`;
      } else {
        downloadStatus.textContent = "Downloading… The server hasn’t reported progress yet.";
      }
    };
    const downloaded = await invoke("download_video", {
      link: downloadLink.value.trim(), format: downloadQuality.value, progress,
    });
    cancelDownload.hidden = true;
    downloadStatus.textContent = `Saved ${downloaded[0]} in Downloads → CaptionFloat.`;
    await refreshDownloads();
  } catch (error) {
    downloadStatus.textContent = String(error);
  } finally {
    cancelDownload.hidden = true;
    setDownloadBusy(false);
  }
});

async function useDownload(path) {
  if (!path || studioBusy) return;
  setBusy(true);
  try {
    selection = await invoke("open_downloaded_video", { path });
    studioDownload.value = selection[1];
    updateSelectionSummary();
    clearPlayer();
    status.textContent = `Selected ${selection[0]}. Choose your languages and generate captions.`;
    setView("studio");
  } catch (error) {
    downloadsStatus.textContent = String(error);
    status.textContent = String(error);
  } finally {
    studioDownload.value = selection?.[1] ?? "";
    setBusy(false);
  }
}

studioDownload.addEventListener("change", () => useDownload(studioDownload.value));

async function refreshDownloads() {
  try {
    downloadedVideos = await invoke("list_downloaded_videos");
    const options = downloadedVideos.map(item => new Option(item.name, item.path));
    studioDownload.replaceChildren(
      new Option(options.length ? "Select a downloaded video" : "No downloaded videos", ""),
      ...options
    );
    if (downloadedVideos.some(item => item.path === selection?.[1])) {
      studioDownload.value = selection[1];
    }
    studioDownload.disabled = studioBusy || !options.length;
    downloadsList.replaceChildren();
    for (const item of downloadedVideos) {
      const row = document.createElement("li");
      row.className = "downloaded-video";
      const details = document.createElement("div");
      const title = document.createElement("strong");
      title.textContent = item.name;
      const size = document.createElement("small");
      size.textContent = formatDownloadSize(item.bytes);
      details.append(title, size);
      const actions = document.createElement("div");
      actions.className = "dialog-actions";
      const open = document.createElement("button");
      open.type = "button";
      open.className = "secondary-button";
      open.textContent = "Use in Studio";
      open.disabled = studioBusy;
      open.addEventListener("click", () => useDownload(item.path));
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "danger-button";
      remove.textContent = "Delete";
      remove.disabled = studioBusy;
      remove.addEventListener("click", () => {
        pendingDownloadDeletion = item;
        deleteDownloadDialog.returnValue = "";
        deleteDownloadDescription.textContent =
          `Permanently delete ${item.name} from Downloads → CaptionFloat? Any saved captions are kept, but the video file will be removed.`;
        deleteDownloadDialog.showModal();
      });
      actions.append(open, remove);
      row.append(details, actions);
      downloadsList.append(row);
    }
    downloadsStatus.textContent = options.length ? "" : "Downloaded videos will appear here.";
  } catch (error) {
    downloadsStatus.textContent = `Could not load downloaded videos. ${error}`;
  }
}

deleteDownloadDialog.addEventListener("close", async () => {
  const item = pendingDownloadDeletion;
  pendingDownloadDeletion = undefined;
  if (!item || deleteDownloadDialog.returnValue !== "delete" || studioBusy) return;
  setBusy(true);
  try {
    await invoke("delete_downloaded_video", { path: item.path });
    if (selection?.[1] === item.path) {
      selection = undefined;
      clearPlayer();
      updateSelectionSummary();
      status.textContent = "Choose a video to get started.";
    }
    await Promise.all([refreshDownloads(), refreshLibrary()]);
    downloadsStatus.textContent = `Deleted ${item.name}.`;
  } catch (error) {
    downloadsStatus.textContent = String(error);
  } finally {
    setBusy(false);
  }
});

function setBusy(busy) {
  studioBusy = busy;
  studioDownload.disabled = busy || !downloadedVideos.length;
  for (const button of downloadsList.querySelectorAll("button")) button.disabled = busy;
  choose.disabled = clearVideo.disabled = busy;
  sourceLanguage.disabled = targetLanguage.disabled = busy || !languages;
  swapLanguages.disabled = busy || !findSwappedPair();
  generate.disabled = busy || !selection || !languages;
  for (const button of libraryList.querySelectorAll("button")) button.disabled = busy;
}

function setActivityState(state, heading, detail) {
  const running = state === "running" || state === "saving" || state === "canceling";
  navQueueBadge.hidden = !running;
  activityHeading.textContent = heading;
  activityDetail.textContent = detail;
  activityProgress.hidden = !running;
  activityCancel.hidden = !running;
  activityCancel.disabled = state === "saving" || state === "canceling";
  activityBadge.hidden = !running && state !== "failed";
  activityBadge.textContent = running ? "Running" : state === "failed" ? "Attention" : "";
}

async function pickNewVideo() {
  setBusy(true);
  try {
    const chosen = await invoke("choose_video");
    if (!chosen) return;
    selection = chosen;
    studioDownload.value = downloadedVideos.some(item => item.path === chosen[1]) ? chosen[1] : "";
    updateSelectionSummary();
    clearPlayer();
    status.textContent = `Selected ${selection[0]}. Generate captions when you're ready.`;
  } catch (error) {
    status.textContent = String(error);
  } finally {
    setBusy(false);
  }
}

choose.addEventListener("click", pickNewVideo);

function updateLanguageMeta() {
  if (!languages) return;
  const src = sourceLanguage.value;
  const tgt = targetLanguage.value;
  const experimental = src === "kn" && ["ko", "vi"].includes(tgt);
  languageNote.hidden = !experimental;
  languageNote.textContent = experimental
    ? "Experimental pair. Translation may miss or change details."
    : "";
  swapLanguages.disabled = choose.disabled || !findSwappedPair();
}

for (const picker of [sourceLanguage, targetLanguage]) {
  picker.addEventListener("change", () => {
    clearPlayer();
    updateLanguageMeta();
    if (selection) status.textContent = "Generate captions for the new language pair.";
  });
}

swapLanguages.addEventListener("click", () => {
  const swapped = findSwappedPair();
  if (!swapped) return;
  [sourceLanguage.value, targetLanguage.value] = swapped;
  clearPlayer();
  updateLanguageMeta();
  if (selection) status.textContent = "Generate captions for the new language pair.";
});

function showCaptions(captions, pair, message = "Captions are ready. Press Play or seek anywhere in the video.") {
  const originalCount = captions.filter(cue => cue.sourceFallback).length;
  for (const { start, end, text, sourceFallback } of captions) {
    const label = sourceFallback ? `[Original] ${text}` : text;
    const plainText = label.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
    track.addCue(new VTTCue(start, end, plainText));
  }
  track.mode = "showing";
  video.src = convertFileSrc(selection[1]);
  playerTitle.textContent = selection[0];
  playerPair.textContent = pair.split("-").map(languageName).join(" → ");
  player.hidden = false;
  if (!viewPanels.studio.hidden) video.focus({ preventScroll: true });
  status.textContent = originalCount
    ? `${message} ${originalCount} of ${captions.length} captions show the original transcript because translation failed.`
    : message;
}

async function requestCancel() {
  cancel.disabled = true;
  activityCancel.disabled = true;
  try {
    await invoke("cancel_processing");
  } catch (error) {
    status.textContent = String(error);
    cancel.disabled = false;
    activityCancel.disabled = false;
  }
}

cancel.addEventListener("click", requestCancel);
activityCancel.addEventListener("click", requestCancel);

generate.addEventListener("click", async () => {
  clearPlayer();
  setBusy(true);
  progress.hidden = false;
  const pair = `${sourceLanguage.value}-${targetLanguage.value}`;
  status.textContent = "Opening video…";
  setActivityState("running", selection[0], "Opening video…");
  try {
    await invoke("start_processing", { pair });
    cancel.disabled = false;
    cancel.hidden = false;
    while (true) {
      const [state, message, saveWarning] = await invoke("processing_status");
      if (state === "ready") {
        showCaptions(JSON.parse(message), pair);
        if (saveWarning) {
          status.textContent += ` Could not save them: ${saveWarning}`;
        }
        setActivityState("idle", "Completed", `Generated captions for ${selection[0]}.`);
        await refreshLibrary();
        break;
      }
      if (state === "failed") throw new Error(message);
      status.textContent = message;
      setActivityState(state, selection[0], message);
      if (state === "saving") cancel.disabled = true;
      if (state === "canceled") {
        setActivityState("idle", "Canceled", "Processing canceled. You can try again.");
        break;
      }
      await new Promise(resolve => setTimeout(resolve, 120));
    }
  } catch (error) {
    const errorMessage = error.message ?? String(error);
    status.textContent = `Could not generate captions. ${errorMessage}`;
    setActivityState("failed", "Processing failed", errorMessage);
  } finally {
    progress.hidden = true;
    cancel.hidden = true;
    setBusy(false);
  }
});

async function openSaved(entry, relink = entry.missing) {
  setBusy(true);
  libraryStatus.textContent = relink ? "Choose the original video file." : "Opening saved video…";
  try {
    const result = await invoke("open_saved_video", { id: entry.id, relink });
    if (!result) {
      await refreshLibrary();
      return;
    }
    if (result.state === "missing") {
      await refreshLibrary();
      libraryStatus.textContent = "This video moved or was removed. Choose Locate video to reconnect it.";
      return;
    }
    clearPlayer();
    selection = [result.name, result.path];
    updateSelectionSummary();
    [sourceLanguage.value, targetLanguage.value] = result.pair.split("-");
    updateLanguageMeta();
    showCaptions(result.captions, result.pair, `Saved captions loaded for ${result.name}. Press Play to watch.`);
    setView("studio");
    player.scrollIntoView({ behavior: "smooth", block: "nearest" });
    await refreshLibrary();
  } catch (error) {
    libraryStatus.textContent = String(error);
  } finally {
    setBusy(false);
  }
}

deleteDialog.addEventListener("close", async () => {
  const entry = pendingDelete;
  pendingDelete = undefined;
  const choice = deleteDialog.returnValue;
  deleteDialog.returnValue = "";
  if (!entry || choice !== "delete") return;
  setBusy(true);
  try {
    await invoke("delete_saved_video", { id: entry.id });
    await refreshLibrary();
  } catch (error) {
    libraryStatus.textContent = `Could not delete saved captions. ${error}`;
  } finally {
    setBusy(false);
  }
});

function createIcon(pathD) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 20 20");
  svg.setAttribute("fill", "currentColor");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", pathD);
  svg.append(path);
  return svg;
}

function renderLibrary() {
  const readyCount = savedEntries.filter(entry => !entry.missing).length;
  const missingCount = savedEntries.length - readyCount;
  const counts = { all: savedEntries.length, ready: readyCount, missing: missingCount };
  for (const button of filterButtons) {
    const key = button.dataset.filter;
    const label = key === "all" ? "All" : key === "ready" ? "Ready" : "Missing";
    button.textContent = `${label} (${counts[key]})`;
    const active = activeFilter === key;
    button.classList.toggle("is-active", active);
    button.setAttribute("aria-pressed", String(active));
  }

  const visible = savedEntries.filter(entry => {
    if (activeFilter === "ready") return !entry.missing;
    if (activeFilter === "missing") return entry.missing;
    return true;
  });

  libraryList.replaceChildren();
  for (const entry of visible) {
    const card = document.createElement("li");
    card.className = "library-card";

    const poster = document.createElement("div");
    poster.className = `card-poster${entry.missing ? " is-missing" : ""}`;
    const posterBadge = document.createElement("span");
    posterBadge.className = "card-poster-badge";
    posterBadge.append(createIcon("M6.5 4.8L15 10l-8.5 5.2V4.8z"));
    const posterTag = document.createElement("span");
    posterTag.className = "card-poster-tag";
    posterTag.textContent = entry.pair.toUpperCase();
    poster.append(posterBadge, posterTag);

    const body = document.createElement("div");
    body.className = "card-body";
    const statusRow = document.createElement("div");
    statusRow.className = "card-status-row";
    const chip = document.createElement("span");
    chip.className = `status-chip ${entry.missing ? "is-missing" : "is-ready"}`;
    chip.textContent = entry.missing ? "Moved · Relink" : "Ready";
    statusRow.append(chip);

    const title = document.createElement("strong");
    title.className = "card-title";
    title.textContent = entry.name;

    const pair = document.createElement("span");
    pair.className = "card-pair";
    pair.textContent = entry.pair.split("-").map(languageName).join(" → ");

    body.append(statusRow, title, pair);

    const actions = document.createElement("div");
    actions.className = "card-actions";

    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "danger-button";
    remove.textContent = "Delete";
    remove.disabled = choose.disabled;
    remove.setAttribute("aria-label", `Delete saved captions for ${entry.name}`);
    remove.addEventListener("click", () => {
      pendingDelete = entry;
      deleteDialog.returnValue = "";
      deleteDescription.textContent = `Remove the saved captions for ${entry.name} from CaptionFloat? Your original video will stay on disk.`;
      deleteDialog.showModal();
    });

    const action = document.createElement("button");
    action.type = "button";
    action.className = entry.missing ? "secondary-button" : "primary-button";
    action.textContent = entry.missing ? "Locate video" : "Open in Player";
    action.disabled = choose.disabled;
    action.setAttribute("aria-label", `${action.textContent} ${entry.name}`);
    action.addEventListener("click", () => openSaved(entry));

    actions.append(remove, action);
    card.append(poster, body, actions);
    libraryList.append(card);
  }

  if (!savedEntries.length) {
    libraryStatus.textContent = "Videos appear here after you generate captions.";
  } else if (!visible.length) {
    libraryStatus.textContent = "No saved videos match this filter.";
  } else {
    libraryStatus.textContent = "";
  }
}

for (const button of filterButtons) {
  button.addEventListener("click", () => {
    activeFilter = button.dataset.filter;
    renderLibrary();
  });
}

async function refreshLibrary() {
  try {
    savedEntries = await invoke("list_saved_videos");
    renderLibrary();
  } catch (error) {
    libraryStatus.textContent = `Could not load saved videos. ${error}`;
  }
}

async function initialize() {
  setBusy(true);
  try {
    languages = await invoke("supported_languages");
    const sourceCodes = Object.keys(languages.speech_to_translation_source);
    const targetCodes = languages.subtitle_targets;
    for (const [picker, codes, defaultCode] of [
      [sourceLanguage, sourceCodes, "es"],
      [targetLanguage, targetCodes, "en"],
    ]) {
      const options = codes.map(code => [code, languageName(code)]);
      options.sort((a, b) => a[1].localeCompare(b[1]));
      picker.replaceChildren(...options.map(([code, name]) => new Option(name, code)));
      picker.value = defaultCode;
    }
    updateLanguageMeta();
    await Promise.all([refreshLibrary(), ...(!isWindows ? [refreshDownloads()] : [])]);
  } catch (error) {
    languages = undefined;
    status.textContent = `Could not load available languages. ${error}`;
  } finally {
    setBusy(false);
  }
}

initialize();

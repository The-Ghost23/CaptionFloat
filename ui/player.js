const { invoke, convertFileSrc } = window.__TAURI__.core;
const choose = document.querySelector("#choose");
const generate = document.querySelector("#generate");
const cancel = document.querySelector("#cancel");
const sourceLanguage = document.querySelector("#source-language");
const targetLanguage = document.querySelector("#target-language");
const status = document.querySelector("#status");
const languageNote = document.querySelector("#language-note");
const progress = document.querySelector("#progress");
const player = document.querySelector("#player");
const video = document.querySelector("#video");
const fullscreen = document.querySelector("#fullscreen");
const libraryStatus = document.querySelector("#library-status");
const libraryList = document.querySelector("#library-list");
const deleteDialog = document.querySelector("#delete-dialog");
const deleteDescription = document.querySelector("#delete-description");
let pendingDelete;
const languageNames = new Intl.DisplayNames(["en"], { type: "language" });
let languages;
function languageName(code) {
  if (code === "bn") return "Bengali (Bangla)";
  return languageNames.of(code === "jw" ? "jv" : code);
}
const track = video.addTextTrack("subtitles", "CaptionFloat");
let selection;

video.addEventListener("error", () => {
  if (video.getAttribute("src")) {
    status.textContent = "Captions are ready, but macOS could not play this format. Try an H.264/AAC MP4.";
  }
});

async function setFullscreen(active) {
  try {
    await invoke("set_player_fullscreen", { active });
    document.body.classList.toggle("player-fullscreen", active);
    fullscreen.setAttribute("aria-pressed", String(active));
    fullscreen.textContent = active ? "Exit full screen" : "Full screen";
    if (!active) fullscreen.focus();
  } catch (error) {
    status.textContent = String(error);
  }
}

fullscreen.addEventListener("click", () => {
  if (video.error || !video.getAttribute("src")) return;
  setFullscreen(!document.body.classList.contains("player-fullscreen"));
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && document.body.classList.contains("player-fullscreen")) {
    setFullscreen(false);
  }
});

function clearPlayer() {
  track.mode = "hidden";
  for (const cue of Array.from(track.cues ?? [])) track.removeCue(cue);
  video.pause();
  video.removeAttribute("src");
  video.load();
  player.hidden = true;
}

function setBusy(busy) {
  choose.disabled = busy;
  sourceLanguage.disabled = targetLanguage.disabled = busy || !languages;
  generate.disabled = busy || !selection || !languages;
  for (const button of libraryList.querySelectorAll("button")) button.disabled = busy;
}

choose.addEventListener("click", async () => {
  setBusy(true);
  try {
    const chosen = await invoke("choose_video");
    if (!chosen) return;
    selection = chosen;
    clearPlayer();
    status.textContent = `Selected ${selection[0]}. Generate captions when you're ready.`;
  } catch (error) {
    status.textContent = String(error);
  } finally {
    setBusy(false);
  }
});

function updateLanguageNote() {
  const experimental = sourceLanguage.value === "kn" && ["ko", "vi"].includes(targetLanguage.value);
  languageNote.hidden = !experimental;
  languageNote.textContent = experimental
    ? "Experimental pair. Translation may miss or change details."
    : "";
}

for (const picker of [sourceLanguage, targetLanguage]) {
  picker.addEventListener("change", () => {
    clearPlayer();
    updateLanguageNote();
    if (selection) status.textContent = "Generate captions for the new language pair.";
  });
}

function showCaptions(captions, message = "Captions are ready. Press Play or seek anywhere in the video.") {
  const originalCount = captions.filter(cue => cue.sourceFallback).length;
  for (const { start, end, text, sourceFallback } of captions) {
    const label = sourceFallback ? `[Original] ${text}` : text;
    const plainText = label.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
    track.addCue(new VTTCue(start, end, plainText));
  }
  track.mode = "showing";
  video.src = convertFileSrc(selection[1]);
  player.hidden = false;
  status.textContent = originalCount
    ? `${message} ${originalCount} of ${captions.length} captions show the original transcript because translation failed.`
    : message;
}

cancel.addEventListener("click", async () => {
  cancel.disabled = true;
  try {
    await invoke("cancel_processing");
  } catch (error) {
    status.textContent = String(error);
    cancel.disabled = false;
  }
});

generate.addEventListener("click", async () => {
  clearPlayer();
  setBusy(true);
  progress.hidden = false;
  status.textContent = "Opening video…";
  try {
    await invoke("start_processing", { pair: `${sourceLanguage.value}-${targetLanguage.value}` });
    cancel.disabled = false;
    cancel.hidden = false;
    while (true) {
      const [state, message, saveWarning] = await invoke("processing_status");
      if (state === "ready") {
        showCaptions(JSON.parse(message));
        if (saveWarning) {
          status.textContent += ` Could not save them: ${saveWarning}`;
        }
        await refreshLibrary();
        break;
      }
      if (state === "failed") throw new Error(message);
      status.textContent = message;
      if (state === "saving") cancel.disabled = true;
      if (state === "canceled") break;
      await new Promise(resolve => setTimeout(resolve, 120));
    }
  } catch (error) {
    status.textContent = `Could not generate captions. ${error.message ?? error}`;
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
    [sourceLanguage.value, targetLanguage.value] = result.pair.split("-");
    updateLanguageNote();
    showCaptions(result.captions, `Saved captions loaded for ${result.name}. Press Play to watch.`);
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
  if (!entry || deleteDialog.returnValue !== "delete") return;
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

async function refreshLibrary() {
  try {
    const entries = await invoke("list_saved_videos");
    libraryList.replaceChildren();
    for (const entry of entries) {
      const row = document.createElement("li");
      const details = document.createElement("span");
      const title = document.createElement("strong");
      title.textContent = entry.name;
      const language = document.createElement("small");
      language.textContent = entry.pair.split("-").map(languageName).join(" → ");
      details.append(title, language);
      const action = document.createElement("button");
      action.textContent = entry.missing ? "Locate video" : "Open";
      action.disabled = choose.disabled;
      action.setAttribute("aria-label", `${action.textContent} ${entry.name}`);
      action.addEventListener("click", () => openSaved(entry));
      const remove = document.createElement("button");
      remove.className = "delete-button";
      remove.textContent = "Delete";
      remove.disabled = choose.disabled;
      remove.setAttribute("aria-label", `Delete saved captions for ${entry.name}`);
      remove.addEventListener("click", () => {
        pendingDelete = entry;
        deleteDialog.returnValue = "";
        deleteDescription.textContent = `Remove the saved captions for ${entry.name} from CaptionFloat? Your original video will stay on disk.`;
        deleteDialog.showModal();
      });
      const actions = document.createElement("div");
      actions.className = "library-actions";
      actions.append(action, remove);
      row.append(details, actions);
      libraryList.append(row);
    }
    libraryStatus.textContent = entries.length
      ? ""
      : "Videos appear here after you generate captions.";
  } catch (error) {
    libraryStatus.textContent = `Could not load saved videos. ${error}`;
  }
}

async function initialize() {
  setBusy(true);
  try {
    languages = await invoke("supported_languages");
    for (const [picker, codes, defaultCode] of [
      [sourceLanguage, Object.keys(languages.speech_to_translation_source), "es"],
      [targetLanguage, languages.subtitle_targets, "en"],
    ]) {
      const options = codes.map(code => [code, languageName(code)]);
      options.sort((a, b) => a[1].localeCompare(b[1]));
      picker.replaceChildren(...options.map(([code, name]) => new Option(name, code)));
      picker.value = defaultCode;
    }
    updateLanguageNote();
    await refreshLibrary();
  } catch (error) {
    languages = undefined;
    status.textContent = `Could not load available languages. ${error}`;
  } finally {
    setBusy(false);
  }
}

initialize();

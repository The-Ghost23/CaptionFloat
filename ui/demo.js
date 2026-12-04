const clip = document.querySelector("#clip");
const prepare = document.querySelector("#prepare");
const status = document.querySelector("#status");
const audio = document.querySelector("#audio");
const cue = document.querySelector("#cue");
let captions = [];
let frame;

function updateCue() {
  const active = captions.find(({ start, end }) =>
    start <= audio.currentTime && audio.currentTime < end
  );
  cue.textContent = !audio.ended && active ? active.text : "";
}

function tick() {
  updateCue();
  if (!audio.paused && !audio.ended) frame = requestAnimationFrame(tick);
}

audio.addEventListener("play", () => {
  cancelAnimationFrame(frame);
  tick();
});
for (const event of ["pause", "ended", "seeking", "timeupdate"]) {
  audio.addEventListener(event, updateCue);
}

function reset() {
  captions = [];
  audio.pause();
  audio.removeAttribute("src");
  audio.load();
  audio.hidden = true;
  cue.textContent = "";
}

clip.addEventListener("change", () => {
  reset();
  status.textContent = "Generate captions, then press Play.";
});

prepare.addEventListener("click", async () => {
  reset();
  const selected = clip.value;
  prepare.disabled = clip.disabled = startLive.disabled = true;
  status.textContent = "Generating captions on this Mac…";
  try {
    const result = await window.__TAURI__.core.invoke("demo_captions", { clip: selected });
    captions = JSON.parse(result);
    audio.src = `demo/${selected}.wav`;
    audio.hidden = false;
    status.textContent = "Captions ready. Press Play to watch them follow the audio.";
  } catch (error) {
    status.textContent = String(error);
  } finally {
    prepare.disabled = clip.disabled = startLive.disabled = false;
  }
});

const checkAudio = document.querySelector("#check-audio");
const captureStatus = document.querySelector("#capture-status");

checkAudio.addEventListener("click", async () => {
  checkAudio.disabled = startLive.disabled = true;
  captureStatus.textContent = "Select an app, then keep its audio playing for five seconds.";
  try {
    captureStatus.textContent = await window.__TAURI__.core.invoke("check_app_audio");
  } catch (error) {
    captureStatus.textContent = String(error);
  } finally {
    checkAudio.disabled = startLive.disabled = false;
  }
});

const startLive = document.querySelector("#start-live");
const stopLive = document.querySelector("#stop-live");
const invoke = (...args) => window.__TAURI__.core.invoke(...args);
let liveSession = 0;

function setLive(active) {
  startLive.disabled = checkAudio.disabled = prepare.disabled = clip.disabled = active;
  stopLive.disabled = !active;
}

async function pollLive(session) {
  if (session !== liveSession) return;
  try {
    const [message, caption, ended] = await invoke("live_poll");
    if (session !== liveSession) return;
    captureStatus.textContent = message;
    cue.textContent = ended ? "" : caption;
    if (ended) setLive(false);
    else setTimeout(() => pollLive(session), 80);
  } catch (error) {
    if (session !== liveSession) return;
    await invoke("live_stop").catch(() => {});
    if (session !== liveSession) return;
    captureStatus.textContent = String(error);
    setLive(false);
  }
}

startLive.addEventListener("click", async () => {
  reset();
  const session = ++liveSession;
  setLive(true);
  captureStatus.textContent = "Opening the macOS app picker…";
  try {
    await invoke("live_start", { pair: clip.value });
    pollLive(session);
  } catch (error) {
    if (session === liveSession) {
      captureStatus.textContent = String(error);
      setLive(false);
    }
  }
});

stopLive.addEventListener("click", async () => {
  ++liveSession;
  stopLive.disabled = true;
  cue.textContent = "";
  try {
    await invoke("live_stop");
    captureStatus.textContent = "Stopped.";
  } catch (error) {
    captureStatus.textContent = String(error);
  } finally {
    setLive(false);
  }
});

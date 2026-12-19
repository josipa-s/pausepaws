import { ANIMALS, RANDOM_ANIMAL } from "./animals.js";
import { formatClock, invoke, must, spriteBottomGap } from "./shared.js";
import {
  DEFAULT_SOUND,
  SOUND_OPTIONS,
  SOUND_VOLUME,
  findSound,
} from "./sounds.js";

interface Settings {
  animal: string;
  interval_minutes: number;
  break_seconds: number;
  autostart: boolean;
  sound: string;
  schema_version: number;
}

interface Status {
  paused: boolean;
  break_in_progress: boolean;
  seconds_until_next_break: number | null;
}

interface PetOption {
  id: string;
  label: string;
  frames: number;
  folder: string;
}

const RANDOM_OPTION: PetOption = {
  id: RANDOM_ANIMAL,
  label: "Random",
  frames: 3,
  folder: "Panda",
};

const PET_OPTIONS: readonly PetOption[] = [
  RANDOM_OPTION,
  ...ANIMALS.map((animal) => ({
    id: animal.id,
    label: animal.label,
    frames: animal.frames,
    folder: animal.id,
  })),
];

const DEFAULT_SETTINGS: Settings = {
  animal: RANDOM_ANIMAL,
  interval_minutes: 20,
  break_seconds: 20,
  autostart: false,
  sound: DEFAULT_SOUND,
  schema_version: 1,
};

const SAVE_DEBOUNCE_MS = 200;
const HOVER_FRAME_MS = 125;
const STATUS_REFRESH_MS = 1000;

const versionEl = must<HTMLElement>("#app-version");
const petPicker = must<HTMLDivElement>("#pet-picker");
const soundOptions = must<HTMLDivElement>("#sound-options");
const intervalSlider = must<HTMLInputElement>("#interval");
const intervalValue = must<HTMLOutputElement>("#interval-value");
const breakSlider = must<HTMLInputElement>("#break-seconds");
const breakValue = must<HTMLOutputElement>("#break-seconds-value");
const autostartToggle = must<HTMLInputElement>("#autostart");
const previewButton = must<HTMLButtonElement>("#preview-break");
const pauseButton = must<HTMLButtonElement>("#toggle-pause");
const quitButton = must<HTMLButtonElement>("#quit");
const statusPill = must<HTMLDivElement>("#status-pill");
const statusLabel = must<HTMLSpanElement>("#status-label");
const statusText = must<HTMLSpanElement>("#status-text");
const heroPet = must<HTMLImageElement>("#hero-pet");
const heroPetName = must<HTMLSpanElement>("#hero-pet-name");

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
const petCards = new Map<string, HTMLButtonElement>();
const soundCards = new Map<string, HTMLButtonElement>();

let settings: Settings = { ...DEFAULT_SETTINGS };
let saveTimer: number | undefined;
let statusTimer: number | undefined;
let previewAudio: HTMLAudioElement | undefined;
let paused = false;
// Which buddy the hero shows while "Random" is picked, and the card hovering now.
let featuredRandom: PetOption = RANDOM_OPTION;
let heroPreview: PetOption | undefined;

function frameUrl(folder: string, frameIndex: number): string {
  return `sprites/${folder}/${folder}_${frameIndex + 1}.png`;
}

function pickFeaturedRandom(): void {
  const animal = ANIMALS[Math.floor(Math.random() * ANIMALS.length)];
  if (animal) {
    featuredRandom = {
      id: RANDOM_ANIMAL,
      label: RANDOM_OPTION.label,
      frames: animal.frames,
      folder: animal.id,
    };
  }
}

function heroOption(): PetOption {
  if (heroPreview) {
    return heroPreview;
  }
  if (settings.animal === RANDOM_ANIMAL) {
    return featuredRandom;
  }
  return PET_OPTIONS.find((option) => option.id === settings.animal) ?? featuredRandom;
}

let heroRenderToken = 0;

function renderHero(): void {
  const option = heroOption();
  const url = frameUrl(option.folder, 0);
  heroPet.src = url;
  heroPetName.textContent = option.label;
  // Rest the visible feet on the sill, ignoring transparent sprite padding.
  const token = ++heroRenderToken;
  void spriteBottomGap(url, heroPet.offsetWidth, heroPet.offsetHeight).then(
    (gap) => {
      if (token === heroRenderToken) {
        heroPet.style.bottom = `${-gap}px`;
      }
    },
  );
}

function previewHero(option: PetOption): void {
  heroPreview = option.id === RANDOM_ANIMAL ? featuredRandom : option;
  renderHero();
}

function clearHeroPreview(): void {
  heroPreview = undefined;
  renderHero();
}

function hopHero(): void {
  heroPet.classList.remove("is-hopping");
  void heroPet.offsetWidth;
  heroPet.classList.add("is-hopping");
}

function preloadSprites(): void {
  for (const option of PET_OPTIONS) {
    for (let index = 0; index < option.frames; index += 1) {
      const image = new Image();
      image.src = frameUrl(option.folder, index);
    }
  }
}

function createPetCard(option: PetOption): HTMLButtonElement {
  const card = document.createElement("button");
  card.type = "button";
  card.className = "pet-card";
  card.dataset.animal = option.id;
  card.setAttribute("role", "radio");
  card.setAttribute("aria-checked", "false");
  card.setAttribute("aria-label", option.label);

  const thumb = document.createElement("img");
  thumb.className = "pet-thumb";
  thumb.src = frameUrl(option.folder, 0);
  thumb.alt = "";
  thumb.width = 52;
  thumb.height = 45;
  thumb.draggable = false;

  const name = document.createElement("span");
  name.className = "pet-name";
  name.textContent = option.label;

  const check = document.createElement("span");
  check.className = "pet-check";
  check.setAttribute("aria-hidden", "true");
  check.textContent = "\u2713";

  card.append(thumb, name, check);

  let frameTimer: number | undefined;
  let frameIndex = 0;

  const stopFrames = (): void => {
    if (frameTimer !== undefined) {
      window.clearInterval(frameTimer);
      frameTimer = undefined;
    }
    frameIndex = 0;
    thumb.src = frameUrl(option.folder, 0);
  };

  const startFrames = (): void => {
    if (reduceMotion.matches || option.frames < 2 || frameTimer !== undefined) {
      return;
    }
    frameTimer = window.setInterval(() => {
      frameIndex = (frameIndex + 1) % option.frames;
      thumb.src = frameUrl(option.folder, frameIndex);
    }, HOVER_FRAME_MS);
  };

  card.addEventListener("pointerenter", () => {
    previewHero(option);
    startFrames();
  });
  card.addEventListener("pointerleave", () => {
    clearHeroPreview();
    stopFrames();
  });
  card.addEventListener("focus", () => {
    previewHero(option);
    startFrames();
  });
  card.addEventListener("blur", () => {
    clearHeroPreview();
    stopFrames();
  });
  card.addEventListener("click", () => {
    selectAnimal(option.id);
  });

  return card;
}

function buildPetPicker(): void {
  for (const option of PET_OPTIONS) {
    const card = createPetCard(option);
    petCards.set(option.id, card);
    petPicker.append(card);
  }
}

function renderAnimalSelection(): void {
  for (const [animalId, card] of petCards) {
    const selected = animalId === settings.animal;
    card.classList.toggle("is-selected", selected);
    card.setAttribute("aria-checked", String(selected));
  }
}

function selectAnimal(animalId: string): void {
  if (settings.animal === animalId) {
    return;
  }
  settings.animal = animalId;
  if (animalId === RANDOM_ANIMAL) {
    pickFeaturedRandom();
  }
  renderAnimalSelection();
  renderHero();
  hopHero();
  scheduleSave();
}

function stopPreview(): void {
  if (previewAudio !== undefined) {
    previewAudio.pause();
    previewAudio.currentTime = 0;
    previewAudio = undefined;
  }
}

function previewSound(soundId: string): void {
  stopPreview();
  const file = findSound(soundId)?.file;
  if (!file) {
    return;
  }
  const audio = new Audio(file);
  audio.volume = SOUND_VOLUME;
  previewAudio = audio;
  void audio.play().catch((error) => {
    console.error("sound preview failed", error);
  });
}

function buildSoundPicker(): void {
  for (const option of SOUND_OPTIONS) {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "sound-card";
    card.dataset.sound = option.id;
    card.setAttribute("role", "radio");
    card.setAttribute("aria-checked", "false");
    card.textContent = option.label;
    card.title = `${option.detail} (click to preview)`;
    card.addEventListener("click", () => {
      selectSound(option.id);
    });
    soundCards.set(option.id, card);
    soundOptions.append(card);
  }
}

function renderSoundSelection(): void {
  for (const [soundId, card] of soundCards) {
    const selected = soundId === settings.sound;
    card.classList.toggle("is-selected", selected);
    card.setAttribute("aria-checked", String(selected));
  }
}

function selectSound(soundId: string): void {
  const changed = settings.sound !== soundId;
  settings.sound = soundId;
  renderSoundSelection();
  previewSound(soundId);
  if (changed) {
    scheduleSave();
  }
}

function updateSliderFill(slider: HTMLInputElement): void {
  const min = Number(slider.min);
  const max = Number(slider.max);
  const value = Number(slider.value);
  const percent = max > min ? ((value - min) / (max - min)) * 100 : 0;
  slider.style.setProperty("--fill", `${percent}%`);
}

function renderSliders(): void {
  intervalSlider.value = String(settings.interval_minutes);
  intervalValue.textContent = `${settings.interval_minutes} min`;
  updateSliderFill(intervalSlider);
  breakSlider.value = String(settings.break_seconds);
  breakValue.textContent = `${settings.break_seconds} s`;
  updateSliderFill(breakSlider);
  autostartToggle.checked = settings.autostart;
}

function applySettings(next: Settings): void {
  settings = { ...next };
  renderAnimalSelection();
  renderSoundSelection();
  renderSliders();
  renderHero();
}

async function saveSettings(): Promise<void> {
  const payload = { ...settings };
  try {
    await invoke<Settings>("save_settings", { settings: payload });
  } catch (error) {
    console.error("save_settings failed", error);
  }
}

function scheduleSave(): void {
  if (saveTimer !== undefined) {
    window.clearTimeout(saveTimer);
  }
  saveTimer = window.setTimeout(() => {
    saveTimer = undefined;
    void saveSettings();
  }, SAVE_DEBOUNCE_MS);
}

function flushPendingSave(): void {
  if (saveTimer === undefined) {
    return;
  }
  window.clearTimeout(saveTimer);
  saveTimer = undefined;
  void saveSettings();
}

function renderStatus(status: Status): void {
  paused = status.paused;
  statusPill.classList.remove("is-running", "is-paused", "is-break", "is-soon");
  statusLabel.hidden = true;
  statusLabel.textContent = "";

  if (status.break_in_progress) {
    statusPill.classList.add("is-break");
    statusText.textContent = "Break in progress";
  } else if (status.paused) {
    statusPill.classList.add("is-paused");
    statusText.textContent = "Paused";
  } else if (status.seconds_until_next_break !== null) {
    statusPill.classList.add("is-running");
    statusLabel.hidden = false;
    statusLabel.textContent = "Next break in";
    statusText.textContent = formatClock(status.seconds_until_next_break);
  } else {
    statusPill.classList.add("is-soon");
    statusText.textContent = "Next break soon";
  }

  pauseButton.textContent = paused ? "Resume" : "Pause";
}

async function refreshStatus(): Promise<void> {
  try {
    const status = await invoke<Status>("get_status");
    renderStatus(status);
  } catch (error) {
    console.error("get_status failed", error);
  }
}

function startStatusUpdates(): void {
  if (statusTimer !== undefined) {
    return;
  }
  statusTimer = window.setInterval(() => {
    if (document.visibilityState === "visible") {
      void refreshStatus();
    }
  }, STATUS_REFRESH_MS);
}

function stopStatusUpdates(): void {
  if (statusTimer !== undefined) {
    window.clearInterval(statusTimer);
    statusTimer = undefined;
  }
}

async function showVersion(): Promise<void> {
  try {
    versionEl.textContent = await window.__TAURI__.app.getVersion();
  } catch {
    // Keep the placeholder version if the API is unavailable.
  }
}

async function loadSettings(): Promise<void> {
  try {
    const loaded = await invoke<Settings>("get_settings");
    applySettings(loaded);
  } catch (error) {
    console.error("get_settings failed", error);
    applySettings(DEFAULT_SETTINGS);
  }
}

intervalSlider.addEventListener("input", () => {
  settings.interval_minutes = Number(intervalSlider.value);
  intervalValue.textContent = `${settings.interval_minutes} min`;
  updateSliderFill(intervalSlider);
  scheduleSave();
});

breakSlider.addEventListener("input", () => {
  settings.break_seconds = Number(breakSlider.value);
  breakValue.textContent = `${settings.break_seconds} s`;
  updateSliderFill(breakSlider);
  scheduleSave();
});

autostartToggle.addEventListener("change", () => {
  settings.autostart = autostartToggle.checked;
  scheduleSave();
});

previewButton.addEventListener("click", () => {
  void (async () => {
    try {
      await invoke("preview_break");
      await refreshStatus();
    } catch (error) {
      console.error("preview_break failed", error);
    }
  })();
});

pauseButton.addEventListener("click", () => {
  void (async () => {
    try {
      await invoke("set_paused", { paused: !paused });
      await refreshStatus();
    } catch (error) {
      console.error("set_paused failed", error);
    }
  })();
});

quitButton.addEventListener("click", () => {
  void invoke("quit_app").catch((error) => {
    console.error("quit_app failed", error);
  });
});

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") {
    void refreshStatus();
    startStatusUpdates();
  } else {
    stopStatusUpdates();
  }
});

window.addEventListener("resize", () => {
  renderHero();
});

window.addEventListener("pagehide", () => {
  stopStatusUpdates();
  stopPreview();
  flushPendingSave();
});

pickFeaturedRandom();
buildPetPicker();
buildSoundPicker();
preloadSprites();
renderHero();
renderSliders();
void showVersion();
void loadSettings();
void refreshStatus();
startStatusUpdates();

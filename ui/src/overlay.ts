import { findAnimal } from "./animals.js";
import { pickDoneMessage, pickPromptMessage } from "./messages.js";
import { invoke, must, spriteBottomGap } from "./shared.js";
import { SOUND_VOLUME, findSound } from "./sounds.js";

interface BreakInfo {
  animal: string;
  break_seconds: number;
  sound: string;
  bottom_inset: number;
}

interface HitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

type Phase =
  | "loading"
  | "walking-in"
  | "waiting"
  | "counting"
  | "nice"
  | "walking-off"
  | "done";

const WALK_SPEED_PX_PER_SECOND = 220;
const WALK_IN_MIN_MS = 1500;
const WALK_IN_MAX_MS = 4000;
const WALK_OFF_MIN_MS = 1200;
const WALK_OFF_MAX_MS = 4000;
const FRAME_INTERVAL_MS = 125;
const HIT_PADDING_PX = 8;
const AUTO_DISMISS_MS = 5 * 60 * 1000;
const NICE_DELAY_MS = 500;
const LAST_PROMPT_KEY = "pausepaws.lastPromptMessage";
const LAST_DONE_KEY = "pausepaws.lastDoneMessage";

const pet = must<HTMLDivElement>("#pet");
const petFrame = must<HTMLDivElement>("#pet-frame");
const petImage = must<HTMLImageElement>("#pet-image");
const bubble = must<HTMLElement>("#bubble");
const promptView = must<HTMLDivElement>("#prompt-view");
const countdownView = must<HTMLDivElement>("#countdown-view");
const niceView = must<HTMLDivElement>("#nice-view");
const promptText = must<HTMLParagraphElement>("#prompt-text");
const niceText = must<HTMLSpanElement>("#nice-text");
const startButton = must<HTMLButtonElement>("#start-button");
const countdownValue = must<HTMLSpanElement>("#countdown-value");
const progressBar = must<HTMLDivElement>("#progress-bar");

let phase: Phase = "loading";
let breakSeconds = 20;
let currentAnimalId = "Panda";
let currentAnimalFlies = false;
let completionSound = "chime";
let frameUrls: string[] = [];
let frameIndex = 0;
let frameTimer: number | undefined;
let autoDismissTimer: number | undefined;
let petX = 0;
let walkingOff = false;

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function preloadImage(url: string): Promise<boolean> {
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () => resolve(true);
    image.onerror = () => resolve(false);
    image.src = url;
  });
}

async function preloadFrames(animalId: string): Promise<string[]> {
  const animal = findAnimal(animalId);
  const folder = animal?.id ?? "Panda";
  const frameCount = animal?.frames ?? 3;
  const urls = Array.from(
    { length: frameCount },
    (_, index) => `sprites/${folder}/${folder}_${index + 1}.png`,
  );
  const loaded = await Promise.all(urls.map(preloadImage));
  const available = urls.filter((_, index) => loaded[index]);
  return available.length > 0 ? available : urls.slice(0, 1);
}

function setFrame(index: number): void {
  const url = frameUrls[index];
  if (url) {
    petImage.src = url;
  }
}

function stopFrames(): void {
  if (frameTimer !== undefined) {
    window.clearInterval(frameTimer);
    frameTimer = undefined;
  }
  frameIndex = 0;
  setFrame(0);
}

// Cycle the sprite while moving; winged pets also keep flapping in place.
// Ground pets are stopped by the caller once they finish walking in.
function startFrames(): void {
  if (frameTimer !== undefined || frameUrls.length < 2) {
    return;
  }
  frameTimer = window.setInterval(() => {
    frameIndex = (frameIndex + 1) % frameUrls.length;
    setFrame(frameIndex);
  }, FRAME_INTERVAL_MS);
}

async function walkTo(targetX: number, durationMs: number): Promise<void> {
  startFrames();
  pet.classList.remove("bobbing");
  pet.style.transition = "none";
  pet.style.transform = `translateX(${petX}px)`;
  await nextFrame();
  pet.style.transition = `transform ${durationMs}ms linear`;
  pet.style.transform = `translateX(${targetX}px)`;
  petX = targetX;
  await delay(durationMs + 40);
  pet.style.transition = "none";
}

async function sendHitRect(rect: HitRect): Promise<void> {
  try {
    await invoke("overlay_hit_rect", {
      x: rect.x,
      y: rect.y,
      width: rect.width,
      height: rect.height,
    });
  } catch (error) {
    console.error("overlay_hit_rect failed", error);
  }
}

function unionHitRect(): HitRect {
  const petRect = petFrame.getBoundingClientRect();
  const bubbleRect = bubble.getBoundingClientRect();
  const left = Math.min(petRect.left, bubbleRect.left) - HIT_PADDING_PX;
  const top = Math.min(petRect.top, bubbleRect.top) - HIT_PADDING_PX;
  const right = Math.max(petRect.right, bubbleRect.right) + HIT_PADDING_PX;
  const bottom = Math.max(petRect.bottom, bubbleRect.bottom) + HIT_PADDING_PX;
  return { x: left, y: top, width: right - left, height: bottom - top };
}

function clearAutoDismissTimer(): void {
  if (autoDismissTimer !== undefined) {
    window.clearTimeout(autoDismissTimer);
    autoDismissTimer = undefined;
  }
}

function readLastMessage(key: string): string | undefined {
  try {
    return window.localStorage.getItem(key) ?? undefined;
  } catch {
    return undefined;
  }
}

function writeLastMessage(key: string, id: string): void {
  try {
    window.localStorage.setItem(key, id);
  } catch {
    // Storage is optional; a random message still shows without it.
  }
}

function playCompletionSound(): void {
  const file = findSound(completionSound)?.file;
  if (!file) {
    return;
  }
  const audio = new Audio(file);
  audio.volume = SOUND_VOLUME;
  void audio.play().catch((error) => {
    console.error("completion sound failed", error);
  });
}

function showPrompt(): void {
  const message = pickPromptMessage(
    currentAnimalId,
    new Date().getHours(),
    readLastMessage(LAST_PROMPT_KEY),
  );
  promptText.textContent = message.text;
  writeLastMessage(LAST_PROMPT_KEY, message.id);
  promptView.hidden = false;
  countdownView.hidden = true;
  niceView.hidden = true;
  bubble.hidden = false;
}

async function runCountdown(seconds: number): Promise<void> {
  const totalMs = seconds * 1000;
  const deadline = performance.now() + totalMs;
  countdownValue.textContent = String(seconds);
  progressBar.style.transform = "scaleX(1)";

  await new Promise<void>((resolve) => {
    const tick = (): void => {
      const remaining = deadline - performance.now();
      if (remaining <= 0) {
        countdownValue.textContent = "0";
        progressBar.style.transform = "scaleX(0)";
        resolve();
        return;
      }
      // Step the bar once per second with the number so the overlay does not
      // repaint continuously for the whole countdown.
      progressBar.style.transform = `scaleX(${clamp(remaining / totalMs, 0, 1)})`;
      const wholeSeconds = Math.ceil(remaining / 1000);
      countdownValue.textContent = String(wholeSeconds);
      const untilNext = remaining - (wholeSeconds - 1) * 1000;
      window.setTimeout(tick, Math.max(untilNext, 1));
    };
    tick();
  });

  if (phase !== "counting") {
    return;
  }
  phase = "nice";
  countdownView.hidden = true;
  const done = pickDoneMessage(readLastMessage(LAST_DONE_KEY));
  niceText.textContent = done.text;
  writeLastMessage(LAST_DONE_KEY, done.id);
  niceView.hidden = false;
  playCompletionSound();
  await delay(NICE_DELAY_MS);
  if (phase !== "nice") {
    return;
  }
  await walkOff("completed");
}

async function walkOff(reason: string): Promise<void> {
  if (walkingOff) {
    return;
  }
  walkingOff = true;
  phase = "walking-off";
  clearAutoDismissTimer();
  bubble.hidden = true;
  pet.classList.remove("bobbing");
  await sendHitRect({ x: 0, y: 0, width: 0, height: 0 });

  const targetX = window.innerWidth + petFrame.offsetWidth + 16;
  const distance = targetX - petX;
  const duration = clamp(
    (distance / WALK_SPEED_PX_PER_SECOND) * 1000,
    WALK_OFF_MIN_MS,
    WALK_OFF_MAX_MS,
  );
  await walkTo(targetX, duration);
  stopFrames();
  phase = "done";
  try {
    await invoke("overlay_finished", { reason });
  } catch (error) {
    console.error("overlay_finished failed", error);
  }
}

async function autoDismiss(): Promise<void> {
  if (phase !== "waiting") {
    return;
  }
  autoDismissTimer = undefined;
  phase = "walking-off";
  await walkOff("dismissed");
}

function onStartClick(): void {
  if (phase !== "waiting") {
    return;
  }
  phase = "counting";
  startButton.disabled = true;
  clearAutoDismissTimer();
  void invoke("overlay_started").catch((error) => {
    console.error("overlay_started failed", error);
  });
  promptView.hidden = true;
  countdownView.hidden = false;
  niceView.hidden = true;
  void runCountdown(breakSeconds);
}

async function boot(): Promise<void> {
  try {
    const info = await invoke<BreakInfo>("overlay_ready");
    breakSeconds = info.break_seconds;
    completionSound = info.sound;
    const chosenAnimal = findAnimal(info.animal);
    currentAnimalId = chosenAnimal?.id ?? "Panda";
    currentAnimalFlies = chosenAnimal?.flying ?? false;
    frameUrls = await preloadFrames(currentAnimalId);
    // Rest the pet's visible feet on the taskbar's top edge: lift by the
    // work-area inset, then drop by the sprite's transparent bottom padding.
    const restFrame = frameUrls[0];
    const gap = restFrame
      ? await spriteBottomGap(restFrame, petFrame.offsetWidth, petFrame.offsetHeight)
      : 0;
    pet.style.bottom = `${info.bottom_inset - gap}px`;
    setFrame(0);

    const petWidth = petFrame.offsetWidth;
    const startX = -petWidth - 16;
    const stopRatio = 0.25 + Math.random() * 0.4;
    const stopX = window.innerWidth * stopRatio;
    petX = startX;
    pet.style.transition = "none";
    pet.style.transform = `translateX(${startX}px)`;
    pet.classList.add("is-visible");

    const distance = stopX - startX;
    const duration = clamp(
      (distance / WALK_SPEED_PX_PER_SECOND) * 1000,
      WALK_IN_MIN_MS,
      WALK_IN_MAX_MS,
    );
    phase = "walking-in";
    await walkTo(stopX, duration);

    phase = "waiting";
    // Ground pets stop stepping once parked; winged pets keep flapping.
    if (!currentAnimalFlies) {
      stopFrames();
    }
    pet.classList.add("bobbing");
    showPrompt();
    await nextFrame();
    await sendHitRect(unionHitRect());
    autoDismissTimer = window.setTimeout(() => {
      void autoDismiss();
    }, AUTO_DISMISS_MS);
  } catch (error) {
    console.error("overlay failed to start", error);
    try {
      await invoke("overlay_finished", { reason: "error" });
    } catch {
      // Nothing else can be done if the overlay cannot talk to the app.
    }
  }
}

startButton.addEventListener("click", onStartClick);
void boot();

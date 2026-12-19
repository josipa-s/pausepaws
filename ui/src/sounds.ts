export interface SoundOption {
  id: string;
  label: string;
  detail: string;
  file: string | null;
}

export const DEFAULT_SOUND = "chime";
export const SOUND_VOLUME = 0.7;

export const SOUND_OPTIONS: readonly SoundOption[] = [
  {
    id: "chime",
    label: "Chime",
    detail: "Short bubbly two-note confirmation",
    file: "sounds/chime.wav",
  },
  {
    id: "sparkle",
    label: "Sparkle",
    detail: "Sparkly two-tone reward",
    file: "sounds/sparkle.wav",
  },
  {
    id: "pixel",
    label: "Pixel",
    detail: "Original rising three-note blip",
    file: "sounds/pixel.wav",
  },
  {
    id: "mute",
    label: "Mute",
    detail: "No sound",
    file: null,
  },
];

export function findSound(id: string): SoundOption | undefined {
  return SOUND_OPTIONS.find((sound) => sound.id === id);
}

export interface Message {
  id: string;
  text: string;
}

export type DayPart = "morning" | "afternoon" | "evening" | "late-night";

export function dayPartAt(hour: number): DayPart {
  const h = ((Math.floor(hour) % 24) + 24) % 24;
  if (h >= 5 && h < 12) {
    return "morning";
  }
  if (h >= 12 && h < 18) {
    return "afternoon";
  }
  if (h >= 18 && h < 22) {
    return "evening";
  }
  return "late-night";
}

const GENERIC_MESSAGES: readonly Message[] = [
  { id: "generic-1", text: "Hey! Your eyes called." },
  { id: "generic-2", text: "Look far away for a bit?" },
  { id: "generic-3", text: "Blink, breathe, look out." },
  { id: "generic-4", text: "Time to rest those peepers." },
  { id: "generic-5", text: "Your eyes earned a pause." },
  { id: "generic-6", text: "Step away from the glow?" },
  { id: "generic-7", text: "Tiny break, happy eyes." },
  { id: "generic-8", text: "Give your eyes a little rest." },
  { id: "generic-9", text: "Look up from the screen?" },
  { id: "generic-10", text: "A quick pause for your eyes." },
  { id: "generic-11", text: "Your screen can wait a moment." },
  { id: "generic-12", text: "Eyes need a breather too." },
  { id: "generic-13", text: "Stretch, blink, and look far." },
  { id: "generic-14", text: "Ready for a quick eye rest?" },
  { id: "generic-15", text: "Let your eyes wander outside." },
  { id: "generic-16", text: "A little break never hurts." },
  { id: "generic-17", text: "Blink break time?" },
  { id: "generic-18", text: "Eyes off the screen for a bit?" },
];

const ANIMAL_MESSAGES: Record<string, readonly Message[]> = {
  BabyDragon: [
    { id: "animal-babydragon-1", text: "Tiny dragon, big eye break!" },
    { id: "animal-babydragon-2", text: "Baby Dragon says: look away!" },
  ],
  Bat: [
    { id: "animal-bat-1", text: "Even bats rest their eyes!" },
    { id: "animal-bat-2", text: "Hang out and blink a bit?" },
  ],
  Bear: [
    { id: "animal-bear-1", text: "Bear-y good time for a break!" },
    { id: "animal-bear-2", text: "Honey, rest your eyes!" },
  ],
  Bee: [
    { id: "animal-bee-1", text: "Bzzz... time to look away!" },
    { id: "animal-bee-2", text: "Bee kind to your eyes!" },
  ],
  Dolphin: [
    { id: "animal-dolphin-1", text: "Take a deep breath with me." },
    { id: "animal-dolphin-2", text: "Look at the horizon with me!" },
  ],
  Dragon: [
    { id: "animal-dragon-1", text: "Dragon-sized eye break!" },
    { id: "animal-dragon-2", text: "Guard your eyes, brave one!" },
  ],
  Dragonfly: [
    { id: "animal-dragonfly-1", text: "Flit your gaze far away!" },
    { id: "animal-dragonfly-2", text: "Dragonfly says: blink, blink!" },
  ],
  Elephant: [
    { id: "animal-elephant-1", text: "Never forget to blink!" },
    { id: "animal-elephant-2", text: "Elephant-sized eye rest?" },
  ],
  Giraffe: [
    { id: "animal-giraffe-1", text: "Look far, like a giraffe!" },
    { id: "animal-giraffe-2", text: "See the big picture. Blink!" },
  ],
  Lion: [
    { id: "animal-lion-1", text: "Roar-some time for a break!" },
    { id: "animal-lion-2", text: "Lion says: rest those eyes!" },
  ],
  Panda: [
    { id: "animal-panda-1", text: "Bamboo break?" },
    { id: "animal-panda-2", text: "Panda says: blink time!" },
  ],
  WhiteBat: [
    { id: "animal-whitebat-1", text: "White Bat says: blink!" },
    { id: "animal-whitebat-2", text: "Time to rest those eyes!" },
  ],
};

const DAY_PART_MESSAGES: Record<DayPart, readonly Message[]> = {
  morning: [
    { id: "time-morning-1", text: "Good morning! Stretch those eyes." },
    { id: "time-morning-2", text: "Fresh morning, fresh eyes?" },
    { id: "time-morning-3", text: "Rise and shine, then blink!" },
    { id: "time-morning-4", text: "Morning light, tired eyes?" },
  ],
  afternoon: [
    { id: "time-afternoon-1", text: "Afternoon eye reset?" },
    { id: "time-afternoon-2", text: "Afternoon stretch for your eyes." },
    { id: "time-afternoon-3", text: "Afternoon blink break!" },
    { id: "time-afternoon-4", text: "A little afternoon eye rest?" },
  ],
  evening: [
    { id: "time-evening-1", text: "Evening eye break?" },
    { id: "time-evening-2", text: "Wind down those eyes." },
    { id: "time-evening-3", text: "Cozy evening blink break?" },
    { id: "time-evening-4", text: "Evening glow? Rest your eyes." },
  ],
  "late-night": [
    { id: "time-night-1", text: "Late night? Rest your eyes." },
    { id: "time-night-2", text: "Night owl, blink a little?" },
    { id: "time-night-3", text: "Dark outside, tired eyes?" },
    { id: "time-night-4", text: "Late hour, gentle eye break?" },
  ],
};

const DONE_MESSAGES: readonly Message[] = [
  { id: "done-1", text: "Nice!" },
  { id: "done-2", text: "Fresh eyes!" },
  { id: "done-3", text: "Well rested!" },
  { id: "done-4", text: "Eyes refreshed!" },
  { id: "done-5", text: "Break complete!" },
  { id: "done-6", text: "Great job!" },
];

function pick(pool: readonly Message[], lastId: string | undefined): Message {
  const fresh = pool.filter((message) => message.id !== lastId);
  const usable = fresh.length > 0 ? fresh : pool;
  const chosen = usable[Math.floor(Math.random() * usable.length)];
  if (!chosen) {
    throw new Error("empty message pool");
  }
  return chosen;
}

export function pickPromptMessage(
  animalId: string,
  hour: number,
  lastId?: string,
): Message {
  const animal = ANIMAL_MESSAGES[animalId] ?? ANIMAL_MESSAGES["Panda"] ?? [];
  const pool = [...GENERIC_MESSAGES, ...animal, ...DAY_PART_MESSAGES[dayPartAt(hour)]];
  return pick(pool, lastId);
}

export function pickDoneMessage(lastId?: string): Message {
  return pick(DONE_MESSAGES, lastId);
}

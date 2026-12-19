export interface Animal {
  id: string;
  label: string;
  frames: number;
  /** Winged pets keep flapping while standing; others hold a still pose. */
  flying: boolean;
}

export const RANDOM_ANIMAL = "random";

export const ANIMALS: readonly Animal[] = [
  { id: "BabyDragon", label: "Baby Dragon", frames: 3, flying: true },
  { id: "Bat", label: "Bat", frames: 3, flying: true },
  { id: "Bear", label: "Bear", frames: 3, flying: false },
  { id: "Bee", label: "Bee", frames: 3, flying: true },
  { id: "Dolphin", label: "Dolphin", frames: 3, flying: false },
  { id: "Dragon", label: "Dragon", frames: 4, flying: true },
  { id: "Dragonfly", label: "Dragonfly", frames: 4, flying: true },
  { id: "Elephant", label: "Elephant", frames: 3, flying: false },
  { id: "Giraffe", label: "Giraffe", frames: 3, flying: false },
  { id: "Lion", label: "Lion", frames: 3, flying: false },
  { id: "Panda", label: "Panda", frames: 3, flying: false },
  { id: "WhiteBat", label: "White Bat", frames: 3, flying: true },
];

export function findAnimal(id: string): Animal | undefined {
  return ANIMALS.find((animal) => animal.id === id);
}

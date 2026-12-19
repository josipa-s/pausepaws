export function must<T extends Element>(selector: string): T {
  const element = document.querySelector<T>(selector);
  if (!element) {
    throw new Error(`missing element: ${selector}`);
  }
  return element;
}

export function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return window.__TAURI__.core.invoke<T>(cmd, args);
}

export function formatClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  return `${minutes}:${String(rest).padStart(2, "0")}`;
}

// Transparent padding baked into the sprite frames (and object-fit letterboxing)
// leaves a gap between the frame box bottom and the pet's visible feet.
export async function spriteBottomGap(
  url: string,
  boxWidth: number,
  boxHeight: number,
): Promise<number> {
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const width = image.naturalWidth;
    const height = image.naturalHeight;
    if (!width || !height) {
      return 0;
    }
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext("2d");
    if (!context) {
      return 0;
    }
    context.drawImage(image, 0, 0);
    const pixels = context.getImageData(0, 0, width, height).data;
    let lastRow = -1;
    for (let y = height - 1; y >= 0 && lastRow < 0; y--) {
      for (let x = 0; x < width; x++) {
        if ((pixels[(y * width + x) * 4 + 3] ?? 0) > 16) {
          lastRow = y;
          break;
        }
      }
    }
    if (lastRow < 0) {
      return 0;
    }
    const scale = Math.min(boxWidth / width, boxHeight / height);
    const top = (boxHeight - height * scale) / 2;
    return Math.max(0, boxHeight - (top + (lastRow + 1) * scale));
  } catch {
    return 0;
  }
}

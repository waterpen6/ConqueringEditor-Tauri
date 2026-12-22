import { ref } from "vue";

let activeAudio: HTMLAudioElement | null = null;
const requestVersion = ref(0);

export function isAudioPreviewRequestCurrent(request: number): boolean {
  return request > 0 && request === requestVersion.value;
}

export function requestAudioPreview(): number {
  activeAudio?.pause();
  activeAudio = null;
  return ++requestVersion.value;
}

export async function playAudioPreview(audio: HTMLAudioElement, request: number): Promise<void> {
  if (!isAudioPreviewRequestCurrent(request)) return;
  if (activeAudio && activeAudio !== audio) activeAudio.pause();
  activeAudio = audio;
  audio.currentTime = 0;
  await audio.play();
}

export function stopAudioPreview(audio: HTMLAudioElement | null): void {
  audio?.pause();
  if (activeAudio === audio) activeAudio = null;
}

export function claimAudioPreview(audio: HTMLAudioElement): void {
  if (activeAudio !== audio) requestVersion.value++;
  if (activeAudio && activeAudio !== audio) activeAudio.pause();
  activeAudio = audio;
}

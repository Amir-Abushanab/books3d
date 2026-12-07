/**
 * Covers' videos and animated images: a chunk of its own, loaded the first time a cover has one.
 */

/** Resolves once `video` has a frame to draw (or rejects if it can't be played). */
function firstFrame(video: HTMLVideoElement): Promise<void> {
  if (video.readyState >= 2) return Promise.resolve();
  return new Promise((resolve, reject) => {
    const done = () => {
      video.removeEventListener("loadeddata", done);
      video.removeEventListener("error", fail);
      resolve();
    };
    const fail = () => {
      video.removeEventListener("loadeddata", done);
      video.removeEventListener("error", fail);
      reject(new Error(`books3d: the video ${video.currentSrc || ""} could not be played`));
    };
    video.addEventListener("loadeddata", done);
    video.addEventListener("error", fail);
  });
}

/** A muted, looping, inline video of a URL or a Blob, loading (not playing). */
export function makeVideo(s: string | Blob): { video: HTMLVideoElement; url: string | null } {
  const video = document.createElement("video");
  video.muted = true;
  video.defaultMuted = true;
  video.loop = true;
  video.playsInline = true;
  video.preload = "auto";
  video.crossOrigin = "anonymous";
  const url = typeof s === "string" ? null : URL.createObjectURL(s);
  video.src = url ?? (s as string);
  return { video, url };
}

/** Lets a video we made go: its decoder, its buffers and its Blob's URL. */
export function freeVideo(video: HTMLVideoElement, url: string | null): void {
  video.pause();
  video.removeAttribute("src");
  video.load();
  if (url) URL.revokeObjectURL(url);
}

const stills = new Map<string, Promise<HTMLCanvasElement>>();
const blobStills = new WeakMap<Blob, Promise<HTMLCanvasElement>>();

/** A video's first frame, as a canvas (the video is let go once it is drawn); once per source. */
export function videoStill(s: string | Blob): Promise<HTMLCanvasElement> {
  let p = typeof s === "string" ? stills.get(s) : blobStills.get(s);
  if (!p) {
    p = (async () => {
      const { video, url } = makeVideo(s);
      try {
        await firstFrame(video);
        const c = document.createElement("canvas");
        c.width = video.videoWidth;
        c.height = video.videoHeight;
        c.getContext("2d")?.drawImage(video, 0, 0);
        return c;
      } finally {
        freeVideo(video, url);
      }
    })();
    // A Blob's still goes with the Blob; a URL's stays, as an image's does.
    if (typeof s === "string") stills.set(s, p);
    else blobStills.set(s, p);
  }
  return p;
}

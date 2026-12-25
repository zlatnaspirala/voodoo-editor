/* Browser media provider for Voodoo runtime.
 *
 * Permission is requested only from an explicit user gesture via startWebcam().
 * Frames are copied into a reusable canvas and exposed as tightly packed RGBA8 data.
 * The Rust runtime owns source IDs/status; this bridge owns DOM media tracks/elements.
 */
(function () {
  "use strict";

  const sources = new Map();

  function getSource(id) {
    const source = sources.get(String(id));
    if (!source) throw new Error("Unknown video source: " + id);
    return source;
  }

  async function startWebcam(id, constraints) {
    const key = String(id);
    stop(key);
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
      throw new Error("Camera capture is unavailable in this browser or insecure context");
    }
    const media = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: Object.assign({ width: { ideal: 1280 }, height: { ideal: 720 } }, constraints || {})
    });
    const video = document.createElement("video");
    video.muted = true;
    video.playsInline = true;
    video.autoplay = true;
    video.srcObject = media;
    const canvas = document.createElement("canvas");
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) {
      media.getTracks().forEach(track => track.stop());
      throw new Error("Could not create webcam frame context");
    }
    const source = { media, video, canvas, context, sequence: 0, lastFrame: null };
    sources.set(key, source);
    try {
      await video.play();
    } catch (error) {
      stop(key);
      throw error;
    }
    return { width: video.videoWidth, height: video.videoHeight };
  }

  function consumeFrame(id) {
    const source = getSource(id);
    const video = source.video;
    if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA ||
        !video.videoWidth || !video.videoHeight) return null;
    const width = video.videoWidth;
    const height = video.videoHeight;
    if (source.canvas.width !== width || source.canvas.height !== height) {
      source.canvas.width = width;
      source.canvas.height = height;
    }
    source.context.drawImage(video, 0, 0, width, height);
    const pixels = source.context.getImageData(0, 0, width, height);
    source.sequence += 1;
    source.lastFrame = {
      width,
      height,
      sequence: source.sequence,
      rgba8: pixels.data
    };
    return source.lastFrame;
  }

  function stop(id) {
    const key = String(id);
    const source = sources.get(key);
    if (!source) return false;
    source.video.pause();
    source.video.srcObject = null;
    source.media.getTracks().forEach(track => track.stop());
    source.canvas.width = 1;
    source.canvas.height = 1;
    sources.delete(key);
    return true;
  }

  function stopAll() {
    Array.from(sources.keys()).forEach(stop);
  }

  window.VoodooVideoBridge = Object.freeze({ startWebcam, consumeFrame, stop, stopAll });
  window.addEventListener("pagehide", stopAll);
})();

(() => {
  if (location.origin !== "https://music.youtube.com" || window.top !== window) return;
  const v = document.querySelector("video, audio");
  if (!v || !Number.isFinite(v.duration) || v.duration <= 0 ||
      document.querySelector(".html5-video-player.ad-showing")) return;
  const t = Math.min(TARGET_MS / 1000, Math.max(0, v.duration - 0.001));
  for (let i = 0; i < v.seekable.length; i++) {
    if (v.seekable.start(i) <= t && t <= v.seekable.end(i)) {
      v.currentTime = t;
      return;
    }
  }
})();

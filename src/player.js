(() => {
  if (location.origin !== "https://music.youtube.com" || window.top !== window || window.__floatLyricsBound) return;
  window.__floatLyricsBound = true;
  let last = "";
  let lastTime = 0;
  function sample() {
    const v = document.querySelector("video, audio");
    const metadata = navigator.mediaSession?.metadata;
    const bar = document.querySelector("ytmusic-player-bar");
    const title = metadata?.title || bar?.querySelector(".title")?.textContent?.trim();
    const artist = metadata?.artist || bar?.querySelector(".byline a")?.textContent?.trim() || "";
    const current = v && title && !v.ended && !document.querySelector(".html5-video-player.ad-showing") ? {
      title, artist, album: metadata?.album || "", position: v.currentTime,
      duration: Number.isFinite(v.duration) ? v.duration : 0,
      seekable: v.seekable.length > 0 && Number.isFinite(v.duration),
      rate: v.playbackRate, playing: !v.paused && v.readyState >= 3
    } : null;
    const key = JSON.stringify(current);
    if (key !== last || (current?.playing && Date.now() - lastTime > 5000)) {
      window.chrome.webview.postMessage(current);
      last = key;
      lastTime = Date.now();
    }
  }
  for (const e of ["playing","pause","loadedmetadata","seeked","ratechange","ended","waiting","emptied"]) {
    document.addEventListener(e, sample, true);
  }
  setInterval(sample, 2500);
  sample();
})();

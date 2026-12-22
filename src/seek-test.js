// Four seconds of silent 8 kHz mono PCM. Only loaded by --player-test.
(() => {
  const data = new ArrayBuffer(44 + 64000);
  const wav = new DataView(data);
  function ascii(offset, value) {
    for (let i = 0; i < value.length; i++) wav.setUint8(offset + i, value.charCodeAt(i));
  }
  ascii(0, "RIFF"); wav.setUint32(4, data.byteLength - 8, true);
  ascii(8, "WAVEfmt "); wav.setUint32(16, 16, true);
  wav.setUint16(20, 1, true); wav.setUint16(22, 1, true);
  wav.setUint32(24, 8000, true); wav.setUint32(28, 16000, true);
  wav.setUint16(32, 2, true); wav.setUint16(34, 16, true);
  ascii(36, "data"); wav.setUint32(40, 64000, true);
  const v = document.querySelector('video');
  v.muted = true;
  v.preload = 'auto';
  v.src = URL.createObjectURL(new Blob([data], { type: 'audio/wav' }));
})();

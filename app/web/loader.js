// Starts the editor, or says why it cannot start. The editor draws with
// WebGPU alone, so a browser without it gets the message in index.html.
//
// The page is one file that opens straight from disk. A page opened that
// way may not fetch other files, so the compiled program is carried inside
// the page, compressed as zlib and then written as base64 text, in the
// element with the id "wasm", which also says how large it is unpacked.
// The browser's own DecompressionStream unpacks it ("deflate" is zlib's
// format), and the loading screen's bar shows how much is unpacked. The
// browser says nothing of how far it has compiled the program, so the
// words then say it is starting, until the editor's canvas replaces them.
if (navigator.gpu) {
  start().catch((why) => {
    document.getElementById("loading-words").textContent = String(why);
  });
} else {
  document.getElementById("unsupported").hidden = false;
}

async function start() {
  const wasm = document.getElementById("wasm");
  const size = Number(wasm.dataset.bytes);
  const text = atob(wasm.textContent);
  const packed = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) packed[i] = text.charCodeAt(i);
  const parts = new Blob([packed]).stream().pipeThrough(new DecompressionStream("deflate")).getReader();
  const bytes = new Uint8Array(size);
  const bar = document.getElementById("loaded");
  let done = 0;
  for (;;) {
    const part = await parts.read();
    if (part.done) break;
    bytes.set(part.value, done);
    done += part.value.length;
    bar.style.width = `${(100 * done) / size}%`;
  }
  const words = document.getElementById("loading-words");
  words.textContent = words.dataset.starting;
  await wasm_bindgen({ module_or_path: bytes });
}

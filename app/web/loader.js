// Starts the editor, or says why it cannot start. The editor draws with
// WebGPU alone, so a browser without it gets the message in index.html.
//
// The page is one file that opens straight from disk. A page opened that
// way may not fetch other files, so the compiled program is carried inside
// the page as base64 text, in the element with the id "wasm".
if (navigator.gpu) {
  const text = document.getElementById("wasm").textContent;
  const bytes = Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
  wasm_bindgen({ module_or_path: bytes });
} else {
  document.getElementById("unsupported").hidden = false;
}

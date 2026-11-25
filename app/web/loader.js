// Starts the editor, or says why it cannot start. The editor draws with
// WebGPU alone, so a browser without it gets the message in index.html.
import init from "./pkg/brickwright_app.js";

if (navigator.gpu) {
  init();
} else {
  document.getElementById("unsupported").hidden = false;
}

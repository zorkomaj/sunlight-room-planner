import init from './pkg/sunroom_web.js?v=5af209976e92';

// build.ps1 writes the hash of the build after each ?v=.
const wasm = new URL('./pkg/sunroom_web_bg.wasm?v=5af209976e92', import.meta.url);

function fail(error) {
  console.error('sunroom: failed to load', error);
  const box = document.getElementById('load-error');
  box.textContent = `The planner could not start: ${error?.message ?? error}`;
  box.hidden = false;
}

try {
  try {
    await init({ module_or_path: wasm });
  } catch (error) {
    // A crash inside the program is not a loading problem: loading it again would hide it.
    if (error instanceof WebAssembly.RuntimeError) throw error;
    // Streaming compilation needs the right MIME type; compiling from bytes does not.
    const response = await fetch(wasm);
    if (!response.ok) throw new Error(`The program file could not be fetched: HTTP ${response.status}`);
    await init({ module_or_path: await response.arrayBuffer() });
  }
} catch (error) {
  fail(error);
}

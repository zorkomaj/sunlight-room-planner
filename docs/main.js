import init from './pkg/sunroom_web.js';

function fail(error) {
  console.error('sunroom: failed to load', error);
  const box = document.getElementById('load-error');
  box.textContent = `The planner could not start: ${error?.message ?? error}`;
  box.hidden = false;
}

try {
  try {
    await init();
  } catch (error) {
    // A crash inside the program is not a loading problem: loading it again would hide it.
    if (error instanceof WebAssembly.RuntimeError) throw error;
    // Streaming compilation needs the right MIME type; compiling from bytes does not.
    const response = await fetch(new URL('./pkg/sunroom_web_bg.wasm', import.meta.url));
    if (!response.ok) throw new Error(`sunroom_web_bg.wasm: HTTP ${response.status}`);
    await init({ module_or_path: await response.arrayBuffer() });
  }
} catch (error) {
  fail(error);
}

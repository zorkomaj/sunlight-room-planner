# Sunlight room planner

Model a room in the browser and see where direct sunlight lands as you change the time of day and
the day of the year. Written in Rust, compiled to WebAssembly and drawn with WebGL2. Shadows can be
ray traced or shadow mapped, and a heat map shows the yearly hours of direct sun on the floor. The
page makes no requests to other sites and works offline.

## Build

Needs Rust with the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.131.

```
./build.ps1
```

## Run

```
py serve.py
```

Then open http://localhost:8137. The room is saved in the browser's local storage.

## Controls

- Drag: orbit. Right-drag or Shift+drag: pan. Wheel: zoom. Double-click: frame the room.
- Click an object to select it, then drag it; hold Ctrl to snap to 5 cm. Delete removes it, Escape
  deselects.
- Drag the sun to place it by hand.

## Layout

| path             | contents                                              |
|------------------|-------------------------------------------------------|
| `crates/solar`   | sun position and day events                           |
| `crates/scene`   | room data model, room geometry, camera                |
| `crates/trace`   | ray tracing on the CPU and in shaders, heat map       |
| `crates/catalog` | built-in furniture                                    |
| `crates/import`  | model file import                                     |
| `crates/web`     | the web app: rendering, input, controls               |
| `docs`           | the static site; `docs/pkg` is written by `build.ps1` |

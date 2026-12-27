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

Imported models are kept in the browser's IndexedDB. "Export with models" writes them into the room
file, so that it can be opened elsewhere.

## Hosting on GitHub Pages

The `docs` folder is the whole site. Run `./build.ps1`, commit `docs` including `docs/pkg`, then in
the repository go to Settings > Pages > Deploy from a branch and choose `main` and `/docs`.

- On a free account the repository has to be public.
- Saved rooms and models live in one browser and belong to one address: a room saved on localhost
  does not appear on the hosted page. Use Export and Import to move it.
- The app makes no network requests beyond its own files.

## Furniture catalogue

Besides the built-in shapes, the catalogue has models from three CC0 packs: Kenney's Furniture Kit,
Quaternius' Ultimate House Interior Pack and Kay Lousberg's Furniture Bits (see
[CREDITS](docs/models/CREDITS.txt)). The converted meshes, the preview pictures and their index are
in `docs/models`. A saved room only names the pack and the model.

To build that folder again, download the three zips from the addresses in the credits, extract them
to `packs-src/extracted/kenney`, `.../quaternius` and `.../kaykit`, and run

```
cargo run -p sunroom-packer --release -- packs-src/extracted docs/models
```

With `--sheet <folder>` it also writes large labelled contact sheets for checking by eye.

## Controls

Furniture is on the left, settings on the right, date and time below the view. The panels fold away
with F and S; what is open is remembered in the browser.

- Drag: orbit. Right-drag or Shift+drag: pan. Wheel: zoom. Double-click: frame the room.
- Click furniture, a floor, a wall or a window to select it, then drag it or its handles; hold Ctrl
  to snap. Delete removes it, Escape deselects.
- Drag the sun to place it by hand.
- The ? button in the view lists all mouse and keyboard controls.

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

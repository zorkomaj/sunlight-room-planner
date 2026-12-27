# Sunlight room planner

Build a room in your browser, put furniture in it, and watch where the sun actually lands — at any
time of day, on any day of the year, anywhere on Earth.

It answers questions like: *Will the desk be in direct sun at 3 pm in July? Which corner gets the
most light over a year? Does the sofa shade the plant?*

![The planner with a furnished L-shaped room](media/planner.png)

Everything runs in the page itself. Nothing is uploaded, there is no account, and it keeps working
without an internet connection once loaded.

## Open it

- **Online:** use the website link in the "About" box at the top right of this repository's page.
- **On your own computer:** see [Run it locally](#run-it-locally) below.

It is made for Chrome on a desktop or laptop with a mouse. Other browsers may work but have not
been tried.

## Five-minute tour

1. **Move the sun.** Drag the big time bar at the bottom. The yellow part of the bar is daylight,
   the grey ends are night. The patches of light on the floor move as you drag.
2. **Change the season.** Drag the second bar to pick the day of the year. Press **Play day** or
   **Play year** to let it run on its own.
3. **Look around.** Drag on the 3D view to orbit, scroll to zoom, right-drag to slide the view.
4. **Add furniture.** Click anything in the **Furniture** panel on the left. It appears in the
   room; drag it where you want it.
5. **Set your location.** In **Settings → Location** on the right, type your latitude, longitude
   and UTC offset, and turn the room to match your real one with **Room bearing**.

Press the **?** button in the corner of the view at any time for the full list of mouse and
keyboard controls.

## The screen

| Where | What it is for |
|---|---|
| **Left: Furniture** | The catalogue (365 items, grouped by category), your own imported models, and the list of everything in the room. |
| **Middle** | The 3D view of the room. |
| **Right: Settings** | The editor for whatever is selected, then Room, Windows, Location, View and File. |
| **Bottom** | Time of day, day of year, play buttons, and a readout of the sun's height and direction. |
| **Top** | Undo and Redo, the shadow mode switch and the heat map button. |

Both side panels fold away with the arrow at their top, or with the **F** and **S** keys.

## Setting up your room

### Shape

A room is made of one or more rectangular **sections** joined together, so you can make L-shapes,
T-shapes, alcoves and so on.

- Click the floor to select a section. Drag the handles on its sides to resize it, or the handle on
  top to change its ceiling height. Each section can have its own height.
- To add a section, pick one under **Settings → Room** and press **N**, **E**, **S** or **W** to
  attach a new one on that side.
- Exact sizes can be typed in under **Selection** once a section is selected.

### Windows

Sunlight only enters through windows, so the room is dark until it has some.

- Under **Settings → Windows**, choose the section and the wall, then **Add window**.
- Click a window to select it. Drag it along the wall, or drag its edges to resize it. Width,
  height and sill height can also be typed in.

### Location and direction

| Setting | Meaning |
|---|---|
| **Latitude** | Degrees north of the equator. Use a negative number for the southern hemisphere. |
| **Longitude** | Degrees east of Greenwich. Use a negative number for the Americas. |
| **UTC offset** | Your clock's difference from UTC in hours, for example `1` for Central Europe in winter and `2` in summer. Daylight saving is not applied automatically. |
| **Room bearing** | Turns the room relative to north. At `0` the wall called "north" faces true north; at `90` it faces east. The **N** arrow in the view always shows true north. |

You can find your latitude and longitude by right-clicking your home in any online map.

## The sun

- **Time bar:** yellow is daylight, pale grey is twilight, dark is night. Sunrise, solar noon and
  sunset are marked above it for the chosen day and place.
- **Day bar:** the yellow band shows how the length of the day changes over the year.
- **Play day / Play year** animate the bars; the box beside them sets the speed.
- **Drag the sun** in the 3D view to put it anywhere by hand. **Return sun to its real path**
  appears while you do, and puts it back.
- The orange loop in the view is the sun's path for the chosen day.

## Furniture

- **Add:** click an item in the catalogue. Search by name at the top, or use the tabs to see one
  source at a time.
- **Move:** drag it across the floor.
- **Resize, turn, lift:** click it, then drag the round handles. Hold **Shift** to keep its
  proportions and **Ctrl** to snap to round numbers.
- **Exact values:** name, position, size, rotation and colour tint are under **Settings →
  Selection**, along with Duplicate, Drop to floor, Reset size and Delete.
- **Hanging things** such as ceiling lamps and wall shelves start at a sensible height; use the
  lift handle or **PgUp / PgDn** to adjust.

### Your own 3D models

Under **My models** in the left panel, press **Import model**, or drop the file onto the 3D view.

- Supported files: **GLB**, **glTF** (select the `.bin` and texture files together with it),
  **OBJ** (with its `.mtl`) and **STL**.
- From Blender, use *File → Export → glTF 2.0* and choose the **GLB** format. `.blend` and `.fbx`
  files are not read directly.
- If a model arrives the wrong size or lying on its side, change its **units** or **up axis** in
  the My models list.
- Limits: 300,000 triangles per model and 1.5 million in the room in total.

## Heat map

Press **Heat map** in the top bar to colour the floor by how many hours of direct sun each spot
gets over a whole year. Dark purple is little or none; yellow is the most.

![Yearly sun hours on the floor](media/heat-map.png)

It fills in gradually over a few seconds and starts again when you change the room or move
furniture. It assumes a clear sky every day, so read it as "possible sun", not a weather forecast.

## Shadow modes

**Ray traced** is the accurate one and the default. **Shadow map** is a faster approximation for
weaker graphics hardware; the two should look almost the same. Switch in the top bar.

## Saving and sharing

- Your room is **saved automatically** in this browser. Close the tab and it is there next time.
- Saves belong to one browser and one address. A room made on the website does not appear on a
  locally run copy, or in another browser.
- **Export room** (Settings → File) downloads the room as a file. **Import room** opens one.
- **Export with models** also packs your imported 3D models into the file, so the room opens
  complete on another computer.
- **Reset room** goes back to the starting room.

## Controls

| Mouse | |
|---|---|
| Drag | Orbit |
| Right-drag or Shift-drag | Slide the view |
| Wheel | Zoom |
| Double-click | Fit the room in view |
| Click | Select furniture, a floor, a wall or a window |
| Drag the sun | Place it by hand |
| Ctrl while dragging | Snap |
| Shift on a handle | Keep proportions |

| Keyboard | |
|---|---|
| Arrow keys | Move the selection 5 cm (50 cm with Shift) |
| PgUp / PgDn | Raise / lower |
| R | Turn 90° (Shift+R the other way) |
| Ctrl+D | Duplicate |
| Del | Delete the selection |
| Esc | Deselect |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| F / S | Show or hide the Furniture / Settings panel |

## What it does not model

Only direct sunlight is shown. There are no neighbouring buildings, trees, clouds or weather, no
light bounced off walls, and walls are always straight and at right angles.

## If something is wrong

- **It feels slow.** The name of the graphics chip in use is shown at the top right. On a laptop
  with two graphics chips, Windows may give the browser the weaker one: go to *Windows Settings →
  System → Display → Graphics*, add your browser and set it to **High performance**, then restart
  the browser. Switching to **Shadow map** also helps.
- **The view is blank.** The page needs WebGL2. Update the browser and make sure hardware
  acceleration is switched on in its settings.
- **The room is dark.** The sun may be below the horizon (check the time bar), or the room has no
  window on the sunny side.
- **My saved room is gone.** Saves are kept per browser and per address, and are erased when you
  clear the browser's site data. Use **Export room** to keep a copy.

## Run it locally

You need Python 3. In the project folder:

```
py serve.py
```

Then open http://localhost:8137. Stop it with Ctrl+C. (On macOS or Linux, use `python3 serve.py`.)

## For developers

Written in Rust, compiled to WebAssembly and drawn with WebGL2; no JavaScript framework and no
bundler.

**Build.** Needs Rust with the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.131.

```
./build.ps1
```

This writes `docs/pkg`. The `docs` folder is the whole site.

**Host on GitHub Pages.** Commit `docs` including `docs/pkg`, then in the repository go to
*Settings → Pages → Deploy from a branch* and choose `main` and `/docs`.

**Rebuild the furniture catalogue.** Download the three packs from the addresses in the credits,
extract them to `packs-src/extracted/kenney`, `.../quaternius` and `.../kaykit`, and run

```
cargo run -p sunroom-packer --release -- packs-src/extracted docs/models
```

Add `--sheet <folder>` to also write large labelled contact sheets for checking by eye.

**Tests.** `cargo test -p sunroom-solar -p sunroom-scene -p sunroom-trace -p sunroom-import -p sunroom-catalog`

| Path | Contents |
|---|---|
| `crates/solar` | Sun position, sunrise and sunset |
| `crates/scene` | Room data model, room geometry, camera |
| `crates/trace` | Ray tracing on the CPU and in shaders, heat map |
| `crates/catalog` | Built-in furniture shapes |
| `crates/import` | 3D model file import |
| `crates/packer` | Tool that converts the furniture packs |
| `crates/web` | The web app: drawing, input, controls |
| `docs` | The static site |

## Credits

Furniture models come from three public-domain (CC0) packs: Kenney's *Furniture Kit*, Quaternius'
*Ultimate House Interior Pack* and Kay Lousberg's *Furniture Bits*. The typeface is Barlow Semi
Condensed, under the SIL Open Font License. Details are in [CREDITS.md](CREDITS.md).

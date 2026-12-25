# A Short Stay in a Library (Rust / Bevy, fully slopped)

A native minimalist first-person 3D procedural Library of Babel exploration game built in **Rust + Bevy 0.15**, inspired by Steven L. Peck's *A Short Stay in Hell* (and Jorge Luis Borges's *The Library of Babel*).

## Architecture & Features

- **Zero-Stutter Multithreaded Chunk Streaming & 3-Tier LODs**: Chunks (`4` floors × `4` galleries) build vertex-colored 3D meshes off the main thread on Bevy's `AsyncComputeTaskPool` across 3 LOD tiers (`Lod0` full 3D books, `Lod1` bookcase fronts, `Lod2` architecture silhouette) with VSync + `refresh_rate - 1` frame pacing.
- **Massive Render Distance & Uniform Books**: Renders **52 vertical floors** (26 above, 26 below) and **520 meters** of corridors with physically identical books (differing only in content; examined books slide 4cm outward, taken/dropped books physically disappear from their shelf, and shelves reset every morning).
- **Technically Possible Full-Babel Coordinates, Physical Boundaries & Strictly Static State**: Every floor and gallery axis spans `[0, 5 × 2^3,186,880 - 1]` (`src/coord.rs`) whose 2D space strictly exceeds all $29^{1,312,000}$ possible 410-page books. The Library is finite with a **solid bottom floor** (spanning the entire 28m chasm), a **solid top ceiling** where stairs terminate, and **monolithic North/South end walls**. No counters can ever overflow, no floor/gallery numbers are shown on the HUD, and saves use a constant-size binary format (`save.bin`).
- **Pregenerated 410-Page Life Story**: Deterministically generates a unique 10-chapter biography formatted strictly to **410 pages × 40 lines × 80 characters = 1,312,000 characters** using only the 29-symbol Library alphabet (`a–z`, space, comma, period), placed at a full-entropy coordinate inside the Library.
- **Pure Solitude, Real-Time Analog Clocks & Multi-Bed Dormitories**: Bright overhead daylight runs at **1:1 real-time speed** and dims into dark night (`22:00–05:30`). There is no digital clock, wing label, or bottom interact prompt on the HUD (and the FPS counter is off by default, toggleable in the pause menu). Every 5th gallery opens into a vestibule with a **Return Slot** topped by a live **3D analog wall clock**, a **walkable 180° switchback staircase**, and an enclosed **Sleeping Room** with four beds (sleeping always wakes you at **06:30** the next morning and resets the shelves).
- **Minimal Diegetic Interaction & Centered Book Reader**: Books, beds, and Return Slots highlight cleanly when aimed at. Opening a book displays only the centered 40×80 page content and page number; click the left or right half of the page to turn pages, or press `T` (or Right Click on a shelf book) to take a volume into your satchel. All controls are rebindable from the Pause menu.
- **Wide 28m Chasm, Normal Jumping, Aerial Steering & Fall Damage**: No bridges exist. Jump normally anywhere with `Space` (jump cleanly over the railing into the chasm), steer across the 28-meter chasm with `WASD`, dive faster with `Shift`, and open the pause menu anytime with `Esc` even mid-fall. Lethal falls kill you on impact, waking you whole at `06:30` right where you landed.
- **Native Cursor Lock**: Closing any book (`E` / `Esc`) immediately returns seamless mouse look with zero extra click; pressing the Windows key or unfocusing immediately unlocks the cursor.

## Run Locally

```bash
cargo run
```

Or for maximum performance:

```bash
cargo run --release
```

Spawn directly at a physical boundary when starting a new game (`bottom`, `top`, `north`, `south`, `west`, `east`, or any combination):

```bash
cargo run --release -- --spawn bottom
cargo run --release -- --spawn top
cargo run --release -- --spawn north
cargo run --release -- --spawn south
cargo run --release -- --spawn bottom,north
```

## Run in a Browser (WebAssembly)

The prebuilt WebAssembly bundle is exported to `dist/`. Serve it locally with any static HTTP server (required for WebAssembly streaming & ES modules):

```bash
python -m http.server 8080 --directory dist
```

Or rebuild & serve live with Trunk:

```bash
trunk serve --release
```

Then open `http://127.0.0.1:8080` in your browser. Boundary spawn overrides also work via URL query parameter (e.g. `http://127.0.0.1:8080/?spawn=bottom` or `?spawn=top,north`). Saves & keybindings persist in browser `localStorage`, and Archive `.txt` export downloads directly to your browser.

## Tests

```bash
cargo test
```

## Controls (All Rebindable in Pause Menu)

- **WASD / Arrows**: Walk, climb/descend stairs, or steer horizontally across the chasm while falling
- **Shift**: Brisk walk, or tuck into a faster dive while falling
- **Mouse**: Look around
- **E / Left Click**: Open highlighted book, sleep in a bed, drop a held book straight into the Return Slot (or open slot if empty), turn book pages, or **drop a held book into the chasm** when standing at the edge or falling
- **T / Right Click**: Take a shelf book into your hands, stow a held book into your satchel (Right Click anywhere), return a book while reading (`T`), or close a book while reading (Right Click)
- **Space**: Jump normally (stand on or jump over railings into the chasm)
- **J**: Memories & Satchel
- **Esc**: Pause Menu (works while falling), Keybindings, FPS Counter toggle, Archive Verification & `.txt` export, Coordinate Oracle

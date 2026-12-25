# A Short Stay in a Library (Rust / Bevy)

A native minimalist first-person 3D procedural Library of Babel exploration game built in **Rust + Bevy 0.15**, inspired by Steven L. Peck's *A Short Stay in Hell* (and Jorge Luis Borges's *The Library of Babel*).

## Architecture & Features

- **Zero-Stutter Multithreaded Chunk Streaming & 3-Tier LODs**: Chunks (`4` floors × `4` galleries) build vertex-colored 3D meshes off the main thread on Bevy's `AsyncComputeTaskPool` across 3 LOD tiers (`Lod0` full 3D books, `Lod1` bookcase fronts, `Lod2` architecture silhouette) with VSync + `refresh_rate - 1` frame pacing.
- **Massive Render Distance & Uniform Books**: Renders **52 vertical floors** (26 above, 26 below) and **520 meters** of corridors with physically identical books (differing only in content; examined books slide 4cm outward and reset every morning).
- **Technically Possible Full-Babel Coordinates & Strictly Static State**: Every floor and gallery axis is a fixed-size **3,186,880-bit** (`5 × 2^3,186,880`) wrapping integer (`src/coord.rs`) whose 2D space strictly exceeds all $29^{1,312,000}$ possible 410-page books. No counters can ever overflow, no floor/gallery numbers are shown on the HUD, and saves use a constant-size binary format (`save.bin`).
- **Pregenerated 410-Page Life Story**: Deterministically generates a unique 10-chapter biography formatted strictly to **410 pages × 40 lines × 80 characters = 1,312,000 characters** using only the 29-symbol Library alphabet (`a–z`, space, comma, period), placed at a full-entropy coordinate inside the Library.
- **Pure Solitude, Bright Day/Night Cycle & Multi-Bed Dormitories**: Bright overhead daylight dims into dark night (`22:00–05:30`), with time of day wrapped modulo 24h. Every 5th gallery opens into a vestibule with a **Return Slot**, a **walkable 180° switchback staircase**, and an enclosed **Sleeping Room** with four beds (sleep anytime: dark skips to bright morning `06:30`, bright sleeps 8 hours; examined shelves reset each morning).
- **Wide 28m Chasm, Aerial Steering & Fall Damage**: No bridges exist. Leap over the railing (`F` / `Space`), steer across the 28-meter chasm with `WASD`, and dive faster with `Shift`. Lethal falls kill you on impact, fast-forwarding time to the next morning (`06:30`) where you wake whole right where you landed.
- **Native Cursor Lock**: Closing any book (`E` / `Esc`) immediately returns seamless mouse look with zero extra click; pressing the Windows key or unfocusing immediately unlocks the cursor.

## Run Locally

```bash
cargo run
```

Or for maximum performance:

```bash
cargo run --release
```

## Tests

```bash
cargo test
```

## Controls

- **WASD / Arrows**: Walk, climb/descend stairs, or steer horizontally across the chasm while falling
- **Shift**: Brisk walk, or tuck into a faster dive while falling
- **Mouse**: Look around
- **E / Left Click**: Open targeted book, sleep in a dormitory bed, or use the Return Slot (`E` also closes books)
- **F / Space** (at railing): Leap into the chasm · **Space / E** (near a wall while falling): Grab railing / impact balcony
- **J**: Memories & Ledger
- **Esc**: Pause Menu, Archive Verification & `.txt` export, Coordinate Oracle

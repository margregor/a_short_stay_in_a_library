# A Short Stay in a Library

> **Disclaimer:** Everything in this repository — code, procedural 3D geometry, synthesized audio, workflows, and documentation — is **100% AI-written**.

A minimalist first-person 3D Library of Babel exploration game built in **Rust + Bevy 0.15**, inspired by Steven L. Peck's *A Short Stay in Hell* and Jorge Luis Borges's *The Library of Babel*.

Play in your browser via GitHub Pages: **https://margregor.github.io/a_short_stay_in_a_library/**

## Premise

When a new game begins, a deterministic 410-page biography of your life is generated — strictly **40 lines per page, 80 characters per line** (`1,312,000` characters) using the full 95-character printable ASCII keyboard alphabet (`0x20` space through `0x7E` `~`) — and placed somewhere on the shelves.

Your goal is to find that single volume and drop it into any Return Slot. Finding it legitimately is astronomically improbable, though technically possible.

## Features

- **Technically complete, finite Library**: Floor and gallery coordinates use a fixed-size ~4.31-million-bit representation per axis (`src/coord.rs`) whose total addressable space strictly exceeds all $95^{1,312,000}$ possible books. The Library is bounded by a solid bottom floor, a solid top ceiling, and North/South end walls. Game state and saves have a strictly constant size (stored in `save.bin` natively and IndexedDB in the browser) so nothing can overflow over arbitrarily long searches.
- **Procedural streaming & LODs**: The surrounding galleries (over 200 vertical floors and 880 meters of corridors, >400 meters in every direction) stream continuously around the player using multi-tier LODs and cached geometry templates so chunks dissolve into distance haze before the render edge. Every book on the shelves is visually identical, differing only in its content.
- **Real-time day/night cycle & daily reset**: Overhead lighting runs on a 1:1 real-time 24-hour clock, displayed on 3D analog wall clocks above each Return Slot. Every 5th gallery opens into a vestibule with a Return Slot, a walkable switchback staircase, and a four-bed sleeping room. Sleeping, dying from a fall, or staying awake through **06:30** briefly blacks out the screen and resets the shelves for the new day (returning examined and dropped books to their shelves).
- **Chasm traversal & book handling**: A 28-meter chasm separates the West and East wings. Jump over the railing with `Space`, steer horizontally in mid-air with `WASD`, and tuck into a faster dive with `Shift`. Carry one book in your hands and up to six in your satchel, drop any book down a Return Slot to test it, or toss a held book into the chasm.
- **Minimal UI & rebindable controls**: Interactable books, beds, and Return Slots highlight when aimed at, the book reader shows just the centered 40×80 page and page number, and all controls can be rebound from either the start screen or the pause menu. You can read or export your full 410-page generated life story anytime.

## Controls

All keyboard bindings can be customized on the start screen or in the pause menu.

| Input | Action |
| --- | --- |
| `W` `A` `S` `D` / Arrow keys | Walk, climb stairs, or steer across the chasm while falling |
| `Space` | Jump |
| `Shift` | Run / dive faster while falling |
| Mouse | Look around |
| `E` / Left Click | Open book, sleep in a bed, drop held book into Return Slot (or open slot), turn pages, or drop held book into the chasm at the edge / while falling |
| `T` / Right Click | Take shelf book into hand, stow held book to satchel (Right Click anywhere), return book while reading (`T`), or close book (Right Click) |
| `J` | Open Life Story & Satchel |
| `Esc` (native) / `P` (web) | Open Pause Menu (also works while falling) |

In the web build, `Esc` releases the browser cursor and clicking the viewport locks it again.

## Running Locally

### Native (Windows / Linux)

```bash
cargo run --release
```

You can spawn directly at a physical boundary when starting a new game (`bottom`, `top`, `north`, `south`, `west`, `east`, or comma/hyphen combinations):

```bash
cargo run --release -- --spawn bottom
cargo run --release -- --spawn top
cargo run --release -- --spawn north
cargo run --release -- --spawn bottom,north
```

### WebAssembly (Browser)

Serve the prebuilt `dist/` folder with any static HTTP server:

```bash
python -m http.server 8080 --directory dist
```

Or rebuild and serve live with [Trunk](https://trunkrs.dev/):

```bash
trunk serve --release
```

Then open `http://127.0.0.1:8080`. Boundary spawns also work via URL query parameters (e.g. `?spawn=bottom` or `?spawn=top,north`).

### Tests

```bash
cargo test
```

## License

Released into the public domain under [The Unlicense](LICENSE).

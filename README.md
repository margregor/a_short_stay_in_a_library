# A Short Stay in a Library

A minimalist first-person 3D procedural Library of Babel exploration game inspired by Steven L. Peck's *A Short Stay in Hell* (and Jorge Luis Borges's *The Library of Babel*).

## Premise

Upon starting a playthrough, the game pregenerates a complete, unique **410-page life story** (**40 lines per page × 80 characters per line = 1,312,000 characters**), written strictly in the 29-symbol Library alphabet (`a–z`, space, comma, period). That book is placed at an exact, astronomically distant deterministic BigInt coordinate inside a procedurally generated 3D Library containing every possible 410-page volume.

You are completely alone in the infinite library:
- **Day / Night Cycle & Dormitory Rooms**: Bright overhead lights illuminate the library by day before dimming into dark night. Every fifth gallery opens into a vestibule with a **Return Slot**, a walkable **180° Stairwell**, and an enclosed **Sleeping Room** containing four beds. You can sleep in any bed at any time (sleeping when dark fast-forwards until the lights return; sleeping when bright advances 8 hours).
- **The Chasm & Fall Damage**: There are no bridges across the 28-meter chasm. Crossing to the opposite wing requires leaping over the railing and steering across while falling. Falling from a lethal height kills you on impact, fast-forwarding time to the next morning where you wake whole right where you landed.

## Run Locally

```bash
npm install
npm run dev
```

Open `http://localhost:5173`.

## Tests & Build

```bash
npm test
npm run build
```

## Controls

- **WASD / Arrows**: Walk, climb/descend stairs, or steer horizontally across the chasm while falling
- **Shift**: Brisk walk, or tuck into a faster dive while falling
- **Mouse**: Look around
- **E / Left Click**: Pull targeted book, sleep in a dormitory bed, or use the Return Slot (`E` also closes books)
- **F / Space** (at railing): Leap into the chasm · **Space / E** (near a wall while falling): Grab railing / impact balcony
- **J**: Memories & Ledger
- **Esc**: Pause Menu, Archive Verification & `.txt` export, Coordinate Oracle

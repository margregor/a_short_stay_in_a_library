import {
  BookAddress,
  deserializeAddress,
  formatAddressCompact,
  formatAddressFull,
  formatBigIntShort,
  wingName,
} from '../library/constants';
import {
  BabelLibraryEngine,
  SubmissionResult,
  describeCosmicScale,
} from '../library/babelEngine';
import { generateRandomSeed } from '../library/prng';
import {
  MAX_SATCHEL_SIZE,
  SaveData,
  formatEternityTime,
} from '../state/gameState';

function esc(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

export interface TitleScreenCallbacks {
  existingSave: SaveData | null;
  onStartNew: (customName: string, seed: string) => void;
  onResume: () => void;
}

export function renderTitleScreen(container: HTMLElement, cb: TitleScreenCallbacks): HTMLElement {
  const wrap = document.createElement('div');
  wrap.className = 'title-screen';
  const defaultSeed = generateRandomSeed();

  const resumeBlock = cb.existingSave
    ? `<button class="btn btn-primary" id="btn-resume-save">
        Resume Your Stay (${esc(cb.existingSave.customName || 'Unnamed Soul')} · ${esc(formatEternityTime(cb.existingSave.stats.eternitySeconds))})
      </button>`
    : '';

  wrap.innerHTML = `
    <div class="title-card">
      <div class="title-kicker">Based on "A Short Stay in Hell"</div>
      <h1 class="title-heading">A Short Stay in a Library</h1>
      <p class="title-quote">
        "Somewhere upon these shelves stands a single volume of four hundred and ten pages,
        forty lines to the page, eighty characters to the line — the exact, word-for-word
        story of your life. Find it, drop it into any Return Slot, and your stay ends."
      </p>

      <div class="title-form">
        <div>
          <label class="field-label" for="input-name">Your Name (optional — or leave blank for a generated life)</label>
          <input class="text-input" id="input-name" type="text" maxlength="36" placeholder="e.g. Soren Lindholm" />
        </div>
        <div>
          <label class="field-label" for="input-seed">Library Seed</label>
          <div class="seed-row">
            <input class="text-input" id="input-seed" type="text" maxlength="40" value="${esc(defaultSeed)}" />
            <button class="btn btn-sm" id="btn-reroll-seed" type="button">Reroll</button>
          </div>
        </div>
      </div>

      <div class="title-actions">
        ${resumeBlock}
        <button class="btn ${cb.existingSave ? '' : 'btn-primary'}" id="btn-new-eternity">
          ${cb.existingSave ? 'Begin a New Eternity (Overwrites Save)' : 'Begin Eternity'}
        </button>
      </div>

      <div class="title-footnote">
        Pregenerates a unique 410-page life story (1,312,000 characters, 29-symbol alphabet)
        and places it at an exact coordinate inside a procedurally generated Library of Babel.
      </div>
    </div>
  `;

  container.appendChild(wrap);

  const nameInput = wrap.querySelector<HTMLInputElement>('#input-name')!;
  const seedInput = wrap.querySelector<HTMLInputElement>('#input-seed')!;

  wrap.querySelector('#btn-reroll-seed')?.addEventListener('click', () => {
    seedInput.value = generateRandomSeed();
  });

  wrap.querySelector('#btn-resume-save')?.addEventListener('click', () => {
    cb.onResume();
  });

  wrap.querySelector('#btn-new-eternity')?.addEventListener('click', () => {
    const seed = seedInput.value.trim() || generateRandomSeed();
    const btn = wrap.querySelector<HTMLButtonElement>('#btn-new-eternity')!;
    btn.disabled = true;
    btn.textContent = 'Inscribing 410 Pages Into Eternity...';
    requestAnimationFrame(() => {
      setTimeout(() => cb.onStartNew(nameInput.value.trim(), seed), 25);
    });
  });

  return wrap;
}

export interface ReturnSlotModalCallbacks {
  save: SaveData;
  onSubmitBook: (addr: BookAddress) => SubmissionResult;
  onInspectBook: (addr: BookAddress) => void;
  onClose: () => void;
}

export function openReturnSlotModal(
  container: HTMLElement,
  cb: ReturnSlotModalCallbacks
): () => void {
  let lastResult: { addr: BookAddress; result: SubmissionResult } | null = null;

  const backdrop = document.createElement('div');
  backdrop.className = 'modal-backdrop';
  container.appendChild(backdrop);

  const openedAt = performance.now();
  const onKey = (e: KeyboardEvent) => {
    if (performance.now() - openedAt < 80) return;
    if (e.key === 'Escape' || e.key === 'e' || e.key === 'E') {
      e.preventDefault();
      close();
    }
  };
  window.addEventListener('keydown', onKey);

  const close = () => {
    window.removeEventListener('keydown', onKey);
    backdrop.remove();
    cb.onClose();
  };

  const render = () => {
    const floorStr = formatBigIntShort(BigInt(cb.save.position.floor));
    const galStr = formatBigIntShort(BigInt(cb.save.position.gallery));
    const wStr = wingName(cb.save.position.wing);

    const resultHtml = lastResult
      ? `<div class="info-card" style="margin-bottom:14px;border-color:${lastResult.result.isMatch ? 'var(--success)' : 'var(--danger)'};">
          <div class="info-card-title">${lastResult.result.isMatch ? 'EXACT MATCH CONFIRMED' : 'REJECTED'}</div>
          <div class="info-card-meta">${esc(formatAddressCompact(lastResult.addr))} · ${lastResult.result.matchedChars.toLocaleString()} / ${lastResult.result.totalChars.toLocaleString()} (${lastResult.result.matchPercent.toFixed(4)}%)</div>
          <div class="info-card-body" style="font-style:italic;">${esc(lastResult.result.demonVerdict)}</div>
        </div>`
      : '';

    const satchelItems =
      cb.save.satchel.length === 0
        ? `<div class="info-card"><div class="info-card-body">No books carried. Pull a book from a shelf and take it to drop it into the slot.</div></div>`
        : cb.save.satchel
            .map((b, i) => {
              const addr = deserializeAddress(b.address);
              return `
                <div class="info-card" style="display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;">
                  <div>
                    <div class="info-card-title">Volume "${esc(b.spineText)}"</div>
                    <div class="info-card-meta">${esc(formatAddressCompact(addr))}</div>
                  </div>
                  <div style="display:flex;gap:8px;">
                    <button class="btn btn-sm" data-read-satchel="${i}">Read</button>
                    <button class="btn btn-sm btn-primary" data-submit-satchel="${i}">Drop Into Slot</button>
                  </div>
                </div>
              `;
            })
            .join('');

    backdrop.innerHTML = `
      <div class="modal-panel" style="max-width:600px;">
        <div class="modal-header">
          <div>
            <div class="modal-title">Return Slot</div>
            <div class="modal-subtitle">Floor ${esc(floorStr)} · Gallery ${esc(galStr)} · ${esc(wStr)} Wing</div>
          </div>
          <button class="btn btn-sm" id="slot-close">Close [E / Esc]</button>
        </div>
        <div class="modal-body">
          ${resultHtml}
          <div class="card-list">${satchelItems}</div>
        </div>
      </div>
    `;

    backdrop.querySelector('#slot-close')?.addEventListener('click', close);

    backdrop.querySelectorAll<HTMLButtonElement>('[data-submit-satchel]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const idx = Number(btn.dataset.submitSatchel);
        const item = cb.save.satchel[idx];
        if (!item) return;
        const addr = deserializeAddress(item.address);
        const result = cb.onSubmitBook(addr);
        if (result.isMatch) {
          close();
          return;
        }
        lastResult = { addr, result };
        render();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>('[data-read-satchel]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const idx = Number(btn.dataset.readSatchel);
        const item = cb.save.satchel[idx];
        if (!item) return;
        const addr = deserializeAddress(item.address);
        close();
        cb.onInspectBook(addr);
      });
    });
  };

  render();
  return close;
}

export interface JournalModalCallbacks {
  save: SaveData;
  engine: BabelLibraryEngine;
  onInspectBook: (addr: BookAddress, page?: number) => void;
  onDropSatchelIndex: (idx: number) => void;
  onDeleteBookmarkIndex: (idx: number) => void;
  onClose: () => void;
}

export function openJournalModal(container: HTMLElement, cb: JournalModalCallbacks): () => void {
  let tab: 'memories' | 'satchel' | 'stats' = 'memories';
  const backdrop = document.createElement('div');
  backdrop.className = 'modal-backdrop';
  container.appendChild(backdrop);

  const openedAt = performance.now();
  const onKey = (e: KeyboardEvent) => {
    if (performance.now() - openedAt < 80) return;
    if (e.key === 'Escape' || e.key === 'j' || e.key === 'J') {
      e.preventDefault();
      close();
    }
  };
  window.addEventListener('keydown', onKey);

  const close = () => {
    window.removeEventListener('keydown', onKey);
    backdrop.remove();
    cb.onClose();
  };

  const render = () => {
    const p = cb.engine.lifeStory.profile;
    let bodyHtml = '';

    if (tab === 'memories') {
      const memCards = cb.engine.lifeStory.memories
        .map(
          (m) => `
          <div class="info-card">
            <div class="info-card-title">${esc(m.title)}</div>
            <div class="info-card-meta">${esc(m.era)} · Remembered near Page ${m.pageNumber}</div>
            <div class="info-card-body">"${esc(m.excerpt)}..."</div>
          </div>
        `
        )
        .join('');

      bodyHtml = `
        <div class="info-card" style="margin-bottom:14px;border-color:var(--brass);">
          <div class="info-card-title">Who You Were: ${esc(p.fullName)}</div>
          <div class="info-card-meta">
            Born ${esc(p.birthDayOrdinal)} of ${esc(p.birthMonth)}, ${p.birthYear} in ${esc(p.town)} ·
            Lived ${p.deathAge} years · Worked as a ${esc(p.occupation)}
          </div>
          <div class="info-card-body">
            Parents: ${esc(p.motherName)} &amp; ${esc(p.fatherName)} · Sibling: ${esc(p.siblingName)} ·
            Partner: ${esc(p.partnerName)} · Child: ${esc(p.childName)} · Best Friend: ${esc(p.bestFriendName)}.
          </div>
        </div>
        <div class="card-list">${memCards}</div>
      `;
    } else if (tab === 'satchel') {
      const satHtml =
        cb.save.satchel.length === 0
          ? `<div class="info-card"><div class="info-card-body">No books currently carried.</div></div>`
          : cb.save.satchel
              .map((b, i) => {
                const addr = deserializeAddress(b.address);
                return `
                  <div class="info-card" style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap;">
                    <div>
                      <div class="info-card-title">Carried #${i + 1} · "${esc(b.spineText)}"</div>
                      <div class="info-card-meta">${esc(formatAddressCompact(addr))}</div>
                    </div>
                    <div style="display:flex;gap:8px;">
                      <button class="btn btn-sm btn-primary" data-open-sat="${i}">Open</button>
                      <button class="btn btn-sm btn-danger" data-drop-sat="${i}">Discard</button>
                    </div>
                  </div>
                `;
              })
              .join('');

      const bmHtml =
        cb.save.bookmarks.length === 0
          ? `<div class="info-card"><div class="info-card-body">No bookmarked volumes yet.</div></div>`
          : cb.save.bookmarks
              .map((bm, i) => {
                const addr = deserializeAddress(bm.address);
                return `
                  <div class="info-card" style="display:flex;justify-content:space-between;align-items:flex-start;gap:10px;flex-wrap:wrap;">
                    <div>
                      <div class="info-card-title">${esc(bm.label)} (Page ${bm.page})</div>
                      <div class="info-card-meta">${esc(formatAddressCompact(addr))}</div>
                      ${bm.note ? `<div class="info-card-body">${esc(bm.note)}</div>` : ''}
                    </div>
                    <div style="display:flex;gap:8px;">
                      <button class="btn btn-sm" data-open-bm="${i}">Open</button>
                      <button class="btn btn-sm btn-danger" data-del-bm="${i}">Remove</button>
                    </div>
                  </div>
                `;
              })
              .join('');

      bodyHtml = `
        <h3 style="color:var(--brass);margin-bottom:8px;">Carried Books (${cb.save.satchel.length}/${MAX_SATCHEL_SIZE})</h3>
        <div class="card-list" style="margin-bottom:18px;">${satHtml}</div>
        <h3 style="color:var(--brass);margin-bottom:8px;">Bookmarks (${cb.save.bookmarks.length})</h3>
        <div class="card-list">${bmHtml}</div>
      `;
    } else {
      const s = cb.save.stats;
      bodyHtml = `
        <div class="stat-grid">
          <div class="stat-box">
            <div class="stat-label">Time Elapsed</div>
            <div class="stat-value">${esc(formatEternityTime(s.eternitySeconds))}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Books Inspected</div>
            <div class="stat-value">${s.booksInspected.toLocaleString()}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Pages Turned</div>
            <div class="stat-value">${s.pagesTurned.toLocaleString()}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Fraction Searched</div>
            <div class="stat-value">${esc(describeCosmicScale(s.booksInspected))}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Longest Accidental Word</div>
            <div class="stat-value">${s.longestAccidentalWord ? `"${esc(s.longestAccidentalWord)}"` : 'None yet'}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Accidental Words Found</div>
            <div class="stat-value">${s.accidentalWordsFound.toLocaleString()}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Return Slot Submissions</div>
            <div class="stat-value">${s.submissionsMade.toLocaleString()}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Deaths From Falling</div>
            <div class="stat-value">${(s.deaths ?? 0).toLocaleString()}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Deepest Floor</div>
            <div class="stat-value">${esc(formatBigIntShort(BigInt(s.deepestFloorReached)))}</div>
          </div>
          <div class="stat-box">
            <div class="stat-label">Highest Floor</div>
            <div class="stat-value">${esc(formatBigIntShort(BigInt(s.highestFloorReached)))}</div>
          </div>
        </div>
      `;
    }

    backdrop.innerHTML = `
      <div class="modal-panel">
        <div class="modal-header">
          <div>
            <div class="modal-title">Memories &amp; Ledger</div>
            <div class="modal-subtitle">Seed: ${esc(cb.save.worldSeed)}</div>
          </div>
          <button class="btn btn-sm" id="j-close">Close [J / Esc]</button>
        </div>
        <div class="modal-body">
          <div class="tab-bar">
            <button class="tab-btn ${tab === 'memories' ? 'active' : ''}" data-jtab="memories">Memories</button>
            <button class="tab-btn ${tab === 'satchel' ? 'active' : ''}" data-jtab="satchel">Satchel &amp; Bookmarks</button>
            <button class="tab-btn ${tab === 'stats' ? 'active' : ''}" data-jtab="stats">Ledger</button>
          </div>
          ${bodyHtml}
        </div>
      </div>
    `;

    backdrop.querySelector('#j-close')?.addEventListener('click', close);
    backdrop.querySelectorAll<HTMLButtonElement>('[data-jtab]').forEach((b) => {
      b.addEventListener('click', () => {
        tab = b.dataset.jtab as typeof tab;
        render();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>('[data-open-sat]').forEach((b) => {
      b.addEventListener('click', () => {
        const idx = Number(b.dataset.openSat);
        const item = cb.save.satchel[idx];
        if (!item) return;
        close();
        cb.onInspectBook(deserializeAddress(item.address));
      });
    });
    backdrop.querySelectorAll<HTMLButtonElement>('[data-drop-sat]').forEach((b) => {
      b.addEventListener('click', () => {
        cb.onDropSatchelIndex(Number(b.dataset.dropSat));
        render();
      });
    });
    backdrop.querySelectorAll<HTMLButtonElement>('[data-open-bm]').forEach((b) => {
      b.addEventListener('click', () => {
        const bm = cb.save.bookmarks[Number(b.dataset.openBm)];
        if (!bm) return;
        close();
        cb.onInspectBook(deserializeAddress(bm.address), bm.page - 1);
      });
    });
    backdrop.querySelectorAll<HTMLButtonElement>('[data-del-bm]').forEach((b) => {
      b.addEventListener('click', () => {
        cb.onDeleteBookmarkIndex(Number(b.dataset.delBm));
        render();
      });
    });
  };

  render();
  return close;
}

export interface PauseMenuCallbacks {
  save: SaveData;
  engine: BabelLibraryEngine;
  volume: number;
  muted: boolean;
  mouseSensitivity: number;
  onVolumeChange: (v: number) => void;
  onMuteToggle: () => void;
  onSensitivityChange: (s: number) => void;
  onOpenLifeStoryArchive: () => void;
  onTeleportNearTarget: () => void;
  onSaveNow: () => void;
  onResetEternity: () => void;
  onResume: () => void;
}

export function openPauseMenu(container: HTMLElement, cb: PauseMenuCallbacks): () => void {
  let showOracleCoords = false;

  const backdrop = document.createElement('div');
  backdrop.className = 'modal-backdrop';
  container.appendChild(backdrop);

  const openedAt = performance.now();
  const onKey = (e: KeyboardEvent) => {
    if (performance.now() - openedAt < 80) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  };
  window.addEventListener('keydown', onKey);

  const close = () => {
    window.removeEventListener('keydown', onKey);
    backdrop.remove();
    cb.onResume();
  };

  const render = () => {
    const targetAddr = cb.engine.targetAddress;
    backdrop.innerHTML = `
      <div class="modal-panel">
        <div class="modal-header">
          <div>
            <div class="modal-title">Menu &amp; Archive</div>
            <div class="modal-subtitle">Seed: ${esc(cb.save.worldSeed)} · ${esc(cb.engine.lifeStory.profile.fullName)}</div>
          </div>
          <button class="btn btn-sm btn-primary" id="pm-resume">Resume [Esc]</button>
        </div>
        <div class="modal-body">
          <div class="info-card" style="margin-bottom:14px;">
            <div class="info-card-title">Controls</div>
            <div class="info-card-body" style="font-family:var(--mono);font-size:12px;line-height:1.7;">
              <strong>WASD / Arrows</strong>: Walk, climb stairs, or steer while falling · <strong>Shift</strong>: Run / Dive faster<br/>
              <strong>E / Click</strong>: Open book, Sleep in a dormitory bed, Use Return Slot (<strong>E</strong> also closes books)<br/>
              <strong>F / Space</strong> (at railing): Leap into chasm · <strong>Space</strong> (near wall while falling): Grab railing<br/>
              <strong>J</strong>: Memories &amp; Ledger · <strong>Esc</strong>: Menu &amp; Archive
            </div>
          </div>

          <div class="info-card" style="margin-bottom:14px;">
            <div class="info-card-title">Audio &amp; Mouse</div>
            <div style="display:flex;gap:18px;align-items:center;flex-wrap:wrap;margin-top:8px;">
              <label style="font-family:var(--mono);font-size:12px;">
                Volume:
                <input type="range" id="rng-vol" min="0" max="1" step="0.05" value="${cb.volume}" />
              </label>
              <button class="btn btn-sm" id="btn-mute">${cb.muted ? 'Unmute' : 'Mute'}</button>
              <label style="font-family:var(--mono);font-size:12px;">
                Sensitivity:
                <input type="range" id="rng-sens" min="0.0008" max="0.0045" step="0.0002" value="${cb.mouseSensitivity}" />
              </label>
            </div>
          </div>

          <div class="spoiler-box">
            <div class="info-card-title" style="color:#f0b1a3;">Archive Verification &amp; Coordinate Oracle (Spoilers)</div>
            <p style="font-size:16px;color:var(--ink-muted);margin:6px 0 12px;">
              Your 410-page life story was pregenerated and placed at an exact coordinate inside this library.
              You may inspect or export the generated book below, or reveal its coordinates.
            </p>
            <div style="display:flex;gap:10px;flex-wrap:wrap;">
              <button class="btn btn-sm" id="btn-open-archive">Inspect 410-Page Life Story &amp; Export .txt</button>
              <button class="btn btn-sm btn-danger" id="btn-reveal-coords">
                ${showOracleCoords ? 'Hide Coordinates' : 'Reveal True Coordinates'}
              </button>
            </div>

            ${
              showOracleCoords
                ? `<div style="margin-top:12px;">
                    <div class="field-label">Exact Deterministic Library Address:</div>
                    <div class="coord-block">${esc(formatAddressFull(targetAddr))}</div>
                    <button class="btn btn-sm btn-primary" id="btn-mercy-tp">
                      Teleport 1 Gallery Away (Debug / Witness Ending)
                    </button>
                  </div>`
                : ''
            }
          </div>
        </div>
        <div class="modal-footer">
          <div style="display:flex;gap:8px;">
            <button class="btn btn-sm" id="pm-save">Save</button>
            <button class="btn btn-sm btn-danger" id="pm-reset">Start Over</button>
          </div>
          <button class="btn btn-sm btn-primary" id="pm-resume-2">Return</button>
        </div>
      </div>
    `;

    backdrop.querySelector('#pm-resume')?.addEventListener('click', close);
    backdrop.querySelector('#pm-resume-2')?.addEventListener('click', close);

    backdrop.querySelector<HTMLInputElement>('#rng-vol')?.addEventListener('input', (e) => {
      cb.onVolumeChange(parseFloat((e.target as HTMLInputElement).value));
    });
    backdrop.querySelector('#btn-mute')?.addEventListener('click', () => {
      cb.muted = !cb.muted;
      cb.onMuteToggle();
      render();
    });
    backdrop.querySelector<HTMLInputElement>('#rng-sens')?.addEventListener('input', (e) => {
      cb.onSensitivityChange(parseFloat((e.target as HTMLInputElement).value));
    });

    backdrop.querySelector('#btn-open-archive')?.addEventListener('click', () => {
      close();
      cb.onOpenLifeStoryArchive();
    });

    backdrop.querySelector('#btn-reveal-coords')?.addEventListener('click', () => {
      showOracleCoords = !showOracleCoords;
      render();
    });

    backdrop.querySelector('#btn-mercy-tp')?.addEventListener('click', () => {
      close();
      cb.onTeleportNearTarget();
    });

    backdrop.querySelector('#pm-save')?.addEventListener('click', () => {
      cb.onSaveNow();
    });

    backdrop.querySelector('#pm-reset')?.addEventListener('click', () => {
      if (window.confirm('Erase your current stay and return to the Title Screen?')) {
        close();
        cb.onResetEternity();
      }
    });
  };

  render();
  return close;
}

export function openAscensionScreen(
  container: HTMLElement,
  save: SaveData,
  engine: BabelLibraryEngine,
  onContinueExploring: () => void,
  onNewEternity: () => void
): HTMLElement {
  const screen = document.createElement('div');
  screen.className = 'ascension-screen';
  const p = engine.lifeStory.profile;

  screen.innerHTML = `
    <div class="ascension-card">
      <div class="title-kicker" style="color:#8b5d1c;">The Brass Door Opens</div>
      <h1>Your Stay Has Ended</h1>
      <p>
        All 1,312,000 characters matched without a single misplaced comma or letter.
        The overhead lights along the infinite balconies brighten until the oak shelves
        dissolve into warm morning light — the morning light of ${esc(p.street)} in ${esc(p.town)}.
      </p>
      <div class="stat-grid" style="margin:22px 0;text-align:left;">
        <div class="stat-box" style="background:rgba(160,120,55,0.12);border-color:rgba(160,120,55,0.4);">
          <div class="stat-label" style="color:#6d4e1f;">Life</div>
          <div class="stat-value" style="color:#3b260c;">${esc(p.fullName)}</div>
        </div>
        <div class="stat-box" style="background:rgba(160,120,55,0.12);border-color:rgba(160,120,55,0.4);">
          <div class="stat-label" style="color:#6d4e1f;">Duration of Stay</div>
          <div class="stat-value" style="color:#3b260c;">${esc(formatEternityTime(save.stats.eternitySeconds))}</div>
        </div>
        <div class="stat-box" style="background:rgba(160,120,55,0.12);border-color:rgba(160,120,55,0.4);">
          <div class="stat-label" style="color:#6d4e1f;">Volumes Inspected</div>
          <div class="stat-value" style="color:#3b260c;">${save.stats.booksInspected.toLocaleString()}</div>
        </div>
        <div class="stat-box" style="background:rgba(160,120,55,0.12);border-color:rgba(160,120,55,0.4);">
          <div class="stat-label" style="color:#6d4e1f;">Pages Turned</div>
          <div class="stat-value" style="color:#3b260c;">${save.stats.pagesTurned.toLocaleString()}</div>
        </div>
      </div>
      <div style="display:flex;justify-content:center;gap:12px;flex-wrap:wrap;">
        <button class="btn" id="asc-stay" style="color:#2b1c0c;background:#ede0c4;border-color:#9e7330;">Walk the Halls Once More</button>
        <button class="btn btn-primary" id="asc-new">Begin Another Life</button>
      </div>
    </div>
  `;

  container.appendChild(screen);
  screen.querySelector('#asc-stay')?.addEventListener('click', () => {
    screen.remove();
    onContinueExploring();
  });
  screen.querySelector('#asc-new')?.addEventListener('click', () => {
    screen.remove();
    onNewEternity();
  });

  return screen;
}

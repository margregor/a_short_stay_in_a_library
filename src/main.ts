import './styles/main.css';
import {
  BookAddress,
  addressKey,
  deserializeAddress,
  formatBigIntShort,
  serializeAddress,
  wingName,
} from './library/constants';
import { BabelLibraryEngine } from './library/babelEngine';
import { generateRandomSeed } from './library/prng';
import { generateLifeStory } from './story/lifeStoryGenerator';
import { SoundEngine } from './audio/soundEngine';
import {
  MAX_SATCHEL_SIZE,
  SaveData,
  clearSavedGame,
  computeBedWakeSeconds,
  computeNextDayAfterDeath,
  createInitialSaveData,
  formatEternityTime,
  getDaylightFactor,
  isBookInSatchel,
  isLibraryDark,
  loadGameFromStorage,
  saveGameToStorage,
  updateFloorExtremes,
} from './state/gameState';
import { CHASM_HALF_WIDTH, FallTelemetry, HoverTarget, LibraryWorld } from './world/libraryWorld';
import { BookReaderOverlay } from './ui/bookReader';
import {
  openAscensionScreen,
  openJournalModal,
  openPauseMenu,
  openReturnSlotModal,
  renderTitleScreen,
} from './ui/modals';

/**
 * Time rate: 180 simulated seconds per real second (~8 real minutes per 24h day:
 * ~5 min bright overhead light, ~3 min dark night).
 */
const SIM_SECONDS_PER_REAL_SECOND = 180;

class ShortStayGame {
  private canvas: HTMLCanvasElement;
  private uiRoot: HTMLElement;
  private sound = new SoundEngine();

  private engine!: BabelLibraryEngine;
  private save!: SaveData;
  private checkedSet = new Set<string>();
  private world!: LibraryWorld;

  private hudLayer: HTMLElement;
  private fallOverlay: HTMLElement;
  private toastStack: HTMLElement;
  private fadeOverlay: HTMLElement;
  private titleEl: HTMLElement | null = null;

  private modalOpen = false;
  private gameActive = false;

  private lastHudTick = performance.now();
  private autosaveAccumulator = 0;

  constructor() {
    this.canvas = document.querySelector<HTMLCanvasElement>('#library-canvas')!;
    this.uiRoot = document.querySelector<HTMLElement>('#ui-root')!;

    this.hudLayer = document.createElement('div');
    this.hudLayer.className = 'hud-layer';
    this.hudLayer.style.display = 'none';
    this.uiRoot.appendChild(this.hudLayer);

    this.fallOverlay = document.createElement('div');
    this.fallOverlay.className = 'fall-overlay';
    this.fallOverlay.style.display = 'none';
    this.uiRoot.appendChild(this.fallOverlay);

    this.toastStack = document.createElement('div');
    this.toastStack.className = 'toast-stack';
    this.uiRoot.appendChild(this.toastStack);

    this.fadeOverlay = document.createElement('div');
    this.fadeOverlay.className = 'fade-overlay';
    this.uiRoot.appendChild(this.fadeOverlay);

    void this.bootstrap();
  }

  private async bootstrap(): Promise<void> {
    const existingSave = await loadGameFromStorage();

    const previewSeed = existingSave?.worldSeed ?? generateRandomSeed();
    const previewStory = generateLifeStory(previewSeed, existingSave?.customName);
    const previewTarget = existingSave
      ? deserializeAddress(existingSave.targetAddress)
      : undefined;
    this.engine = new BabelLibraryEngine(previewSeed, previewStory, previewTarget);

    this.world = new LibraryWorld(this.canvas, this.engine, this.checkedSet, {
      onPositionChanged: (floor, gallery, wing, lx, lz) => {
        if (!this.save) return;
        this.save.position.floor = floor.toString();
        this.save.position.gallery = gallery.toString();
        this.save.position.wing = wing;
        this.save.position.localX = lx;
        this.save.position.localZ = lz;
        this.save.position.yaw = this.world.yaw;
        this.save.position.pitch = this.world.pitch;
        updateFloorExtremes(this.save, floor);
      },
      onFootstep: () => {
        this.sound.playFootstep();
      },
      onFallStateChanged: (t: FallTelemetry) => {
        if (t.falling) {
          this.fallOverlay.style.display = 'flex';
          this.hudLayer.style.display = 'none';
          const windIntensity = Math.min(1, Math.log10(1 + t.floorsPerSec) / 3.0);
          this.sound.setWindIntensity(windIntensity);

          const grabMsg =
            t.canGrabEdge !== null
              ? t.willBeFatal
                ? `[Space / E] Impact ${wingName(t.canGrabEdge)} balcony (fatal)`
                : `[Space / E] Grab ${wingName(t.canGrabEdge)} railing`
              : `WASD steer · Shift dive`;

          this.fallOverlay.innerHTML = `
            <div class="fall-readout">
              <div class="fall-floor">Floor ${formatBigIntShort(t.floor)}</div>
              <div class="fall-speed">West ${t.distWest}m · East ${t.distEast}m · ${Math.round(t.floorsPerSec).toLocaleString()} fl/s</div>
            </div>
            <div class="fall-action">${grabMsg}</div>
          `;
        } else {
          this.fallOverlay.style.display = 'none';
          this.sound.setWindIntensity(0);
          if (this.gameActive && !this.modalOpen) {
            this.hudLayer.style.display = 'block';
          }
        }
      },
      onFallLanded: (newFloor, newGallery, newWing, fatalDeath, _fallMeters, durationSec) => {
        this.save.stats.chasmFalls++;
        this.save.position.floor = newFloor.toString();
        this.save.position.gallery = newGallery.toString();
        this.save.position.wing = newWing;
        this.save.position.localX = this.world.localX;
        this.save.position.localZ = this.world.localZ;
        updateFloorExtremes(this.save, newFloor);

        if (fatalDeath) {
          this.save.stats.deaths = (this.save.stats.deaths ?? 0) + 1;
          this.sound.playImpactThud();
          this.world.setControlsEnabled(false);

          this.flashBlackout(
            () => {
              this.save.stats.eternitySeconds = computeNextDayAfterDeath(
                this.save.stats.eternitySeconds
              );
              this.world.setDaylight(getDaylightFactor(this.save.stats.eternitySeconds));
              void saveGameToStorage(this.save);
              this.toast(
                `You fell to your death. Woke whole the next morning · ${wingName(newWing)} Wing, Floor ${formatBigIntShort(newFloor)}`
              );
              this.world.setControlsEnabled(true, true);
            },
            true
          );
        } else {
          this.save.stats.eternitySeconds += Math.max(5, Math.round(durationSec * 10));
          this.sound.playFootstep();
          void saveGameToStorage(this.save);
        }
      },
    });

    this.bindGlobalEvents();
    this.showTitleScreen(existingSave);
    this.startUiLoop();
  }

  private showTitleScreen(existingSave: SaveData | null): void {
    this.gameActive = false;
    this.world.attractMode = true;
    this.world.setControlsEnabled(false);
    this.world.setDaylight(1.0);
    this.world.resetHellAtmosphere();
    this.hudLayer.style.display = 'none';

    if (this.titleEl) this.titleEl.remove();
    this.titleEl = renderTitleScreen(this.uiRoot, {
      existingSave,
      onStartNew: (customName, seed) => {
        this.sound.init();
        const story = generateLifeStory(seed, customName);
        this.engine = new BabelLibraryEngine(seed, story);
        this.save = createInitialSaveData(
          seed,
          story.profile.fullName,
          this.engine.targetAddress
        );
        this.checkedSet = new Set();
        this.enterWorld();
        void saveGameToStorage(this.save);
      },
      onResume: () => {
        if (!existingSave) return;
        this.sound.init();
        const story = generateLifeStory(existingSave.worldSeed, existingSave.customName);
        const target = deserializeAddress(existingSave.targetAddress);
        this.engine = new BabelLibraryEngine(existingSave.worldSeed, story, target);
        this.save = existingSave;
        this.checkedSet = new Set(existingSave.checkedBookKeys);
        this.enterWorld();
      },
    });
  }

  private enterWorld(): void {
    if (this.titleEl) {
      this.titleEl.remove();
      this.titleEl = null;
    }
    this.world.setEngine(this.engine, this.checkedSet);
    this.world.setPlayerTransform(
      BigInt(this.save.position.floor),
      BigInt(this.save.position.gallery),
      this.save.position.wing,
      this.save.position.localX,
      this.save.position.localZ,
      this.save.position.yaw,
      this.save.position.pitch
    );
    this.world.setDaylight(getDaylightFactor(this.save.stats.eternitySeconds));
    this.world.attractMode = false;
    this.gameActive = true;
    this.hudLayer.style.display = 'block';
    this.world.setControlsEnabled(true, true);
  }

  private setModalState(open: boolean): void {
    this.modalOpen = open;
    if (open) {
      this.world.setControlsEnabled(false);
      this.hudLayer.style.display = 'none';
    } else if (this.gameActive) {
      this.world.setControlsEnabled(true, true);
      if (!this.world.isFalling) {
        this.hudLayer.style.display = 'block';
      }
    }
  }

  private bindGlobalEvents(): void {
    this.canvas.addEventListener('mousedown', (e) => {
      if (!this.gameActive || this.modalOpen) return;
      this.sound.init();

      if (!this.world.pointerLocked) {
        this.world.requestPointerLock();
      }
      if (this.world.isFalling) return;

      if (e.button === 0 && this.world.currentHover) {
        this.interactWith(this.world.currentHover);
      }
    });

    window.addEventListener('keydown', (e) => {
      if (!this.gameActive) return;

      if (this.world.isFalling) {
        if (e.code === 'Space' || e.code === 'KeyE') {
          e.preventDefault();
          this.world.tryGrabEdgeDuringFall();
        }
        return;
      }

      if (this.modalOpen) return;

      if (e.code === 'KeyE') {
        if (this.world.currentHover) {
          e.preventDefault();
          this.interactWith(this.world.currentHover);
        }
      } else if (e.code === 'KeyF' || e.code === 'Space') {
        if (this.world.canVaultRailing) {
          e.preventDefault();
          this.world.startChasmFall();
        }
      } else if (e.code === 'KeyJ' || e.code === 'KeyB') {
        e.preventDefault();
        this.openJournal();
      } else if (e.code === 'Escape' || e.code === 'KeyP') {
        e.preventDefault();
        this.openPause();
      }
    });
  }

  private interactWith(target: HoverTarget): void {
    if (target.kind === 'book') {
      this.openLibraryBook(target.address);
    } else if (target.kind === 'bed') {
      this.useBed();
    } else if (target.kind === 'chute') {
      this.openReturnSlot();
    }
  }

  private useBed(): void {
    const { newTime, wokeToMorning } = computeBedWakeSeconds(this.save.stats.eternitySeconds);

    this.world.setControlsEnabled(false);
    this.flashBlackout(() => {
      this.save.stats.eternitySeconds = newTime;
      this.world.setDaylight(getDaylightFactor(this.save.stats.eternitySeconds));
      void saveGameToStorage(this.save);
      this.toast(
        wokeToMorning
          ? `The lights click back on · ${formatEternityTime(newTime)}`
          : `Woke · ${formatEternityTime(newTime)}`
      );
      this.world.setControlsEnabled(true, true);
    });
  }

  private openLibraryBook(addr: BookAddress, initialPage = 0): void {
    this.sound.playBookPull();
    this.setModalState(true);

    const key = addressKey(addr);
    if (!this.checkedSet.has(key)) {
      this.checkedSet.add(key);
      this.save.stats.booksInspected++;
      this.save.checkedBookKeys.push(key);
      if (this.save.checkedBookKeys.length > 5000) {
        this.save.checkedBookKeys.shift();
      }
      this.world.markBookCheckedVisual(addr);
    }

    const app = this.engine.getBookAppearance(addr);
    new BookReaderOverlay(this.uiRoot, {
      mode: 'library',
      title: `Volume ${addr.volume + 1} · Shelf ${addr.shelf + 1} · Case ${addr.bookcase + 1}`,
      address: addr,
      spineText: app.spineText,
      isInSatchel: isBookInSatchel(this.save, addr),
      satchelFull: this.save.satchel.length >= MAX_SATCHEL_SIZE,
      initialPage,
      callbacks: {
        getPage: (pageIdx) => this.engine.getPage(addr, pageIdx),
        onPageChanged: (_pageIdx, words) => {
          this.sound.playPageTurn();
          this.save.stats.pagesTurned++;
          this.save.stats.eternitySeconds += 12;
          for (const w of words) {
            this.save.stats.accidentalWordsFound++;
            if (w.length > this.save.stats.longestAccidentalWord.length) {
              this.save.stats.longestAccidentalWord = w;
            }
          }
        },
        onTakeOrDropSatchel: () => {
          const existsIdx = this.save.satchel.findIndex(
            (b) => addressKey(deserializeAddress(b.address)) === key
          );
          if (existsIdx >= 0) {
            this.save.satchel.splice(existsIdx, 1);
            this.toast('Returned volume to shelf.');
            void saveGameToStorage(this.save);
            return false;
          }
          if (this.save.satchel.length >= MAX_SATCHEL_SIZE) {
            this.toast(`Satchel full (${MAX_SATCHEL_SIZE}/${MAX_SATCHEL_SIZE}).`);
            return false;
          }
          this.save.satchel.push({
            address: serializeAddress(addr),
            spineText: app.spineText,
            pickedAtEternitySeconds: this.save.stats.eternitySeconds,
          });
          this.toast('Took volume.');
          void saveGameToStorage(this.save);
          return true;
        },
        onSaveBookmark: (page, label, note) => {
          this.save.bookmarks.unshift({
            address: serializeAddress(addr),
            page,
            label,
            note,
            savedAtEternitySeconds: this.save.stats.eternitySeconds,
          });
          this.toast(`Bookmarked page ${page}.`);
          void saveGameToStorage(this.save);
        },
        onClose: () => {
          this.setModalState(false);
          void saveGameToStorage(this.save);
        },
      },
    });
  }

  private openLifeStoryArchive(): void {
    this.setModalState(true);
    const story = this.engine.lifeStory;
    new BookReaderOverlay(this.uiRoot, {
      mode: 'life-story-archive',
      title: `The Book of Life — ${story.profile.fullName}`,
      lifeStoryForArchive: story,
      callbacks: {
        getPage: (pageIdx) => story.pages[pageIdx],
        onPageChanged: () => {
          this.sound.playPageTurn();
        },
        onClose: () => {
          this.setModalState(false);
        },
      },
    });
  }

  private openReturnSlot(): void {
    this.setModalState(true);
    openReturnSlotModal(this.uiRoot, {
      save: this.save,
      onSubmitBook: (addr) => {
        this.save.stats.submissionsMade++;
        const result = this.engine.evaluateSubmission(addr);
        if (result.isMatch) {
          this.save.hasWon = true;
          this.sound.playAscensionChord();
          this.world.triggerAscensionGlow();
          void saveGameToStorage(this.save);
          setTimeout(() => this.showAscension(), 120);
        } else {
          this.sound.playRejectChute();
          void saveGameToStorage(this.save);
        }
        return result;
      },
      onInspectBook: (addr) => {
        this.openLibraryBook(addr);
      },
      onClose: () => {
        this.setModalState(false);
      },
    });
  }

  private openJournal(): void {
    this.setModalState(true);
    openJournalModal(this.uiRoot, {
      save: this.save,
      engine: this.engine,
      onInspectBook: (addr, page) => {
        this.openLibraryBook(addr, page ?? 0);
      },
      onDropSatchelIndex: (idx) => {
        this.save.satchel.splice(idx, 1);
        void saveGameToStorage(this.save);
      },
      onDeleteBookmarkIndex: (idx) => {
        this.save.bookmarks.splice(idx, 1);
        void saveGameToStorage(this.save);
      },
      onClose: () => {
        this.setModalState(false);
      },
    });
  }

  private openPause(): void {
    this.setModalState(true);
    openPauseMenu(this.uiRoot, {
      save: this.save,
      engine: this.engine,
      volume: this.sound.getVolume(),
      muted: this.sound.isMuted(),
      mouseSensitivity: this.world.mouseSensitivity,
      onVolumeChange: (v) => this.sound.setVolume(v),
      onMuteToggle: () => this.sound.setMuted(!this.sound.isMuted()),
      onSensitivityChange: (s) => {
        this.world.mouseSensitivity = s;
      },
      onOpenLifeStoryArchive: () => this.openLifeStoryArchive(),
      onTeleportNearTarget: () => {
        const t = this.engine.targetAddress;
        const arrivalGallery = t.gallery - 1n;
        const arrivalX = t.wing === 0 ? -(CHASM_HALF_WIDTH + 2.2) : CHASM_HALF_WIDTH + 2.2;
        this.world.setPlayerTransform(t.floor, arrivalGallery, t.wing, arrivalX, 0, Math.PI, 0);
        this.save.position.floor = t.floor.toString();
        this.save.position.gallery = arrivalGallery.toString();
        this.save.position.wing = t.wing;
        this.save.position.localX = arrivalX;
        this.save.position.localZ = 0;
        updateFloorExtremes(this.save, t.floor);
        void saveGameToStorage(this.save);
        this.flashBlackout(() => {
          this.toast(
            `One gallery from Bookcase ${t.bookcase + 1}, Shelf ${t.shelf + 1}, Volume ${t.volume + 1}.`
          );
        });
      },
      onSaveNow: () => {
        void saveGameToStorage(this.save);
        this.toast('Saved.');
      },
      onResetEternity: () => {
        void clearSavedGame().then(() => {
          this.showTitleScreen(null);
        });
      },
      onResume: () => {
        this.setModalState(false);
      },
    });
  }

  private showAscension(): void {
    this.setModalState(true);
    openAscensionScreen(
      this.uiRoot,
      this.save,
      this.engine,
      () => {
        this.world.resetHellAtmosphere();
        this.setModalState(false);
      },
      () => {
        void clearSavedGame().then(() => this.showTitleScreen(null));
      }
    );
  }

  private flashBlackout(midCallback: () => void, deathFlash = false): void {
    if (deathFlash) {
      this.fadeOverlay.classList.add('death');
    } else {
      this.fadeOverlay.classList.remove('death');
    }
    this.fadeOverlay.classList.add('visible');
    setTimeout(() => {
      midCallback();
      setTimeout(() => {
        this.fadeOverlay.classList.remove('visible');
        this.fadeOverlay.classList.remove('death');
      }, deathFlash ? 650 : 320);
    }, 450);
  }

  private toast(msg: string): void {
    const el = document.createElement('div');
    el.className = 'toast';
    el.textContent = msg;
    this.toastStack.appendChild(el);
    setTimeout(() => {
      el.style.transition = 'opacity 0.4s';
      el.style.opacity = '0';
      setTimeout(() => el.remove(), 420);
    }, 3600);
  }

  private startUiLoop(): void {
    const tick = (now: number) => {
      requestAnimationFrame(tick);
      const elapsedMs = now - this.lastHudTick;
      if (elapsedMs < 80) return;
      const dt = Math.min(0.25, elapsedMs / 1000);
      this.lastHudTick = now;

      if (!this.gameActive || !this.save) return;

      if (!this.modalOpen) {
        this.save.stats.eternitySeconds += dt * SIM_SECONDS_PER_REAL_SECOND;
        this.world.setDaylight(getDaylightFactor(this.save.stats.eternitySeconds));

        this.autosaveAccumulator += dt;
        if (this.autosaveAccumulator >= 12) {
          this.autosaveAccumulator = 0;
          void saveGameToStorage(this.save);
        }

        if (!this.world.isFalling) {
          this.renderHud();
        }
      }
    };
    requestAnimationFrame(tick);
  }

  private renderHud(): void {
    const hover = this.world.currentHover;
    let promptLine = '';

    if (hover) {
      if (hover.kind === 'book') {
        const a = hover.address;
        promptLine = `[E] Volume ${a.volume + 1}${hover.isChecked ? ' · checked' : ''}`;
      } else if (hover.kind === 'bed') {
        promptLine = isLibraryDark(this.save.stats.eternitySeconds)
          ? '[E] Sleep until lights return'
          : '[E] Sleep';
      } else if (hover.kind === 'chute') {
        promptLine = `[E] Return Slot${this.save.satchel.length > 0 ? ` (${this.save.satchel.length})` : ''}`;
      }
    }

    const vaultLine = this.world.canVaultRailing ? '[F / Space] Leap into chasm' : '';

    this.hudLayer.innerHTML = `
      <div class="hud-corner-meta">
        Floor ${formatBigIntShort(this.world.floor)} · Gallery ${formatBigIntShort(this.world.gallery)} · ${wingName(this.world.wing)}<br/>
        ${formatEternityTime(this.save.stats.eternitySeconds)}
      </div>

      <div class="crosshair ${hover ? 'active' : ''}"></div>
      ${promptLine ? `<div class="hud-prompt-minimal">${promptLine}</div>` : ''}
      ${vaultLine ? `<div class="hud-sub-hint">${vaultLine}</div>` : ''}
    `;
  }
}

new ShortStayGame();

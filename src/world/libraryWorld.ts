import * as THREE from 'three';
import {
  BOOKCASES_PER_GALLERY,
  BOOKS_PER_SHELF,
  BookAddress,
  SHELVES_PER_BOOKCASE,
  Wing,
  addressKey,
  isKioskGallery,
} from '../library/constants';
import { BabelLibraryEngine } from '../library/babelEngine';

export const GALLERY_LENGTH = 10.0;
export const FLOOR_HEIGHT = 4.2;
/** Wide 28-meter chasm between West Wing (-14) and East Wing (+14), with NO bridges. */
export const CHASM_HALF_WIDTH = 14.0;
export const WALKWAY_WIDTH = 5.0;
export const WALL_OFFSET = CHASM_HALF_WIDTH + WALKWAY_WIDTH; // 19.0
export const EYE_HEIGHT = 1.68;

// Kiosk vestibule, enclosed sleeping dormitory & walkable switchback stairwell geometry
const VESTIBULE_OUTER = WALL_OFFSET + 2.4; // 21.4
const ROOM_OUTER = WALL_OFFSET + 9.4; // 28.4
const STAIR_START_X = VESTIBULE_OUTER; // 21.4
const STAIR_LANDING_X = VESTIBULE_OUTER + 5.0; // 26.4
const STAIR_END_X = ROOM_OUTER; // 28.4

const ACTIVE_GALLERY_RADIUS = 3; // full raycastable books on current floor (-3..+3)
const STRUCTURE_GALLERY_RADIUS = 5; // 11 galleries along Z
const VERTICAL_FLOORS_BELOW = 6;
const VERTICAL_FLOORS_ABOVE = 5;

const FAST_BOOK_PALETTE = [
  0x4a1e1b, 0x243428, 0x1f2a3a, 0x573620, 0x3b2733, 0x2b2623,
  0x62492d, 0x332219, 0x293332, 0x522a24, 0x3e3529, 0x2c2230,
];

function fastHash32(a: number, b: number, c: number, d: number): number {
  let h = (a * 374761393 + b * 668265263 + c * 2147483647 + d * 1274126177) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return (h ^ (h >>> 16)) >>> 0;
}

export type HoverTarget =
  | { kind: 'book'; address: BookAddress; spineText: string; isChecked: boolean }
  | { kind: 'chute'; floor: bigint; gallery: bigint; wing: Wing }
  | { kind: 'bed'; floor: bigint; gallery: bigint; wing: Wing };

export interface FallTelemetry {
  falling: boolean;
  floorsPerSec: number;
  floor: bigint;
  gallery: bigint;
  localX: number;
  distWest: number;
  distEast: number;
  canGrabEdge: Wing | null;
  diving: boolean;
  willBeFatal: boolean;
}

export interface WorldCallbacks {
  onPositionChanged: (
    floor: bigint,
    gallery: bigint,
    wing: Wing,
    localX: number,
    localZ: number
  ) => void;
  onFootstep: () => void;
  onFallStateChanged: (telemetry: FallTelemetry) => void;
  onFallLanded: (
    newFloor: bigint,
    newGallery: bigint,
    newWing: Wing,
    fatalDeath: boolean,
    fallMeters: number,
    fallDurationSeconds: number
  ) => void;
}

interface InteractiveMeta {
  kind: 'chute' | 'bed';
  floor: bigint;
  gallery: bigint;
  wing: Wing;
}

export class LibraryWorld {
  readonly scene: THREE.Scene;
  readonly camera: THREE.PerspectiveCamera;
  readonly renderer: THREE.WebGLRenderer;

  private engine: BabelLibraryEngine;
  private checkedBookKeys: Set<string>;
  private callbacks: WorldCallbacks;

  // Player state in BigInt + local floating-origin coordinates
  floor: bigint = 0n;
  gallery: bigint = 0n;
  wing: Wing = 0;
  localX = -16.2;
  localZ = 1.8;
  localY = 0;
  yaw = 0;
  pitch = 0;

  // Input & camera control state
  private keys = new Set<string>();
  pointerLocked = false;
  controlsEnabled = false;
  mouseSensitivity = 0.0021;
  private relockOnNextGesture = false;
  private lastMouseClientX: number | null = null;
  private lastMouseClientY: number | null = null;

  // Head bob / footsteps
  private walkBobPhase = 0;
  private lastFootstepStep = 0;

  // Chasm falling + 3D aerial control + fall damage tracking
  isFalling = false;
  private fallVelocity = 0;
  private airVelX = 0;
  private airVelZ = 0;
  private fallElapsed = 0;
  private fallDistanceMeters = 0;
  private fallFloorRemainder = 0;

  // Day/Night lighting state (1 = bright day, 0 = dark night)
  private daylight = 1.0;
  private ascensionOverride = false;
  private hemiLight: THREE.HemisphereLight;
  private dirLight: THREE.DirectionalLight;
  private playerLight: THREE.PointLight;
  private galleryLights: THREE.PointLight[] = [];

  // Title-screen gentle orbit mode
  attractMode = true;
  private attractTime = 0;

  // Dynamic rebuilt world groups
  private structureGroup = new THREE.Group();
  private booksGroup = new THREE.Group();
  private interactGroup = new THREE.Group();

  // Instanced raycastable books on current floor
  private booksMesh: THREE.InstancedMesh | null = null;
  private instanceAddresses: BookAddress[] = [];
  private instanceMatrices: THREE.Matrix4[] = [];
  private highlightMesh: THREE.Mesh;

  // Raycasting
  private raycaster = new THREE.Raycaster();
  private interactables: THREE.Object3D[] = [];
  currentHover: HoverTarget | null = null;
  canVaultRailing = false;

  // Shared materials & geometries
  private matStoneFloor: THREE.MeshStandardMaterial;
  private matStairStep: THREE.MeshStandardMaterial;
  private matCeiling: THREE.MeshStandardMaterial;
  private matWall: THREE.MeshStandardMaterial;
  private matOak: THREE.MeshStandardMaterial;
  private matDarkIron: THREE.MeshStandardMaterial;
  private matBrass: THREE.MeshStandardMaterial;
  private matOverheadBulb: THREE.MeshBasicMaterial;
  private matNightLamp: THREE.MeshBasicMaterial;
  private matChuteGlow: THREE.MeshBasicMaterial;
  private matBedMattress: THREE.MeshStandardMaterial;
  private matBedBlanket: THREE.MeshStandardMaterial;
  private matBook: THREE.MeshStandardMaterial;
  private bookGeo: THREE.BoxGeometry;
  private unitBoxGeo: THREE.BoxGeometry;

  private builtAnchorFloor: bigint | null = null;
  private builtAnchorGallery: bigint | null = null;
  private lastTime = performance.now();
  private rafId = 0;

  private readonly dayBg = new THREE.Color(0xd9ccb8);
  private readonly nightBg = new THREE.Color(0x090b10);
  private readonly dayHemiSky = new THREE.Color(0xfff9ee);
  private readonly nightHemiSky = new THREE.Color(0x1e2538);
  private readonly dayHemiGround = new THREE.Color(0xb6a48c);
  private readonly nightHemiGround = new THREE.Color(0x0b0b0e);
  private readonly dayBulbColor = new THREE.Color(0xfffdf2);
  private readonly nightBulbColor = new THREE.Color(0x28231e);

  constructor(
    canvas: HTMLCanvasElement,
    engine: BabelLibraryEngine,
    checkedBookKeys: Set<string>,
    callbacks: WorldCallbacks
  ) {
    this.engine = engine;
    this.checkedBookKeys = checkedBookKeys;
    this.callbacks = callbacks;

    this.scene = new THREE.Scene();
    this.scene.background = this.dayBg.clone();
    this.scene.fog = new THREE.FogExp2(this.dayBg.getHex(), 0.0135);

    this.camera = new THREE.PerspectiveCamera(
      70,
      window.innerWidth / window.innerHeight,
      0.08,
      150
    );

    this.renderer = new THREE.WebGLRenderer({
      canvas,
      antialias: true,
      powerPreference: 'high-performance',
    });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.15;

    this.hemiLight = new THREE.HemisphereLight(
      this.dayHemiSky.getHex(),
      this.dayHemiGround.getHex(),
      1.45
    );
    this.scene.add(this.hemiLight);

    this.dirLight = new THREE.DirectionalLight(0xfff6e5, 0.72);
    this.dirLight.position.set(6, 25, 10);
    this.scene.add(this.dirLight);

    this.playerLight = new THREE.PointLight(0xffe8c2, 0.85, 14, 1.7);
    this.playerLight.position.set(0, 0.25, 0);
    this.camera.add(this.playerLight);
    this.scene.add(this.camera);

    const floorTex = this.createStoneTexture();
    floorTex.wrapS = THREE.RepeatWrapping;
    floorTex.wrapT = THREE.RepeatWrapping;
    floorTex.repeat.set(3, 7);

    this.matStoneFloor = new THREE.MeshStandardMaterial({
      map: floorTex,
      roughness: 0.82,
      metalness: 0.05,
    });
    this.matStairStep = new THREE.MeshStandardMaterial({
      color: 0xb6a892,
      roughness: 0.8,
      metalness: 0.06,
    });
    this.matCeiling = new THREE.MeshStandardMaterial({
      color: 0xc2b39c,
      roughness: 0.88,
      metalness: 0.03,
    });
    this.matWall = new THREE.MeshStandardMaterial({
      color: 0xd0c2ac,
      roughness: 0.86,
      metalness: 0.03,
    });
    this.matOak = new THREE.MeshStandardMaterial({
      color: 0x6b472b,
      roughness: 0.68,
      metalness: 0.06,
    });
    this.matDarkIron = new THREE.MeshStandardMaterial({
      color: 0x2d2c30,
      roughness: 0.45,
      metalness: 0.72,
    });
    this.matBrass = new THREE.MeshStandardMaterial({
      color: 0xcfa355,
      roughness: 0.34,
      metalness: 0.78,
    });
    this.matOverheadBulb = new THREE.MeshBasicMaterial({ color: this.dayBulbColor.clone() });
    this.matNightLamp = new THREE.MeshBasicMaterial({ color: 0xffcc7a });
    this.matChuteGlow = new THREE.MeshBasicMaterial({ color: 0xf4ae44 });
    this.matBedMattress = new THREE.MeshStandardMaterial({
      color: 0xede6d8,
      roughness: 0.9,
    });
    this.matBedBlanket = new THREE.MeshStandardMaterial({
      color: 0x5c6b78,
      roughness: 0.88,
    });
    this.matBook = new THREE.MeshStandardMaterial({
      color: 0xffffff,
      roughness: 0.7,
      metalness: 0.06,
    });

    this.bookGeo = new THREE.BoxGeometry(0.24, 0.34, 0.052);
    this.unitBoxGeo = new THREE.BoxGeometry(1, 1, 1);

    const hlGeo = new THREE.BoxGeometry(0.27, 0.37, 0.068);
    const hlMat = new THREE.MeshBasicMaterial({
      color: 0xffb84d,
      wireframe: true,
      transparent: true,
      opacity: 0.95,
    });
    this.highlightMesh = new THREE.Mesh(hlGeo, hlMat);
    this.highlightMesh.visible = false;
    this.scene.add(this.highlightMesh);

    this.scene.add(this.structureGroup);
    this.scene.add(this.booksGroup);
    this.scene.add(this.interactGroup);

    this.rebuildWorld(true);
    this.applyDaylightLighting();
    this.bindEvents();
    this.startLoop();
  }

  private createStoneTexture(): THREE.CanvasTexture {
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 256;
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = '#a89a84';
    ctx.fillRect(0, 0, 256, 256);

    const tile = 64;
    for (let y = 0; y < 4; y++) {
      for (let x = 0; x < 4; x++) {
        ctx.fillStyle = (x + y) % 2 === 0 ? '#c3b59f' : '#b5a68f';
        ctx.fillRect(x * tile + 2, y * tile + 2, tile - 4, tile - 4);
      }
    }
    for (let i = 0; i < 1600; i++) {
      const px = Math.random() * 256;
      const py = Math.random() * 256;
      ctx.fillStyle = Math.random() > 0.5 ? 'rgba(255,250,240,0.06)' : 'rgba(55,42,28,0.05)';
      ctx.fillRect(px, py, 2, 2);
    }
    return new THREE.CanvasTexture(canvas);
  }

  setDaylight(factor: number): void {
    const clamped = Math.max(0, Math.min(1, factor));
    if (Math.abs(clamped - this.daylight) < 0.002) return;
    this.daylight = clamped;
    if (!this.ascensionOverride) {
      this.applyDaylightLighting();
    }
  }

  private applyDaylightLighting(): void {
    const d = this.daylight;
    const bg = this.nightBg.clone().lerp(this.dayBg, d);
    this.scene.background = bg;
    if (this.scene.fog instanceof THREE.FogExp2) {
      this.scene.fog.color.copy(bg);
      this.scene.fog.density = 0.032 - d * 0.0185;
    }

    this.hemiLight.color.copy(this.nightHemiSky).lerp(this.dayHemiSky, d);
    this.hemiLight.groundColor.copy(this.nightHemiGround).lerp(this.dayHemiGround, d);
    this.hemiLight.intensity = 0.14 + d * 1.38;

    this.dirLight.intensity = 0.02 + d * 0.7;
    this.playerLight.intensity = 0.34 + d * 0.52;
    this.renderer.toneMappingExposure = 0.85 + d * 0.32;

    this.matOverheadBulb.color.copy(this.nightBulbColor).lerp(this.dayBulbColor, d);
    for (const light of this.galleryLights) {
      light.intensity = 0.05 + d * 4.2;
    }
  }

  setEngine(engine: BabelLibraryEngine, checkedBookKeys: Set<string>): void {
    this.engine = engine;
    this.checkedBookKeys = checkedBookKeys;
    this.rebuildWorld(true);
  }

  setPlayerTransform(
    floor: bigint,
    gallery: bigint,
    wing: Wing,
    localX: number,
    localZ: number,
    yaw = 0,
    pitch = 0
  ): void {
    this.floor = floor;
    this.gallery = gallery;
    this.wing = wing;
    const minAbs = CHASM_HALF_WIDTH + 0.5;
    const maxAbs = isKioskGallery(gallery) ? ROOM_OUTER - 0.5 : WALL_OFFSET - 0.95;
    const clampedAbs = Math.max(minAbs, Math.min(maxAbs, Math.abs(localX)));
    this.localX = wing === 0 ? -clampedAbs : clampedAbs;
    this.localZ = localZ;
    this.localY = 0;
    this.yaw = yaw;
    this.pitch = pitch;
    this.isFalling = false;
    this.fallVelocity = 0;
    this.airVelX = 0;
    this.airVelZ = 0;
    this.fallDistanceMeters = 0;
    this.rebuildWorld(true);
  }

  setControlsEnabled(enabled: boolean, tryRelock = false): void {
    this.controlsEnabled = enabled;
    this.lastMouseClientX = null;
    this.lastMouseClientY = null;
    if (!enabled) {
      this.keys.clear();
      this.relockOnNextGesture = false;
      this.exitPointerLock();
    } else if (tryRelock) {
      this.relockOnNextGesture = true;
      this.requestPointerLock();
    }
  }

  markBookCheckedVisual(addr: BookAddress): void {
    const key = addressKey(addr);
    this.checkedBookKeys.add(key);
    if (!this.booksMesh) return;
    for (let i = 0; i < this.instanceAddresses.length; i++) {
      if (addressKey(this.instanceAddresses[i]) === key) {
        const m = this.instanceMatrices[i].clone();
        const pullDir = this.instanceAddresses[i].wing === 0 ? 0.04 : -0.04;
        const pos = new THREE.Vector3();
        const quat = new THREE.Quaternion();
        const scl = new THREE.Vector3();
        m.decompose(pos, quat, scl);
        pos.x += pullDir;
        m.compose(pos, quat, scl);
        this.booksMesh.setMatrixAt(i, m);
        this.booksMesh.instanceMatrix.needsUpdate = true;
        break;
      }
    }
  }

  triggerAscensionGlow(): void {
    this.ascensionOverride = true;
    this.scene.background = new THREE.Color(0xfff5de);
    this.scene.fog = new THREE.FogExp2(0xfff5de, 0.01);
  }

  resetHellAtmosphere(): void {
    this.ascensionOverride = false;
    this.applyDaylightLighting();
  }

  startChasmFall(): void {
    if (this.isFalling || !this.canVaultRailing) return;
    this.isFalling = true;
    this.fallVelocity = 2.0;
    this.fallElapsed = 0;
    this.fallDistanceMeters = 0;
    this.fallFloorRemainder = 0;

    const inwardSign = this.localX < 0 ? 1 : -1;
    this.localX = (this.localX < 0 ? -1 : 1) * (CHASM_HALF_WIDTH - 0.8);
    this.airVelX = inwardSign * 5.2;
    this.airVelZ = -Math.cos(this.yaw) * 2.0;

    this.emitFallTelemetry(false);
  }

  tryGrabEdgeDuringFall(): boolean {
    if (!this.isFalling) return false;
    const edge = this.getGrabbableEdge();
    if (edge === null) return false;
    this.finishFallOnWing(edge);
    return true;
  }

  private getGrabbableEdge(): Wing | null {
    if (this.localX <= -(CHASM_HALF_WIDTH - 2.1)) return 0;
    if (this.localX >= CHASM_HALF_WIDTH - 2.1) return 1;
    return null;
  }

  private isFallFatal(): boolean {
    // Falling ~3+ floors (~11m+) or high impact velocity (>= 15 m/s) is fatal
    return this.fallDistanceMeters >= 11.0 || this.fallVelocity >= 15.0;
  }

  private finishFallOnWing(targetWing: Wing): void {
    if (!this.isFalling) return;
    const duration = this.fallElapsed;
    const fallMeters = this.fallDistanceMeters;
    const fatalDeath = this.isFallFatal();

    this.isFalling = false;
    this.fallVelocity = 0;
    this.airVelX = 0;
    this.airVelZ = 0;
    this.fallElapsed = 0;
    this.fallDistanceMeters = 0;
    this.localY = 0;
    this.wing = targetWing;

    // Land right on the balcony where you impacted (no teleporting to a bed/kiosk)
    this.localX = targetWing === 0 ? -(CHASM_HALF_WIDTH + 0.9) : CHASM_HALF_WIDTH + 0.9;
    if (fatalDeath) {
      this.pitch = 0;
    }

    this.rebuildWorld(true);
    this.callbacks.onFallStateChanged({
      falling: false,
      floorsPerSec: 0,
      floor: this.floor,
      gallery: this.gallery,
      localX: this.localX,
      distWest: 0,
      distEast: 0,
      canGrabEdge: null,
      diving: false,
      willBeFatal: false,
    });
    this.callbacks.onFallLanded(
      this.floor,
      this.gallery,
      this.wing,
      fatalDeath,
      fallMeters,
      duration
    );
  }

  requestPointerLock(): void {
    try {
      const p = this.renderer.domElement.requestPointerLock() as unknown as Promise<void> | undefined;
      if (p && typeof p.catch === 'function') {
        p.catch(() => {
          // Unlocked mouse-look handles immediate camera movement seamlessly
        });
      }
    } catch {
      // ignore
    }
  }

  exitPointerLock(): void {
    if (document.pointerLockElement) {
      try {
        document.exitPointerLock();
      } catch {
        // ignore
      }
    }
  }

  rebuildWorld(force = false): void {
    if (
      !force &&
      this.builtAnchorFloor === this.floor &&
      this.builtAnchorGallery === this.gallery
    ) {
      return;
    }
    this.builtAnchorFloor = this.floor;
    this.builtAnchorGallery = this.gallery;

    this.clearGroup(this.structureGroup);
    this.clearGroup(this.booksGroup);
    this.clearGroup(this.interactGroup);
    this.interactables = [];
    this.galleryLights = [];
    this.instanceAddresses = [];
    this.instanceMatrices = [];
    this.booksMesh = null;

    this.buildCorridorsStairsAndRooms();
    this.buildAllFloorsBookshelvesAndBooks();
    if (!this.ascensionOverride) {
      this.applyDaylightLighting();
    }
  }

  private clearGroup(group: THREE.Group): void {
    while (group.children.length > 0) {
      const child = group.children[0];
      group.remove(child);
      if (child instanceof THREE.Mesh || child instanceof THREE.InstancedMesh) {
        if (child.geometry !== this.bookGeo && child.geometry !== this.unitBoxGeo) {
          child.geometry.dispose();
        }
      }
    }
  }

  private buildCorridorsStairsAndRooms(): void {
    const totalLen = (STRUCTURE_GALLERY_RADIUS * 2 + 1) * GALLERY_LENGTH;
    const deckWidth = WALKWAY_WIDTH;

    for (let dF = -VERTICAL_FLOORS_BELOW; dF <= VERTICAL_FLOORS_ABOVE; dF++) {
      const yBase = dF * FLOOR_HEIGHT;
      const isNearFloor = Math.abs(dF) <= 1;

      for (const wingSign of [-1, 1] as const) {
        const deckX = wingSign * (CHASM_HALF_WIDTH + deckWidth / 2);

        // Main balcony walkway deck
        const deck = new THREE.Mesh(
          new THREE.BoxGeometry(deckWidth, 0.24, totalLen),
          this.matStoneFloor
        );
        deck.position.set(deckX, yBase - 0.12, 0);
        this.structureGroup.add(deck);

        // Continuous chasm wrought-iron railing (NO bridges!)
        const railTop = new THREE.Mesh(
          new THREE.BoxGeometry(0.08, 0.08, totalLen),
          this.matDarkIron
        );
        railTop.position.set(wingSign * (CHASM_HALF_WIDTH + 0.08), yBase + 1.05, 0);
        this.structureGroup.add(railTop);

        const railMid = new THREE.Mesh(
          new THREE.BoxGeometry(0.05, 0.05, totalLen),
          this.matDarkIron
        );
        railMid.position.set(wingSign * (CHASM_HALF_WIDTH + 0.08), yBase + 0.55, 0);
        this.structureGroup.add(railMid);
      }

      // Per-gallery walls, overhead lights, arches, kiosks, staircases & sleeping rooms
      for (let dG = -STRUCTURE_GALLERY_RADIUS; dG <= STRUCTURE_GALLERY_RADIUS; dG++) {
        const gCoord = this.gallery + BigInt(dG);
        const zCenter = dG * GALLERY_LENGTH;
        const kioskHere = isKioskGallery(gCoord);

        for (const wing of [0, 1] as const) {
          const wingSign = wing === 0 ? -1 : 1;
          const wallX = wingSign * (WALL_OFFSET + 0.12);
          const clearH = FLOOR_HEIGHT - 0.24; // strictly below the slab above to prevent floor-seam z-fighting

          // Inner gallery wall: solid on normal galleries; open doorway (zRel in [-1.45, +1.45]) on kiosk galleries
          if (!kioskHere) {
            const wall = new THREE.Mesh(
              new THREE.BoxGeometry(0.24, clearH, GALLERY_LENGTH - 0.004),
              this.matWall
            );
            wall.position.set(wallX, yBase + clearH / 2, zCenter);
            this.structureGroup.add(wall);
          } else {
            for (const segZ of [-3.225, 3.225]) {
              const sideWall = new THREE.Mesh(
                new THREE.BoxGeometry(0.24, clearH, 3.55),
                this.matWall
              );
              sideWall.position.set(wallX, yBase + clearH / 2, zCenter + segZ);
              this.structureGroup.add(sideWall);
            }
            const lintelH = clearH - 3.0;
            const lintel = new THREE.Mesh(
              new THREE.BoxGeometry(0.24, lintelH, 2.9),
              this.matWall
            );
            lintel.position.set(wallX, yBase + 3.0 + lintelH / 2, zCenter);
            this.structureGroup.add(lintel);

            if (Math.abs(dG) <= 3 && Math.abs(dF) <= 2) {
              this.buildKioskRoomAndStairs(dF, gCoord, wing, zCenter, yBase);
            }
          }

          // Overhead daylight fixture strictly below slab above
          const lightBar = new THREE.Mesh(
            new THREE.BoxGeometry(0.32, 0.1, 1.8),
            this.matOverheadBulb
          );
          lightBar.position.set(
            wingSign * (CHASM_HALF_WIDTH + 2.5),
            yBase + clearH - 0.08,
            zCenter
          );
          this.structureGroup.add(lightBar);

          if (isNearFloor) {
            // Gallery divider pillars, ceiling beams & vertical balusters — all strictly inside [yBase, yBase + clearH]
            const pillar = new THREE.Mesh(
              new THREE.BoxGeometry(0.4, clearH, 0.36),
              this.matWall
            );
            pillar.position.set(
              wingSign * (WALL_OFFSET - 0.2),
              yBase + clearH / 2,
              zCenter - GALLERY_LENGTH / 2
            );
            this.structureGroup.add(pillar);

            const chasmPost = new THREE.Mesh(
              new THREE.BoxGeometry(0.16, clearH, 0.16),
              this.matDarkIron
            );
            chasmPost.position.set(
              wingSign * (CHASM_HALF_WIDTH + 0.1),
              yBase + clearH / 2,
              zCenter - GALLERY_LENGTH / 2
            );
            this.structureGroup.add(chasmPost);

            const beam = new THREE.Mesh(
              new THREE.BoxGeometry(deckWidth - 0.04, 0.24, 0.34),
              this.matCeiling
            );
            beam.position.set(
              wingSign * (CHASM_HALF_WIDTH + deckWidth / 2),
              yBase + clearH - 0.12,
              zCenter - GALLERY_LENGTH / 2
            );
            this.structureGroup.add(beam);

            if (dF === 0) {
              for (let bz = -4.5; bz <= 4.5; bz += 1.0) {
                const post = new THREE.Mesh(
                  new THREE.BoxGeometry(0.05, 1.05, 0.05),
                  this.matDarkIron
                );
                post.position.set(
                  wingSign * (CHASM_HALF_WIDTH + 0.08),
                  yBase + 0.525,
                  zCenter + bz
                );
                this.structureGroup.add(post);
              }

              if (Math.abs(dG) <= 2) {
                const light = new THREE.PointLight(0xfff1d6, 4.2, 26, 1.4);
                light.position.set(
                  wingSign * (CHASM_HALF_WIDTH + 2.4),
                  yBase + 3.6,
                  zCenter
                );
                this.structureGroup.add(light);
                this.galleryLights.push(light);
              }
            }
          }
        }
      }
    }
  }

  private buildKioskRoomAndStairs(
    dF: number,
    gCoord: bigint,
    wing: Wing,
    zCenter: number,
    yBase: number
  ): void {
    const wingSign = wing === 0 ? -1 : 1;
    const fCoord = this.floor + BigInt(dF);
    const addBox = (
      w: number,
      h: number,
      d: number,
      absX: number,
      y: number,
      zRel: number,
      mat: THREE.Material,
      meta?: InteractiveMeta
    ) => {
      const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat);
      m.position.set(wingSign * absX, yBase + y, zCenter + zRel);
      if (meta) {
        m.userData = meta;
        this.interactGroup.add(m);
        this.interactables.push(m);
      } else {
        this.structureGroup.add(m);
      }
    };

    // 1. Kiosk Vestibule floor (absX: 19.0..21.4, zRel: -4.6..+4.6) — non-overlapping with corridor (14..19) & dorm (21.4..28.4)
    const clearH = FLOOR_HEIGHT - 0.24; // 3.96m strictly between floor surface (0) and underside of slab above (3.96)
    addBox(2.4, 0.24, 9.2, 20.2, -0.12, 0, this.matStoneFloor);
    // Top cap ceiling only on highest rendered kiosk floor so lower floors never double-slab
    if (dF === 2) {
      addBox(2.4, 0.24, 9.2, 20.2, FLOOR_HEIGHT - 0.12, 0, this.matCeiling);
    }
    // Vestibule north & south end walls (strictly within clearH)
    addBox(2.38, clearH, 0.22, 20.2, clearH / 2, -4.65, this.matWall);
    addBox(2.38, clearH, 0.22, 20.2, clearH / 2, 4.65, this.matWall);

    // 2. Partition wall between Vestibule (21.4) and Dormitory Sleeping Room (zRel: -1.4..+4.6),
    //    leaving a doorway opening at zRel in [+0.7, +2.3]
    addBox(0.22, clearH, 2.08, 21.4, clearH / 2, -0.35, this.matWall); // -1.39 to +0.69
    addBox(0.22, clearH, 2.28, 21.4, clearH / 2, 3.45, this.matWall); // +2.31 to +4.59
    addBox(0.22, clearH - 2.6, 1.6, 21.4, 2.6 + (clearH - 2.6) / 2, 1.5, this.matWall); // doorway lintel

    // 3. Return Slot pedestal inside Vestibule (absX: 21.02, zRel: -0.35)
    const chuteMeta: InteractiveMeta | undefined =
      dF === 0 ? { kind: 'chute', floor: fCoord, gallery: gCoord, wing } : undefined;
    addBox(0.5, 1.35, 0.62, 21.02, 0.675, -0.35, this.matDarkIron, chuteMeta);
    addBox(0.06, 0.09, 0.36, 20.75, 1.08, -0.35, this.matChuteGlow);
    addBox(0.04, 0.18, 0.44, 20.77, 1.08, -0.35, this.matBrass);

    // 4. Enclosed Sleeping Room / Dormitory (absX: 21.4..28.4, zRel: -0.7..+4.6)
    addBox(7.0, 0.24, 5.3, 24.9, -0.12, 1.95, this.matStoneFloor); // floor (also serves as ceiling for floor below!)
    if (dF === 2) {
      addBox(7.0, 0.24, 5.3, 24.9, FLOOR_HEIGHT - 0.12, 1.95, this.matCeiling);
    }
    addBox(0.24, clearH, 5.3, 28.45, clearH / 2, 1.95, this.matWall); // far wall
    addBox(6.88, clearH, 0.24, 24.95, clearH / 2, 4.65, this.matWall); // north wall
    addBox(6.88, clearH, 0.24, 24.95, clearH / 2, -0.7, this.matWall); // south wall

    // Dormitory overhead light bar
    addBox(1.8, 0.1, 0.32, 24.9, clearH - 0.08, 2.0, this.matOverheadBulb);
    if (dF === 0 && Math.abs(Number(gCoord - this.gallery)) <= 1) {
      const roomLight = new THREE.PointLight(0xfff1d6, 3.2, 16, 1.5);
      roomLight.position.set(wingSign * 24.9, yBase + 3.4, zCenter + 2.0);
      this.structureGroup.add(roomLight);
      this.galleryLights.push(roomLight);
    }

    // 4 Narrow Dormitory Beds inside the Sleeping Room!
    const bedMeta: InteractiveMeta | undefined =
      dF === 0 ? { kind: 'bed', floor: fCoord, gallery: gCoord, wing } : undefined;
    const beds: Array<{ absX: number; zRel: number; rotated: boolean }> = [
      { absX: 23.0, zRel: 3.9, rotated: false },
      { absX: 25.8, zRel: 3.9, rotated: false },
      { absX: 27.35, zRel: 2.35, rotated: true },
      { absX: 27.35, zRel: 0.45, rotated: true },
    ];
    for (const b of beds) {
      const lenX = b.rotated ? 1.75 : 0.92;
      const lenZ = b.rotated ? 0.92 : 1.75;
      addBox(lenX, 0.26, lenZ, b.absX, 0.13, b.zRel, this.matOak, bedMeta);
      addBox(lenX * 0.94, 0.2, lenZ * 0.94, b.absX, 0.36, b.zRel, this.matBedMattress, bedMeta);
      addBox(
        b.rotated ? lenX * 0.62 : lenX * 0.96,
        0.06,
        b.rotated ? lenZ * 0.96 : lenZ * 0.62,
        b.rotated ? b.absX - 0.22 : b.absX,
        0.49,
        b.rotated ? b.zRel : b.zRel - 0.22,
        this.matBedBlanket,
        bedMeta
      );
      addBox(
        b.rotated ? 0.34 : 0.56,
        0.12,
        b.rotated ? 0.56 : 0.34,
        b.rotated ? b.absX + 0.58 : b.absX,
        0.52,
        b.rotated ? b.zRel : b.zRel + 0.58,
        this.matBedMattress,
        bedMeta
      );
    }
    const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.07, 8, 8), this.matNightLamp);
    lamp.position.set(wingSign * 22.0, yBase + 2.2, zCenter + 2.5);
    this.structureGroup.add(lamp);

    // 5. Real Walkable 180-Degree Switchback Stairwell (absX: 21.4..28.4, zRel: -4.6..-1.4)
    addBox(6.88, clearH, 0.24, 24.95, clearH / 2, -4.65, this.matWall); // outer south wall
    addBox(6.88, clearH, 0.24, 24.95, clearH / 2, -1.35, this.matWall); // north shaft wall
    addBox(0.24, clearH, 3.3, 28.45, clearH / 2, -3.0, this.matWall); // back shaft wall

    // Physical steps: Flight A (zRel: -4.45..-3.05, climbs Y: 0 -> +2.1 as absX: 21.4 -> 26.4)
    const stepsPerHalf = 12;
    const stepRun = (STAIR_LANDING_X - STAIR_START_X) / stepsPerHalf;
    const stepRise = (FLOOR_HEIGHT / 2) / stepsPerHalf;
    for (let s = 0; s < stepsPerHalf; s++) {
      const sx = STAIR_START_X + (s + 0.5) * stepRun;
      const sy = (s + 1) * stepRise;
      addBox(stepRun - 0.004, stepRise * 1.15, 1.4, sx, sy - stepRise * 0.575, -3.75, this.matStairStep);
    }

    // Mid-landing platform at Y = +2.1 (absX: 26.4..28.32, zRel: -4.5..-1.5)
    addBox(1.92, 0.24, 3.0, 27.36, FLOOR_HEIGHT / 2 - 0.12, -3.0, this.matStairStep);

    // Physical steps: Flight B (zRel: -2.95..-1.55, climbs Y: +2.1 -> +4.2 as absX: 26.4 -> 21.4)
    for (let s = 0; s < stepsPerHalf; s++) {
      const sx = STAIR_LANDING_X - (s + 0.5) * stepRun;
      const sy = FLOOR_HEIGHT / 2 + (s + 1) * stepRise;
      addBox(stepRun - 0.004, stepRise * 1.15, 1.4, sx, sy - stepRise * 0.575, -2.25, this.matStairStep);
    }

    // Center iron divider railing between Flight A & Flight B (zRel: -3.0, absX: 21.4..26.4)
    addBox(4.95, 0.08, 0.08, 23.9, FLOOR_HEIGHT / 2 + 0.9, -3.0, this.matDarkIron);
    for (let px = 21.6; px <= 26.2; px += 1.15) {
      addBox(0.06, clearH, 0.06, px, clearH / 2, -3.0, this.matDarkIron);
    }
  }

  /**
   * Renders real 3D oak bookshelves (back, sides, 5 shelf planks, crown) AND real 3D
   * multicolored leather books on EVERY visible vertical floor (dF = -6..+5) so there is
   * zero pop-in while falling or looking across the chasm.
   */
  private buildAllFloorsBookshelvesAndBooks(): void {
    const floorCount = VERTICAL_FLOORS_BELOW + VERTICAL_FLOORS_ABOVE + 1;
    const galCount = STRUCTURE_GALLERY_RADIUS * 2 + 1;
    const totalBookcases = floorCount * galCount * 2 * BOOKCASES_PER_GALLERY;

    // 1. Batched oak bookcase parts across ALL visible floors (1 InstancedMesh!)
    // Each bookcase has: 1 back + 2 sides + 5 shelves + 1 crown = 9 wooden planks
    const oakPartsInst = new THREE.InstancedMesh(
      this.unitBoxGeo,
      this.matOak,
      totalBookcases * 9
    );
    let oakIdx = 0;

    // 2. Raycastable exact books on current floor (dF = 0, |dG| <= ACTIVE_GALLERY_RADIUS)
    const activeGalCount = ACTIVE_GALLERY_RADIUS * 2 + 1;
    const activeBookTotal =
      activeGalCount * 2 * BOOKCASES_PER_GALLERY * SHELVES_PER_BOOKCASE * BOOKS_PER_SHELF;
    const activeBooksInst = new THREE.InstancedMesh(
      this.bookGeo,
      this.matBook,
      activeBookTotal
    );
    let activeIdx = 0;

    // 3. Real 3D books on ALL other visible floors & outer galleries (16 volumes/shelf visually crisp)
    const bgBooksPerShelf = 16;
    const bgBookcasesCount = totalBookcases - activeGalCount * 2 * BOOKCASES_PER_GALLERY;
    const bgBookTotal = bgBookcasesCount * SHELVES_PER_BOOKCASE * bgBooksPerShelf;
    const bgBooksInst = new THREE.InstancedMesh(
      this.bookGeo,
      this.matBook,
      Math.max(1, bgBookTotal)
    );
    let bgIdx = 0;

    const dummy = new THREE.Object3D();
    const color = new THREE.Color();

    const setOakPart = (
      x: number,
      y: number,
      z: number,
      sx: number,
      sy: number,
      sz: number
    ) => {
      dummy.position.set(x, y, z);
      dummy.rotation.set(0, 0, 0);
      dummy.scale.set(sx, sy, sz);
      dummy.updateMatrix();
      oakPartsInst.setMatrixAt(oakIdx++, dummy.matrix);
    };

    const floorLowSeed = Number(this.floor & 0xffffffffn);
    const galLowSeed = Number(this.gallery & 0xffffffffn);

    for (let dF = -VERTICAL_FLOORS_BELOW; dF <= VERTICAL_FLOORS_ABOVE; dF++) {
      const yBase = dF * FLOOR_HEIGHT;
      const floorInt = (floorLowSeed + dF) | 0;

      for (let dG = -STRUCTURE_GALLERY_RADIUS; dG <= STRUCTURE_GALLERY_RADIUS; dG++) {
        const gCoord = this.gallery + BigInt(dG);
        const zCenter = dG * GALLERY_LENGTH;
        const kioskHere = isKioskGallery(gCoord);
        const galInt = (galLowSeed + dG) | 0;

        const caseOffsets = kioskHere ? [-4.0, -2.35, 2.35, 4.0] : [-3.6, -1.2, 1.2, 3.6];
        const caseWidth = kioskHere ? 1.52 : 2.12;
        const isActiveBookGallery =
          dF === 0 && Math.abs(dG) <= ACTIVE_GALLERY_RADIUS;

        for (const wing of [0, 1] as const) {
          const wingSign = wing === 0 ? -1 : 1;
          const wallX = wingSign * WALL_OFFSET;
          const faceSign = -wingSign;
          const frameDepth = 0.44;
          const caseX = wallX + faceSign * (frameDepth / 2);

          for (let bc = 0; bc < BOOKCASES_PER_GALLERY; bc++) {
            const zCase = zCenter + caseOffsets[bc];

            // Bookcase frame (9 oak parts)
            setOakPart(wallX + faceSign * 0.04, yBase + 1.6, zCase, 0.05, 3.1, caseWidth);
            setOakPart(caseX, yBase + 1.6, zCase - caseWidth / 2, frameDepth, 3.1, 0.06);
            setOakPart(caseX, yBase + 1.6, zCase + caseWidth / 2, frameDepth, 3.1, 0.06);
            setOakPart(caseX, yBase + 3.15, zCase, frameDepth + 0.06, 0.08, caseWidth + 0.06);

            const usableWidth = caseWidth - 0.12;

            for (let sh = 0; sh < SHELVES_PER_BOOKCASE; sh++) {
              const shelfY = yBase + 0.42 + sh * 0.52;
              setOakPart(caseX, shelfY, zCase, frameDepth, 0.04, caseWidth);

              if (isActiveBookGallery) {
                const slotStep = usableWidth / BOOKS_PER_SHELF;
                for (let vol = 0; vol < BOOKS_PER_SHELF; vol++) {
                  const addr: BookAddress = {
                    floor: this.floor,
                    gallery: gCoord,
                    wing,
                    bookcase: bc,
                    shelf: sh,
                    volume: vol,
                  };
                  const app = this.engine.getBookAppearance(addr);
                  const isChecked = this.checkedBookKeys.has(addressKey(addr));

                  const bookZ = zCase - usableWidth / 2 + (vol + 0.5) * slotStep;
                  const bookH = 0.34 * app.heightScale;
                  const pullOut = isChecked ? 0.04 : 0;
                  const bookX = wallX + faceSign * (0.24 + pullOut);

                  dummy.position.set(bookX, shelfY + 0.02 + bookH / 2, bookZ);
                  dummy.rotation.set(app.leanAngle, 0, 0);
                  dummy.scale.set(
                    1.0,
                    app.heightScale,
                    Math.min(1.0, (slotStep * 0.88) / 0.052) * app.thicknessScale
                  );
                  dummy.updateMatrix();

                  activeBooksInst.setMatrixAt(activeIdx, dummy.matrix);
                  color.setHex(app.colorHex);
                  activeBooksInst.setColorAt(activeIdx, color);

                  this.instanceAddresses.push(addr);
                  this.instanceMatrices.push(dummy.matrix.clone());
                  activeIdx++;
                }
              } else {
                const slotStep = usableWidth / bgBooksPerShelf;
                for (let v = 0; v < bgBooksPerShelf; v++) {
                  const h = fastHash32(
                    floorInt,
                    galInt,
                    (wing << 8) | (bc << 4) | sh,
                    v
                  );
                  const hex = FAST_BOOK_PALETTE[h % FAST_BOOK_PALETTE.length];
                  const hScale = 0.86 + ((h >>> 8) & 0xff) / 1500;
                  const bookH = 0.34 * hScale;
                  const bookZ = zCase - usableWidth / 2 + (v + 0.5) * slotStep;
                  const bookX = wallX + faceSign * 0.24;

                  dummy.position.set(bookX, shelfY + 0.02 + bookH / 2, bookZ);
                  dummy.rotation.set((((h >>> 16) & 0xff) / 255 - 0.5) * 0.04, 0, 0);
                  dummy.scale.set(1.0, hScale, (slotStep * 0.9) / 0.052);
                  dummy.updateMatrix();

                  bgBooksInst.setMatrixAt(bgIdx, dummy.matrix);
                  color.setHex(hex);
                  bgBooksInst.setColorAt(bgIdx, color);
                  bgIdx++;
                }
              }
            }
          }
        }
      }
    }

    oakPartsInst.count = oakIdx;
    oakPartsInst.instanceMatrix.needsUpdate = true;
    this.booksGroup.add(oakPartsInst);

    activeBooksInst.count = activeIdx;
    activeBooksInst.instanceMatrix.needsUpdate = true;
    if (activeBooksInst.instanceColor) activeBooksInst.instanceColor.needsUpdate = true;
    activeBooksInst.computeBoundingSphere();
    this.booksMesh = activeBooksInst;
    this.booksGroup.add(activeBooksInst);

    bgBooksInst.count = bgIdx;
    bgBooksInst.instanceMatrix.needsUpdate = true;
    if (bgBooksInst.instanceColor) bgBooksInst.instanceColor.needsUpdate = true;
    this.booksGroup.add(bgBooksInst);
  }

  private bindEvents(): void {
    window.addEventListener('resize', this.onResize);
    window.addEventListener('keydown', this.onKeyDown);
    window.addEventListener('keyup', this.onKeyUp);
    document.addEventListener('pointerlockchange', this.onPointerLockChange);
    document.addEventListener('mousemove', this.onMouseMove);
  }

  dispose(): void {
    cancelAnimationFrame(this.rafId);
    window.removeEventListener('resize', this.onResize);
    window.removeEventListener('keydown', this.onKeyDown);
    window.removeEventListener('keyup', this.onKeyUp);
    document.removeEventListener('pointerlockchange', this.onPointerLockChange);
    document.removeEventListener('mousemove', this.onMouseMove);
    this.renderer.dispose();
  }

  private onResize = (): void => {
    this.camera.aspect = window.innerWidth / window.innerHeight;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(window.innerWidth, window.innerHeight);
  };

  private onKeyDown = (e: KeyboardEvent): void => {
    this.keys.add(e.code);
    if (
      this.controlsEnabled &&
      this.relockOnNextGesture &&
      !this.pointerLocked &&
      e.code !== 'Escape'
    ) {
      this.relockOnNextGesture = false;
      this.requestPointerLock();
    }
  };

  private onKeyUp = (e: KeyboardEvent): void => {
    this.keys.delete(e.code);
  };

  private onPointerLockChange = (): void => {
    this.pointerLocked = document.pointerLockElement === this.renderer.domElement;
    this.lastMouseClientX = null;
    this.lastMouseClientY = null;
    if (this.pointerLocked) {
      this.relockOnNextGesture = false;
    }
  };

  private onMouseMove = (e: MouseEvent): void => {
    if (!this.controlsEnabled) {
      this.lastMouseClientX = null;
      this.lastMouseClientY = null;
      return;
    }

    let dx = 0;
    let dy = 0;

    if (this.pointerLocked) {
      dx = e.movementX;
      dy = e.movementY;
    } else {
      if (this.lastMouseClientX !== null && this.lastMouseClientY !== null) {
        dx = e.clientX - this.lastMouseClientX;
        dy = e.clientY - this.lastMouseClientY;
        if (Math.abs(dx) > 120 || Math.abs(dy) > 120) {
          dx = 0;
          dy = 0;
        }
      }
      this.lastMouseClientX = e.clientX;
      this.lastMouseClientY = e.clientY;
    }

    if (dx === 0 && dy === 0) return;
    this.yaw -= dx * this.mouseSensitivity;
    this.pitch -= dy * this.mouseSensitivity;
    const maxPitch = Math.PI / 2 - 0.06;
    this.pitch = Math.max(-maxPitch, Math.min(maxPitch, this.pitch));
  };

  private startLoop(): void {
    const tick = (now: number) => {
      this.rafId = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - this.lastTime) / 1000);
      this.lastTime = now;

      this.update(dt);
      this.renderer.render(this.scene, this.camera);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  private update(dt: number): void {
    if (this.attractMode) {
      this.attractTime += dt;
      this.camera.position.set(
        -15.6 + Math.sin(this.attractTime * 0.25) * 0.7,
        EYE_HEIGHT + 0.5 + Math.sin(this.attractTime * 0.4) * 0.14,
        Math.cos(this.attractTime * 0.15) * 4.5
      );
      this.camera.lookAt(6, EYE_HEIGHT - 1.2, -16);
      this.highlightMesh.visible = false;
      return;
    }

    if (this.isFalling) {
      this.updateFalling(dt);
      return;
    }

    if (this.controlsEnabled) {
      this.updateMovement(dt);
    }

    const bobOffset =
      this.controlsEnabled && this.isMovingKeyHeld()
        ? Math.sin(this.walkBobPhase) * 0.045
        : 0;
    this.camera.position.set(this.localX, this.localY + EYE_HEIGHT + bobOffset, this.localZ);
    this.camera.rotation.order = 'YXZ';
    this.camera.rotation.set(this.pitch, this.yaw, 0);

    this.canVaultRailing =
      Math.abs(this.localY) < 0.3 &&
      Math.abs(Math.abs(this.localX) - CHASM_HALF_WIDTH) < 1.35;

    if (this.controlsEnabled) {
      this.updateRaycast();
    } else {
      this.currentHover = null;
      this.highlightMesh.visible = false;
    }
  }

  private isMovingKeyHeld(): boolean {
    return (
      this.keys.has('KeyW') ||
      this.keys.has('KeyS') ||
      this.keys.has('KeyA') ||
      this.keys.has('KeyD') ||
      this.keys.has('ArrowUp') ||
      this.keys.has('ArrowDown')
    );
  }

  /**
   * Evaluates whether (x, z) is walkable from currentY and returns the continuous floor height,
   * seamlessly handling main corridors, kiosk vestibules, enclosed sleeping rooms, and 180-deg stairs.
   */
  private sampleWalkableHeight(x: number, z: number, currentY: number): number | null {
    // Stay on current wing (no bridges across the chasm)
    if (this.wing === 0 && x > -(CHASM_HALF_WIDTH + 0.45)) return null;
    if (this.wing === 1 && x < CHASM_HALF_WIDTH + 0.45) return null;

    const absX = Math.abs(x);
    const galShift = Math.round(z / GALLERY_LENGTH);
    const targetGal = this.gallery + BigInt(galShift);
    const zRel = z - galShift * GALLERY_LENGTH;
    const kiosk = isKioskGallery(targetGal);

    const flatLevelMatch = (): number | null => {
      // Allow matching floor 0 (y=0) or floor +1 (y=FLOOR_HEIGHT) right when exiting top of stairs
      if (Math.abs(currentY) <= 0.75) return 0;
      if (Math.abs(currentY - FLOOR_HEIGHT) <= 0.75) return FLOOR_HEIGHT;
      return null;
    };

    // 1. Main corridor walkway
    if (absX >= CHASM_HALF_WIDTH + 0.45 && absX <= WALL_OFFSET - 0.85) {
      return flatLevelMatch();
    }

    if (!kiosk) return null;

    // 2. Archway passage through inner wall into Kiosk Vestibule
    if (absX > WALL_OFFSET - 0.85 && absX <= WALL_OFFSET + 0.35) {
      if (zRel >= -1.15 && zRel <= 1.15) {
        return flatLevelMatch();
      }
      return null;
    }

    // 3. Kiosk Vestibule (between corridor wall & room/stairwell partition)
    if (absX > WALL_OFFSET + 0.35 && absX <= VESTIBULE_OUTER) {
      if (zRel >= -4.35 && zRel <= 4.35) {
        // Keep clear of Return Slot pedestal at absX: 20.6..21.4, zRel: -0.78..+0.08
        if (absX >= 20.55 && zRel >= -0.78 && zRel <= 0.08) return null;
        return flatLevelMatch();
      }
      return null;
    }

    // 4. Doorway into Enclosed Sleeping Room
    if (absX > VESTIBULE_OUTER && absX <= VESTIBULE_OUTER + 0.45) {
      if (zRel >= 0.92 && zRel <= 2.08) {
        return flatLevelMatch();
      }
    }

    // 5. Enclosed Sleeping Room (Dormitory with 4 beds)
    if (absX > VESTIBULE_OUTER + 0.45 && absX <= ROOM_OUTER - 0.4) {
      if (zRel >= -0.32 && zRel <= 4.3) {
        return flatLevelMatch();
      }
    }

    // 6. Walkable 180-degree Switchback Stairwell (absX: 21.4..28.05, zRel: -4.35..-1.65)
    if (absX > STAIR_START_X && absX <= STAIR_END_X - 0.35 && zRel >= -4.35 && zRel <= -1.65) {
      let baseRampY: number | null = null;

      if (absX >= STAIR_LANDING_X) {
        // Mid-landing platform
        baseRampY = FLOOR_HEIGHT / 2;
      } else if (zRel <= -3.22) {
        // Flight A (climbs 0 -> +2.1 as absX increases 21.4 -> 26.4)
        const t = Math.max(0, Math.min(1, (absX - STAIR_START_X) / (STAIR_LANDING_X - STAIR_START_X)));
        baseRampY = t * (FLOOR_HEIGHT / 2);
      } else if (zRel >= -2.78) {
        // Flight B (climbs +2.1 -> +4.2 as absX decreases 26.4 -> 21.4)
        const t = Math.max(0, Math.min(1, (STAIR_LANDING_X - absX) / (STAIR_LANDING_X - STAIR_START_X)));
        baseRampY = FLOOR_HEIGHT / 2 + t * (FLOOR_HEIGHT / 2);
      } else {
        // Center iron railing dividing Flight A & Flight B
        return null;
      }

      if (baseRampY === null) return null;

      // Pick the floor cycle k in {-1, 0, 1} whose stair surface is within step reach of currentY
      let bestH: number | null = null;
      let bestDiff = 0.85;
      for (const k of [-1, 0, 1]) {
        const candidate = k * FLOOR_HEIGHT + baseRampY;
        const diff = Math.abs(candidate - currentY);
        if (diff < bestDiff) {
          bestDiff = diff;
          bestH = candidate;
        }
      }
      return bestH;
    }

    return null;
  }

  private updateMovement(dt: number): void {
    if (this.keys.has('ArrowLeft')) this.yaw += 1.9 * dt;
    if (this.keys.has('ArrowRight')) this.yaw -= 1.9 * dt;

    let forward = 0;
    let right = 0;
    if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) forward += 1;
    if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) forward -= 1;
    if (this.keys.has('KeyD')) right += 1;
    if (this.keys.has('KeyA')) right -= 1;

    if (forward === 0 && right === 0) return;

    const len = Math.hypot(forward, right);
    forward /= len;
    right /= len;

    const sprint = this.keys.has('ShiftLeft') || this.keys.has('ShiftRight');
    const speed = sprint ? 6.2 : 3.7;

    const sinY = Math.sin(this.yaw);
    const cosY = Math.cos(this.yaw);

    const dx = (-sinY * forward + cosY * right) * speed * dt;
    const dz = (-cosY * forward - sinY * right) * speed * dt;

    // Axis-separated smooth slide collision + walkable stair height sampling
    let nextX = this.localX;
    let nextZ = this.localZ;
    let nextY = this.localY;

    const fullH = this.sampleWalkableHeight(this.localX + dx, this.localZ + dz, this.localY);
    if (fullH !== null) {
      nextX = this.localX + dx;
      nextZ = this.localZ + dz;
      nextY = fullH;
    } else {
      const slideXH = this.sampleWalkableHeight(this.localX + dx, this.localZ, this.localY);
      const slideZH = this.sampleWalkableHeight(this.localX, this.localZ + dz, this.localY);
      if (slideXH !== null) {
        nextX = this.localX + dx;
        nextY = slideXH;
      } else if (slideZH !== null) {
        nextZ = this.localZ + dz;
        nextY = slideZH;
      }
    }

    const moved = Math.hypot(nextX - this.localX, nextZ - this.localZ) > 0.0005;
    this.localX = nextX;
    this.localZ = nextZ;
    this.localY = nextY;

    let coordChanged = false;

    // Seamless BigInt floor transition when climbing/descending walkable stairs!
    while (this.localY >= FLOOR_HEIGHT) {
      this.localY -= FLOOR_HEIGHT;
      this.floor += 1n;
      coordChanged = true;
    }
    while (this.localY < 0) {
      this.localY += FLOOR_HEIGHT;
      this.floor -= 1n;
      coordChanged = true;
    }

    // Seamless BigInt gallery transition along corridors
    while (this.localZ > GALLERY_LENGTH / 2) {
      this.localZ -= GALLERY_LENGTH;
      this.gallery += 1n;
      coordChanged = true;
    }
    while (this.localZ < -GALLERY_LENGTH / 2) {
      this.localZ += GALLERY_LENGTH;
      this.gallery -= 1n;
      coordChanged = true;
    }

    if (coordChanged) {
      this.rebuildWorld(false);
    }

    if (moved) {
      this.walkBobPhase += dt * (sprint ? 12.5 : 8.5);
      const stepIndex = Math.floor(this.walkBobPhase / Math.PI);
      if (stepIndex !== this.lastFootstepStep) {
        this.lastFootstepStep = stepIndex;
        this.callbacks.onFootstep();
      }
      this.callbacks.onPositionChanged(
        this.floor,
        this.gallery,
        this.wing,
        this.localX,
        this.localZ
      );
    }
  }

  private updateFalling(dt: number): void {
    this.fallElapsed += dt;

    if (this.keys.has('ArrowLeft')) this.yaw += 1.9 * dt;
    if (this.keys.has('ArrowRight')) this.yaw -= 1.9 * dt;

    // Full horizontal aerial steering with WASD
    let forward = 0;
    let right = 0;
    if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) forward += 1;
    if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) forward -= 1;
    if (this.keys.has('KeyD')) right += 1;
    if (this.keys.has('KeyA')) right -= 1;

    const airAccel = 20.0;
    if (forward !== 0 || right !== 0) {
      const len = Math.hypot(forward, right);
      forward /= len;
      right /= len;
      const sinY = Math.sin(this.yaw);
      const cosY = Math.cos(this.yaw);
      this.airVelX += (-sinY * forward + cosY * right) * airAccel * dt;
      this.airVelZ += (-cosY * forward - sinY * right) * airAccel * dt;
    }

    const drag = Math.exp(-1.15 * dt);
    this.airVelX *= drag;
    this.airVelZ *= drag;
    const horizSpeed = Math.hypot(this.airVelX, this.airVelZ);
    const maxAirSpeed = 12.5;
    if (horizSpeed > maxAirSpeed) {
      const s = maxAirSpeed / horizSpeed;
      this.airVelX *= s;
      this.airVelZ *= s;
    }

    this.localX += this.airVelX * dt;
    this.localZ += this.airVelZ * dt;

    let galleryShifted = false;
    while (this.localZ > GALLERY_LENGTH / 2) {
      this.localZ -= GALLERY_LENGTH;
      this.gallery += 1n;
      galleryShifted = true;
    }
    while (this.localZ < -GALLERY_LENGTH / 2) {
      this.localZ += GALLERY_LENGTH;
      this.gallery -= 1n;
      galleryShifted = true;
    }
    if (galleryShifted) {
      this.rebuildWorld(false);
    }

    const diving = this.keys.has('ShiftLeft') || this.keys.has('ShiftRight');
    if (diving) {
      const diveAccel = 28 + this.fallElapsed * this.fallElapsed * 24;
      this.fallVelocity = Math.min(85000, this.fallVelocity + diveAccel * dt);
    } else {
      const glideTerminal = 28.0;
      if (this.fallVelocity < glideTerminal) {
        this.fallVelocity = Math.min(glideTerminal, this.fallVelocity + 11.5 * dt);
      } else {
        this.fallVelocity = Math.max(glideTerminal, this.fallVelocity * Math.exp(-2.4 * dt));
      }
    }

    const metersFallen = this.fallVelocity * dt;
    this.fallDistanceMeters += metersFallen;
    this.fallFloorRemainder += metersFallen / FLOOR_HEIGHT;

    const wholeFloors = Math.floor(this.fallFloorRemainder);
    if (wholeFloors > 0) {
      this.fallFloorRemainder -= wholeFloors;
      this.floor -= BigInt(wholeFloors);
    }

    // Impact either wing's balcony wall when steering into it
    if (this.fallElapsed > 0.35) {
      if (this.localX <= -(CHASM_HALF_WIDTH + 0.05)) {
        this.finishFallOnWing(0);
        return;
      }
      if (this.localX >= CHASM_HALF_WIDTH + 0.05) {
        this.finishFallOnWing(1);
        return;
      }
    }

    const visualY = (1 - this.fallFloorRemainder) * FLOOR_HEIGHT;
    this.camera.position.set(this.localX, visualY - FLOOR_HEIGHT / 2, this.localZ);
    this.camera.rotation.order = 'YXZ';
    this.camera.rotation.set(this.pitch, this.yaw, 0);

    this.emitFallTelemetry(diving);
  }

  private emitFallTelemetry(diving: boolean): void {
    const distWest = Math.max(0, Math.round(this.localX + CHASM_HALF_WIDTH));
    const distEast = Math.max(0, Math.round(CHASM_HALF_WIDTH - this.localX));
    this.callbacks.onFallStateChanged({
      falling: true,
      floorsPerSec: this.fallVelocity / FLOOR_HEIGHT,
      floor: this.floor,
      gallery: this.gallery,
      localX: this.localX,
      distWest,
      distEast,
      canGrabEdge: this.getGrabbableEdge(),
      diving,
      willBeFatal: this.isFallFatal(),
    });
  }

  private updateRaycast(): void {
    this.raycaster.setFromCamera(new THREE.Vector2(0, 0), this.camera);
    this.raycaster.far = 3.6;

    const objHits = this.raycaster.intersectObjects(this.interactables, false);
    const closestObj = objHits.length > 0 ? objHits[0] : null;

    let closestBook: THREE.Intersection | null = null;
    if (this.booksMesh) {
      const bookHits = this.raycaster.intersectObject(this.booksMesh, false);
      if (bookHits.length > 0 && bookHits[0].instanceId !== undefined) {
        closestBook = bookHits[0];
      }
    }

    if (closestObj && (!closestBook || closestObj.distance <= closestBook.distance)) {
      this.highlightMesh.visible = false;
      const meta = closestObj.object.userData as InteractiveMeta;
      if (meta.kind === 'chute' || meta.kind === 'bed') {
        this.currentHover = {
          kind: meta.kind,
          floor: meta.floor,
          gallery: meta.gallery,
          wing: meta.wing,
        };
      }
      return;
    }

    if (closestBook && closestBook.instanceId !== undefined) {
      const id = closestBook.instanceId;
      const addr = this.instanceAddresses[id];
      const mat = this.instanceMatrices[id];
      if (addr && mat) {
        const pos = new THREE.Vector3();
        const quat = new THREE.Quaternion();
        const scl = new THREE.Vector3();
        mat.decompose(pos, quat, scl);
        const isChecked = this.checkedBookKeys.has(addressKey(addr));
        if (isChecked) {
          pos.x += addr.wing === 0 ? 0.04 : -0.04;
        }
        this.highlightMesh.position.copy(pos);
        this.highlightMesh.quaternion.copy(quat);
        this.highlightMesh.scale.copy(scl);
        this.highlightMesh.visible = true;

        const app = this.engine.getBookAppearance(addr);
        this.currentHover = {
          kind: 'book',
          address: addr,
          spineText: app.spineText,
          isChecked,
        };
        return;
      }
    }

    this.currentHover = null;
    this.highlightMesh.visible = false;
  }
}

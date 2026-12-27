/**
 * The turntable your object stands on. Its ring fills while work is going on.
 * Draws only when something changes, so the graphics card stays free for the engines.
 */
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

export type Surface = 'textured' | 'plain' | 'wire';
export type Light = 'studio' | 'even';

const TABLE = 1; // radius everything else is measured by
const FITS = { across: 0.8, high: 1.35 }; // largest half width and height on the table
const RING = { inner: 1.0, outer: 1.055, segments: 240 };
const TICKS = 72;
const COLOURS = { top: 0xa6a9ac, ring: 0x5b5e61, tick: 0x85888b, progress: 0xf0b434, plain: 0x9a9da0, wire: 0x17191a };
/** Brings the studio light to where a mid grey surface looks mid grey. */
const STUDIO_STRENGTH = 0.8;
const START = { turn: 28, height: 14 };
const DISTANCE = 4.6;
/** Small objects are looked at from this much closer, at most. */
const CLOSEST = 0.78;
const REVEAL_MS = 1100;
const KEY_TURN = Math.PI / 24;
const KEY_ZOOM = 1.12;

const calm = matchMedia('(prefers-reduced-motion: reduce)');

export class Stage {
  private readonly renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(28, 1, 0.05, 50);
  private readonly controls = new OrbitControls(this.camera, this.renderer.domElement);
  private readonly loader = new GLTFLoader();
  private readonly standing = new THREE.Group();
  private readonly progress: THREE.Mesh<THREE.RingGeometry, THREE.MeshBasicMaterial>;
  private readonly lights: Record<Light, THREE.Texture>;
  private readonly plain = new THREE.MeshStandardMaterial({ color: COLOURS.plain, roughness: 0.75 });
  private readonly wire = new THREE.LineBasicMaterial({ color: COLOURS.wire, transparent: true, opacity: 0.32 });
  private readonly shadow: THREE.Mesh;
  private mesh: THREE.Mesh | null = null;
  private lines: THREE.LineSegments | null = null;
  private painted: THREE.Material | null = null;
  private surface: Surface = 'textured';
  private front: [number, number] = [START.turn, START.height];
  private faceCamera = false;
  private reveal = 0;
  private latest = 0;
  private scheduled = false;

  constructor(private readonly host: HTMLElement) {
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.renderer.domElement.tabIndex = 0;
    this.renderer.domElement.setAttribute('aria-label', '3D view. Drag or use the arrow keys to turn, scroll or press plus and minus to zoom.');
    host.append(this.renderer.domElement);

    const generator = new THREE.PMREMGenerator(this.renderer);
    const white = new THREE.Scene();
    white.background = new THREE.Color(1, 1, 1);
    this.lights = { studio: generator.fromScene(new RoomEnvironment(), 0.04).texture, even: generator.fromScene(white).texture };
    this.setLight('studio');

    this.progress = flat(new THREE.RingGeometry(RING.inner, RING.outer, RING.segments, 1, -Math.PI / 2), COLOURS.progress, 0.003);
    this.shadow = flat(new THREE.PlaneGeometry(1, 1), 0xffffff, 0.004);
    this.shadow.material = new THREE.MeshBasicMaterial({ map: softSpot(), transparent: true, depthWrite: false });
    this.shadow.visible = false;
    this.scene.add(this.standing, this.shadow, this.progress, ...turntable());
    this.setProgress(null);

    this.controls.enableDamping = !calm.matches;
    this.controls.enablePan = false;
    this.controls.minDistance = 1.6;
    this.controls.maxDistance = 9;
    this.controls.maxPolarAngle = Math.PI * 0.62;
    this.controls.addEventListener('change', () => this.draw());
    this.renderer.domElement.addEventListener('keydown', (event) => this.moveByKey(event));
    new ResizeObserver(() => this.resize()).observe(host);
    this.resetView();
  }

  /** Where the picture was taken from, so the model first shows the same side. */
  private aim(turn: number, height: number): void {
    const [a, e] = [THREE.MathUtils.degToRad(turn), THREE.MathUtils.degToRad(Math.max(height, 4))];
    const middle = this.standing.userData.height ? this.standing.userData.height / 2 : 0.45;
    this.controls.target.set(0, middle, 0);
    // A narrow window needs more distance to show the whole table.
    const filled = this.standing.userData.height ? Math.max(CLOSEST, this.standing.userData.height / FITS.high) : 1;
    const distance = DISTANCE * Math.max(filled, 1.05 / this.camera.aspect);
    this.camera.position.set(Math.sin(a) * Math.cos(e), Math.sin(e), Math.cos(a) * Math.cos(e)).multiplyScalar(distance);
    this.camera.position.y += middle;
    this.controls.update();
    this.draw();
  }

  get paintedMaterial(): THREE.MeshStandardMaterial | null {
    return this.painted instanceof THREE.MeshStandardMaterial ? this.painted : null;
  }

  resetView(): void {
    this.aim(...this.front);
  }

  private moveByKey(event: KeyboardEvent): void {
    const from = new THREE.Spherical().setFromVector3(this.camera.position.clone().sub(this.controls.target));
    const move: Record<string, () => void> = {
      ArrowLeft: () => (from.theta -= KEY_TURN),
      ArrowRight: () => (from.theta += KEY_TURN),
      ArrowUp: () => (from.phi -= KEY_TURN),
      ArrowDown: () => (from.phi += KEY_TURN),
      '+': () => (from.radius /= KEY_ZOOM),
      '-': () => (from.radius *= KEY_ZOOM),
    };
    if (!move[event.key]) return;
    event.preventDefault();
    move[event.key]();
    from.phi = THREE.MathUtils.clamp(from.phi, 0.05, this.controls.maxPolarAngle);
    from.radius = THREE.MathUtils.clamp(from.radius, this.controls.minDistance, this.controls.maxDistance);
    this.camera.position.setFromSpherical(from).add(this.controls.target);
    this.draw();
  }

  clear(): void {
    this.latest++;
    this.empty();
    this.front = [START.turn, START.height];
    this.resetView();
  }

  private empty(): void {
    this.standing.traverse((part) => part instanceof THREE.Mesh && part.geometry.dispose());
    this.standing.clear();
    this.standing.userData.height = 0;
    this.lines?.geometry.dispose();
    this.mesh = this.lines = null;
    this.shadow.visible = false;
    if (this.painted instanceof THREE.MeshStandardMaterial) {
      this.painted.map?.dispose();
      this.painted.roughnessMap?.dispose();
    }
    this.painted?.dispose();
    this.painted = null;
  }

  /** A picture stands on the table like a cut-out card, always facing you. */
  async showPicture(url: string): Promise<void> {
    const ticket = ++this.latest;
    const texture = await new THREE.TextureLoader().setCrossOrigin('anonymous').loadAsync(url);
    if (ticket !== this.latest) return texture.dispose();
    texture.colorSpace = THREE.SRGBColorSpace;
    this.empty();
    const { width, height } = texture.image as { width: number; height: number };
    const size = Math.min((FITS.across * 2) / width, FITS.high / height);
    const material = new THREE.MeshBasicMaterial({ map: texture, transparent: true, side: THREE.DoubleSide });
    const card = new THREE.Mesh(new THREE.PlaneGeometry(width * size, height * size), material);
    card.position.y = (height * size) / 2 + 0.01;
    this.painted = material;
    this.faceCamera = true;
    this.standing.rotation.y = 0;
    this.standing.userData.height = height * size;
    this.standing.add(card);
    this.front = [0, 8];
    this.resetView();
  }

  /** Returns the model's surface, for drawing its UV map. Nothing when another request overtook it. */
  async showModel(url: string, view: [number, number], keepView: boolean, reveal: boolean): Promise<THREE.Mesh | null> {
    const ticket = ++this.latest;
    const model = await this.loader.loadAsync(url);
    if (ticket !== this.latest) return null;
    let mesh: THREE.Mesh | null = null;
    model.scene.traverse((part) => part instanceof THREE.Mesh && (mesh = part));
    if (!mesh) throw new Error('The model file is empty');
    const found = mesh as THREE.Mesh;
    this.empty();
    const box = new THREE.Box3().setFromObject(model.scene);
    const [size, centre] = [box.getSize(new THREE.Vector3()), box.getCenter(new THREE.Vector3())];
    const scale = Math.min(FITS.across / (Math.hypot(size.x, size.z) / 2), FITS.high / size.y);
    model.scene.scale.setScalar(scale);
    model.scene.position.set(-centre.x * scale, -box.min.y * scale, -centre.z * scale);
    this.standing.add(model.scene);
    this.standing.userData.height = size.y * scale;
    this.shadow.scale.set(size.x * scale * 1.35, size.z * scale * 1.35, 1);
    this.shadow.visible = true;
    this.faceCamera = false;
    this.standing.rotation.y = 0;
    this.mesh = found;
    this.painted = found.material as THREE.Material;
    this.setSurface(this.surface);
    this.front = view;
    if (!keepView) this.resetView();
    if (reveal && !calm.matches) this.reveal = performance.now();
    this.draw();
    return found;
  }

  setSurface(surface: Surface): void {
    this.surface = surface;
    if (!this.mesh || !this.painted) return;
    this.mesh.material = surface === 'textured' ? this.painted : this.plain;
    if (surface === 'wire' && !this.lines) {
      this.lines = new THREE.LineSegments(new THREE.WireframeGeometry(this.mesh.geometry), this.wire);
      // The surface sinks a little, so its own lines stay in front of it.
      Object.assign(this.plain, { polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
      this.mesh.add(this.lines);
    }
    if (this.lines) this.lines.visible = surface === 'wire';
    this.draw();
  }

  setLight(light: Light): void {
    this.scene.environment = this.lights[light];
    this.scene.environmentIntensity = light === 'studio' ? STUDIO_STRENGTH : 1;
    this.draw();
  }

  /** 0 to 1 while work is going on, null when there is none. */
  setProgress(share: number | null): void {
    this.progress.visible = share !== null;
    this.progress.geometry.setDrawRange(0, Math.round((share ?? 0) * RING.segments) * 6);
    this.draw();
  }

  private resize(): void {
    const { clientWidth: width, clientHeight: height } = this.host;
    if (!width || !height) return;
    this.renderer.setSize(width, height);
    const before = this.camera.aspect;
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    if (Math.abs(before - this.camera.aspect) > 0.15) this.resetView();
    this.render();
  }

  private draw(): void {
    if (this.scheduled) return;
    this.scheduled = true;
    requestAnimationFrame(() => {
      this.scheduled = false;
      this.controls.update(); // asks for the next picture itself while still gliding
      this.render();
    });
  }

  private render(): void {
    if (this.faceCamera) this.standing.rotation.y = this.controls.getAzimuthalAngle();
    if (this.reveal) {
      const share = Math.min(1, (performance.now() - this.reveal) / REVEAL_MS);
      this.standing.rotation.y = -Math.PI * 0.6 * (1 - share) ** 3;
      if (share < 1) this.draw();
      else this.reveal = 0;
    }
    this.renderer.render(this.scene, this.camera);
  }
}

function flat(geometry: THREE.RingGeometry | THREE.PlaneGeometry | THREE.CircleGeometry, colour: number, height: number) {
  const mesh = new THREE.Mesh(geometry, new THREE.MeshBasicMaterial({ color: colour })) as unknown as
    THREE.Mesh<THREE.RingGeometry, THREE.MeshBasicMaterial>;
  mesh.rotation.x = -Math.PI / 2;
  mesh.position.y = height;
  return mesh;
}

function turntable(): THREE.Object3D[] {
  const ticks = new THREE.InstancedMesh(new THREE.PlaneGeometry(0.006, 0.035), new THREE.MeshBasicMaterial({ color: COLOURS.tick }), TICKS);
  const place = new THREE.Object3D();
  for (let i = 0; i < TICKS; i++) {
    const angle = (i / TICKS) * Math.PI * 2;
    place.rotation.set(-Math.PI / 2, 0, angle);
    place.scale.set(1, i % 6 === 0 ? 2 : 1, 1);
    const radius = TABLE - 0.035 - (i % 6 === 0 ? 0.0175 : 0);
    place.position.set(Math.sin(angle) * -radius, 0.002, Math.cos(angle) * -radius);
    place.updateMatrix();
    ticks.setMatrixAt(i, place.matrix);
  }
  return [
    flat(new THREE.CircleGeometry(TABLE, 128), COLOURS.top, 0),
    flat(new THREE.RingGeometry(RING.inner, RING.outer, 128), COLOURS.ring, 0.001),
    ticks,
  ];
}

/** A soft dark spot that ties the object to the table. */
function softSpot(): THREE.Texture {
  const canvas = Object.assign(document.createElement('canvas'), { width: 256, height: 256 });
  const context = canvas.getContext('2d')!;
  const fade = context.createRadialGradient(128, 128, 0, 128, 128, 128);
  fade.addColorStop(0, 'rgba(20,22,24,.55)');
  fade.addColorStop(0.55, 'rgba(20,22,24,.28)');
  fade.addColorStop(1, 'rgba(20,22,24,0)');
  context.fillStyle = fade;
  context.fillRect(0, 0, 256, 256);
  return new THREE.CanvasTexture(canvas);
}

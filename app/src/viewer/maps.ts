/** Shows a model's textures flat, with or without the outlines of its UV pieces. */
import type { BufferAttribute, Mesh, MeshStandardMaterial } from 'three';
import { h } from '../ui/dom';

export type MapKind = 'uv' | 'colour' | 'roughness' | 'metal';
const SIZE = 2048;
const MOST_ZOOM = 12;
const MEANING: Record<MapKind, string> = {
  uv: 'Orange lines are the edges of the UV pieces',
  colour: '',
  roughness: 'Dark is shiny, light is matt',
  metal: 'White is metal, black is not',
};

export class Maps {
  readonly element = h('div', { class: 'maps', hidden: true });
  private readonly canvas = h('canvas', { width: SIZE, height: SIZE });
  private readonly meaning = h('p', {});
  private zoom = 1;
  private at = { x: 0, y: 0 };

  constructor() {
    this.element.append(h('div', { class: 'sheet' }, this.canvas), this.meaning);
    this.element.addEventListener('wheel', (event) => {
      event.preventDefault();
      const zoom = Math.min(MOST_ZOOM, Math.max(1, this.zoom * Math.exp(-event.deltaY * 0.0015)));
      // The point under the mouse stays where it is.
      const box = this.element.getBoundingClientRect();
      const [x, y] = [event.clientX - box.left - box.width / 2, event.clientY - box.top - box.height / 2];
      const grown = zoom / this.zoom;
      this.at = zoom === 1 ? { x: 0, y: 0 } : { x: x - (x - this.at.x) * grown, y: y - (y - this.at.y) * grown };
      this.zoom = zoom;
      this.place();
    }, { passive: false });
    this.element.addEventListener('pointerdown', (event) => this.element.setPointerCapture(event.pointerId));
    this.element.addEventListener('pointermove', (event) => {
      if (!event.buttons || this.zoom === 1) return;
      this.at = { x: this.at.x + event.movementX, y: this.at.y + event.movementY };
      this.place();
    });
  }

  private place(): void {
    this.canvas.style.transform = `translate(${this.at.x}px, ${this.at.y}px) scale(${this.zoom})`;
  }

  reset(): void {
    [this.zoom, this.at] = [1, { x: 0, y: 0 }];
    this.place();
  }

  draw(kind: MapKind, mesh: Mesh, painted: MeshStandardMaterial): void {
    const context = this.canvas.getContext('2d', { willReadFrequently: true })!;
    const source = (kind === 'uv' || kind === 'colour' ? painted.map : painted.roughnessMap)?.image as CanvasImageSource | undefined;
    if (!source) return;
    this.meaning.textContent = MEANING[kind];
    context.globalAlpha = 1;
    context.drawImage(source, 0, 0, SIZE, SIZE);
    if (kind === 'roughness' || kind === 'metal') this.showChannel(context, kind === 'roughness' ? 1 : 2);
    if (kind === 'uv') this.drawPieces(context, mesh);
  }

  /** glTF keeps roughness in the green channel and metal in the blue one. */
  private showChannel(context: CanvasRenderingContext2D, channel: number): void {
    const pixels = context.getImageData(0, 0, SIZE, SIZE);
    for (let i = 0; i < pixels.data.length; i += 4) pixels.data.fill(pixels.data[i + channel], i, i + 3);
    context.putImageData(pixels, 0, 0);
  }

  /** Dims the colours and draws every piece's outline: edges that belong to one triangle only. */
  private drawPieces(context: CanvasRenderingContext2D, mesh: Mesh): void {
    context.fillStyle = 'rgba(38,40,42,.55)';
    context.fillRect(0, 0, SIZE, SIZE);
    const uv = mesh.geometry.getAttribute('uv') as BufferAttribute;
    const corners = mesh.geometry.index!.array;
    const vertices = uv.count;
    const uses = new Map<number, number>();
    const inner = new Path2D();
    const line = (path: Path2D, a: number, b: number) => {
      path.moveTo(uv.getX(a) * SIZE, uv.getY(a) * SIZE);
      path.lineTo(uv.getX(b) * SIZE, uv.getY(b) * SIZE);
    };
    for (let t = 0; t < corners.length; t += 3) {
      for (let k = 0; k < 3; k++) {
        const [a, b] = [corners[t + k], corners[t + ((k + 1) % 3)]];
        const key = Math.min(a, b) * vertices + Math.max(a, b);
        if (!uses.has(key)) line(inner, a, b);
        uses.set(key, (uses.get(key) ?? 0) + 1);
      }
    }
    const outline = new Path2D();
    uses.forEach((times, key) => times === 1 && line(outline, Math.floor(key / vertices), key % vertices));
    context.strokeStyle = 'rgba(255,255,255,.22)';
    context.lineWidth = 0.75;
    context.stroke(inner);
    context.strokeStyle = '#f0b434';
    context.lineWidth = 2.5;
    context.stroke(outline);
  }
}

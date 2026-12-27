/** Small building blocks for the page. */
import {
  Box, Check, ChevronDown, CircleAlert, Download, FolderOpen, Grid3x3, House, Image, Images, Layers, Lightbulb, Map, Palette,
  Pencil, Plus, RotateCcw, Save, Search, Settings, Shapes, Sparkles, Trash2, Waves, X, createElement, type IconNode,
} from 'lucide';

const icons = {
  alert: CircleAlert, check: Check, colour: Palette, create: Sparkles, down: ChevronDown, download: Download, folder: FolderOpen,
  gallery: Images, home: House, light: Lightbulb, map: Map, metal: Layers, model: Box, pencil: Pencil, picture: Image, plain: Shapes,
  plus: Plus, reset: RotateCcw, roughness: Waves, save: Save, search: Search, settings: Settings, trash: Trash2, wire: Grid3x3, x: X,
} satisfies Record<string, IconNode>;
export type IconName = keyof typeof icons;

export function icon(name: IconName): SVGElement {
  const svg = createElement(icons[name]);
  svg.setAttribute('aria-hidden', 'true');
  svg.classList.add('icon');
  return svg;
}

type Child = Node | string | null | undefined | false;
type Properties<T> = Partial<Omit<T, 'style'>> & { class?: string; data?: Record<string, string>; aria?: Record<string, string> };

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K, properties: Properties<HTMLElementTagNameMap[K]> = {}, ...children: Child[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  const { class: className, data, aria, ...rest } = properties;
  if (className) element.className = className;
  for (const [key, value] of Object.entries(data ?? {})) element.dataset[key] = value;
  for (const [key, value] of Object.entries(aria ?? {})) element.setAttribute(key === 'role' ? key : `aria-${key}`, value);
  Object.assign(element, rest);
  element.append(...children.filter((child): child is Node | string => !!child));
  return element;
}

interface ButtonOptions { icon?: IconName; look?: 'main' | 'plain' | 'quiet'; title?: string; class?: string }

export function button(label: string, run: () => void, options: ButtonOptions = {}): HTMLButtonElement {
  return h('button', { type: 'button', class: `button ${options.look ?? 'plain'} ${options.class ?? ''}`, onclick: run, title: options.title ?? '' },
    options.icon && icon(options.icon), h('span', {}, label));
}

/** A button that is only an icon; the label is for tooltips and screen readers. */
export function iconButton(name: IconName, label: string, run: () => void): HTMLButtonElement {
  return h('button', { type: 'button', class: 'button quiet only-icon', onclick: run, title: label, aria: { label } }, icon(name));
}

export interface Choice<T> { value: T; label: string; icon?: IconName; note?: string }

/** One of several, like a row of switches. Arrow keys work because these are radio buttons. */
export function segmented<T extends string | number>(label: string, choices: Choice<T>[], onPick: (value: T) => void) {
  const name = `choice-${label}`.replaceAll(' ', '-');
  const inputs = choices.map((choice) => h('input', { type: 'radio', name, value: String(choice.value), onchange: () => onPick(choice.value) }));
  const element = h('div', { class: 'segmented', aria: { role: 'radiogroup', label } },
    ...choices.map((choice, i) => h('label', { title: choice.label }, inputs[i], choice.icon && icon(choice.icon), h('span', {}, choice.label))));
  return {
    element,
    set: (value: T | null) => inputs.forEach((input, i) => (input.checked = choices[i].value === value)),
  };
}

export function field(label: string, control: HTMLElement): HTMLElement {
  return h('label', { class: 'field' }, h('span', {}, label), control);
}

export function select<T extends string | number>(choices: Choice<T>[], onPick: (value: T) => void) {
  const element = h('select', { onchange: () => onPick(choices[element.selectedIndex].value) },
    ...choices.map((choice) => h('option', { value: String(choice.value) }, choice.label)));
  return { element: h('span', { class: 'select' }, element, icon('down')), set: (value: T) => void (element.value = String(value)) };
}

const number = new Intl.NumberFormat('en-GB');
export const count = (value: number) => number.format(value);
export function bytes(value: number): string {
  return value < 1e8 ? `${Math.ceil(value / 1e6)}\u00a0MB` : `${(value / 1e9).toFixed(1)}\u00a0GB`;
}
export function duration(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

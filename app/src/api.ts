/** Everything the window asks of the core, and the shapes that come back. */
import { convertFileSrc, invoke } from '@tauri-apps/api/core';

export type Quality = 'fast' | 'fine';
export interface Recipe { quality: Quality; versions: number; triangles: number; texture: number }
export interface Settings { models_folder: string; library_folder: string; recipe: Recipe }
export interface Pack {
  id: string; name: string; purpose: string; made_of: string; licence: string;
  size: number; missing: number; ready: boolean;
}
export interface Version { glb: string; preview: string; seed: number; off: number | null }
export interface Model {
  recipe: Recipe; versions: Version[]; chosen: number; closest: number;
  triangles: number; uv_pieces: number | null; view: [number, number]; seconds: number;
}
export interface Item {
  id: string; name: string; created: number; prompt: string | null; exact: boolean; seed: number; model: Model | null;
}
export type JobState = 'waiting' | 'working' | 'done' | 'failed' | 'cancelled';
export interface Job {
  id: number; kind: 'picture' | 'model' | 'download'; title: string; item: string | null; state: JobState;
  steps: string[]; step: number; done: number; detail: string | null;
  started: number | null; ended: number | null;
  problem: { message: string; hint: string | null; log: string[] } | null;
}
export type JobRequest =
  | { kind: 'picture'; prompt: string; exact: boolean; seed: number }
  | { kind: 'model'; item: string; recipe: Recipe; seed: number }
  | { kind: 'download'; pack: string };
export interface Overview { settings: Settings; packs: Pack[]; missing_builds: string[]; items: Item[]; jobs: Job[] }

export const api = {
  overview: () => invoke<Overview>('overview'),
  submit: (request: JobRequest) => invoke<number>('submit', { request }),
  cancel: (id: number) => invoke<void>('cancel', { id }),
  forget: (id: number) => invoke<void>('forget', { id }),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  addPicture: (path: string) => invoke<Item>('add_picture', { path }),
  pastePicture: (name: string, bytes: ArrayBuffer) =>
    invoke<Item>('paste_picture', bytes, { headers: { 'picture-name': encodeURIComponent(name) } }),
  choosePicture: () => invoke<Item | null>('choose_picture'),
  chooseFolder: (start: string) => invoke<string | null>('choose_folder', { start }),
  rename: (id: string, name: string) => invoke<Item>('rename_item', { id, name }),
  chooseVersion: (id: string, version: number) => invoke<Item>('choose_version', { id, version }),
  remove: (id: string) => invoke<void>('delete_item', { id }),
  exportModel: (id: string) => invoke<string | null>('export_model', { id }),
  showItem: (id: string) => invoke<void>('show_item', { id }),
  showFile: (path: string) => invoke<void>('show_file', { path }),
  quit: () => invoke<void>('quit'),
};

export function fileUrl(settings: Settings, item: Item, file: string): string {
  const slash = settings.library_folder.startsWith('/') ? '/' : '\\';
  return convertFileSrc([settings.library_folder, item.id, file].join(slash));
}

/** The picture that stands for an item: its chosen model, or what it was made from. */
export function coverUrl(settings: Settings, item: Item): string {
  return fileUrl(settings, item, item.model ? item.model.versions[item.model.chosen].preview : 'picture.png');
}

/** What the window knows, and who wants to hear when it changes. */
import { listen } from '@tauri-apps/api/event';
import { api, type Item, type Job, type JobRequest, type Overview, type Recipe } from './api';
import { toast } from './ui/toast';

export type View = 'create' | 'gallery' | 'settings';

interface State extends Overview { view: View; selected: string | null }

let state: State;
const listeners: (() => void)[] = [];
/** What each job was asked to do, so it can be tried again. */
const requests = new Map<number, JobRequest>();

export const get = () => state;
export const onChange = (listener: () => void) => void listeners.push(listener);
const changed = () => listeners.forEach((listener) => listener());

export const isActive = (job: Job) => job.state === 'waiting' || job.state === 'working';
export const selectedItem = (): Item | undefined => state.items.find((item) => item.id === state.selected);
export const pack = (id: string) => state.packs.find((p) => p.id === id);
export const activeJobFor = (item: string) => state.jobs.find((job) => job.item === item && isActive(job));
export const newSeed = () => Math.floor(Math.random() * 2 ** 31);

export async function start(): Promise<void> {
  state = { ...(await api.overview()), view: 'create', selected: null };
  await listen<Job[]>('jobs', (event) => void jobsChanged(event.payload));
}

export async function refresh(): Promise<void> {
  Object.assign(state, await api.overview());
  if (!selectedItem()) state.selected = null;
  changed();
}

async function jobsChanged(jobs: Job[]): Promise<void> {
  const before = new Map(state.jobs.map((job) => [job.id, job.state]));
  const ended = jobs.filter((job) => !isActive(job) && before.has(job.id) && before.get(job.id) !== job.state);
  state.jobs = jobs;
  if (ended.length === 0) return changed();
  await refresh();
  for (const job of ended) announce(job);
}

function announce(job: Job): void {
  if (job.state === 'cancelled') toast('Cancelled');
  if (job.state !== 'done') return;
  const item = job.item;
  if (!item) return toast(`${job.title}: download complete`);
  // Whoever is still looking at Create wants to see the result; others get a link to it.
  const watching = state.view === 'create' && (job.kind === 'picture' || !state.selected || startedFrom.get(job.id) === state.selected);
  if (watching) return select(item);
  toast(job.kind === 'picture' ? 'Your picture is ready' : 'Your 3D model is ready', { label: 'Show', run: () => open(item) });
}

/** The item that was on screen when a job was started. */
const startedFrom = new Map<number, string | null>();

export async function submit(request: JobRequest): Promise<boolean> {
  try {
    const id = await api.submit(request);
    requests.set(id, request);
    startedFrom.set(id, state.selected);
    return true;
  } catch (error) {
    toast(String(error), undefined, 'problem');
    return false;
  }
}

export async function retry(job: Job): Promise<void> {
  const request = requests.get(job.id);
  await api.forget(job.id);
  if (request) await submit(request);
}
export const canRetry = (job: Job) => requests.has(job.id);

export function show(view: View): void {
  state.view = view;
  changed();
}
export function select(id: string | null): void {
  state.selected = id;
  changed();
}
export function open(id: string): void {
  state.selected = id;
  show('create');
}

/** Runs something that can fail, and says so when it does. */
export async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (error) {
    toast(String(error), undefined, 'problem');
    return undefined;
  }
}

export async function useNewPicture(work: () => Promise<Item | null>): Promise<void> {
  const item = await attempt(work);
  if (!item) return;
  await refresh();
  open(item.id);
}

export async function saveRecipe(recipe: Recipe): Promise<void> {
  const settings = { ...state.settings, recipe };
  if ((await attempt(async () => (await api.saveSettings(settings), true))) === undefined) return;
  state.settings = settings;
  changed();
}

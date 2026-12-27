/** Files, folders and licences. How a model is made is set on the Create page, where it is used. */
import { api, type Pack, type Settings } from '../api';
import * as store from '../store';
import { button, bytes, h, icon } from '../ui/dom';
import { toast } from '../ui/toast';

type Folder = 'models_folder' | 'library_folder';

export function settingsView(): { element: HTMLElement; update: () => void } {
  const packs = h('ul', { class: 'rows' });
  const folders = h('ul', { class: 'rows' });
  const element = h('div', { class: 'view settings' }, h('div', { class: 'column' },
    h('section', {}, h('h1', {}, 'AI files'), h('p', {}, 'Everything runs on this computer. Nothing you make is sent anywhere.'), packs),
    h('section', {}, h('h1', {}, 'Folders'), folders),
    h('section', {}, h('h1', {}, 'Selling what you make'),
      h('p', {}, 'None of the licences above limits selling the pictures and models you make. The DINOv3 licence does not allow use for real weapons or military purposes.'),
      h('p', {}, 'Characters and brands that belong to someone else stay theirs, whatever tool makes the model.'))));
  let drawn = '';

  function status(pack: Pack): HTMLElement {
    const job = store.get().jobs.find((j) => j.kind === 'download' && j.title === pack.name && store.isActive(j));
    if (job) return h('span', { class: 'pill' }, job.state === 'waiting' ? 'Waiting' : `${Math.floor(job.done * 100)}%`);
    if (pack.ready) return h('span', { class: 'pill good' }, icon('check'), 'Ready');
    return button(`${pack.missing < pack.size ? 'Continue' : 'Download'} ${bytes(pack.missing)}`,
      () => void store.submit({ kind: 'download', pack: pack.id }), { icon: 'download' });
  }

  async function move(folder: Folder): Promise<void> {
    const { settings } = store.get();
    const chosen = await store.attempt(() => api.chooseFolder(settings[folder]));
    if (!chosen || chosen === settings[folder]) return;
    const next: Settings = { ...settings, [folder]: chosen };
    if ((await store.attempt(async () => (await api.saveSettings(next), true))) === undefined) return;
    toast('Folder changed. Files already in the old folder stay there.');
    await store.refresh();
  }

  const folderRow = (name: string, purpose: string, folder: Folder) => h('li', {},
    h('div', {}, h('b', {}, name), h('p', {}, purpose), h('code', {}, store.get().settings[folder])),
    button('Change', () => void move(folder), { icon: 'folder' }));

  function update(): void {
    const { view, packs: all, settings, jobs, missing_builds: builds } = store.get();
    element.hidden = view !== 'settings';
    if (element.hidden) return;
    const downloads = jobs.filter((job) => job.kind === 'download').map((job) => [job.id, job.state, Math.floor(job.done * 100)]);
    const key = JSON.stringify([all, settings, downloads, builds]);
    if (key === drawn) return;
    drawn = key;
    packs.replaceChildren(
      h('li', {}, h('div', {}, h('b', {}, '3D engine'), h('p', {}, builds.length ? `Not built yet. Missing: ${builds.join(', ')}` : 'Runs the 3D models on your graphics card'),
        h('small', {}, 'trellis-ggml, MIT')),
        builds.length ? h('span', { class: 'pill bad' }, icon('alert'), 'Missing') : h('span', { class: 'pill good' }, icon('check'), 'Ready')),
      ...all.map((pack) => h('li', {},
        h('div', {}, h('b', {}, pack.name), h('p', {}, `${pack.purpose}, ${bytes(pack.size)}`), h('small', {}, `${pack.made_of}, ${pack.licence}`)), status(pack))));
    folders.replaceChildren(
      folderRow('Gallery', 'Your pictures and 3D models', 'library_folder'),
      folderRow('AI files', `Needs ${bytes(all.reduce((sum, pack) => sum + pack.size, 0))} in all`, 'models_folder'));
  }
  return { element, update };
}

/** Describe something or bring a picture, turn it into a model, look at it from all sides. */
import type { Mesh, MeshStandardMaterial } from 'three';
import { api, coverUrl, fileUrl, type Item, type Quality } from '../api';
import * as store from '../store';
import { button, bytes, count, field, h, icon, iconButton, segmented, select } from '../ui/dom';
import { ask } from '../ui/dialog';
import { toast } from '../ui/toast';
import { Maps, type MapKind } from '../viewer/maps';
import { Stage, type Light, type Surface } from '../viewer/stage';

type Look = Surface | MapKind;
const SURFACES: Look[] = ['textured', 'plain', 'wire'];
/** The downloads each kind of work needs. */
const PICTURE_PACKS = ['graphics', 'picture'];
const MODEL_PACKS = ['graphics', 'cutout', 'shape'];
/** Whole runs with four versions on the RTX 3090. */
const TIMES: Record<Quality, string> = { fast: 'About 4 to 6 minutes', fine: 'Finer shapes, about 8 minutes' };

export function createView(): { element: HTMLElement; update: () => void } {
  // ---- left: what to make
  const prompt = h('textarea', {
    id: 'prompt', rows: 4, placeholder: 'An old brass ship lantern with a green glass window…', spellcheck: false,
    oninput: () => update(),
    onkeydown: (event: KeyboardEvent) => {
      if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) makePicture.click();
    },
  });
  const exact = h('input', { type: 'checkbox' });
  const makePicture = button('Make picture', () => void submitPicture(), { icon: 'create', title: 'Ctrl+Enter' });
  const pictureFiles = button('', () => fetchPacks(...PICTURE_PACKS), { icon: 'download' });
  const choosePicture = button('Choose a picture', () => void store.useNewPicture(api.choosePicture), { icon: 'picture' });

  const thumbnail = h('img', { alt: '' });
  const sourceName = h('span', { class: 'name' });
  const source = h('div', { class: 'source' }, thumbnail, sourceName);
  const recipe = () => store.get().settings.recipe;
  const quality = segmented<Quality>('Quality', [{ value: 'fast', label: 'Fast' }, { value: 'fine', label: 'Fine' }],
    (value) => void store.saveRecipe({ ...recipe(), quality: value }));
  const qualityNote = h('p', { class: 'note' });
  const versions = select([1, 2, 3, 4, 6, 8].map((value) => ({ value, label: String(value) })),
    (value) => void store.saveRecipe({ ...recipe(), versions: value }));
  const triangles = select([10_000, 25_000, 50_000, 100_000, 200_000].map((value) => ({ value, label: count(value) })),
    (value) => void store.saveRecipe({ ...recipe(), triangles: value }));
  const texture = select([1024, 2048, 4096].map((value) => ({ value, label: `${value} × ${value}` })),
    (value) => void store.saveRecipe({ ...recipe(), texture: value }));
  const seed = h('input', { type: 'text', autocomplete: 'off', inputMode: 'numeric', placeholder: 'Random', maxLength: 9 });
  seed.addEventListener('input', () => (seed.value = seed.value.replace(/\D/g, '')));
  const chosenSeed = () => (seed.value ? Number(seed.value) : store.newSeed());
  const makeModel = button('Make 3D model', () => void submitModel(), { icon: 'model', class: 'wide' });

  const panel = h('div', { class: 'panel' },
    h('div', { class: 'scroll' },
      h('section', {},
        h('label', { htmlFor: 'prompt', class: 'heading' }, 'Describe it'),
        prompt,
        h('label', { class: 'check', title: 'Leaves out the words the app adds to keep the object whole and alone' }, exact, 'Use only my words'),
        h('div', { class: 'row' }, makePicture, pictureFiles)),
      h('section', {},
        h('h2', { class: 'heading' }, 'Or use a picture'),
        h('div', { class: 'row' }, choosePicture),
        h('p', { class: 'note' }, 'You can also drop one anywhere in the window, or paste it.')),
      h('section', {},
        h('h2', { class: 'heading' }, '3D model'),
        source, quality.element, qualityNote,
        h('details', {}, h('summary', {}, icon('down'), 'More options'),
          h('div', { class: 'fields' },
            field('Colour versions to try', versions.element), field('Triangles', triangles.element),
            field('Texture size', texture.element), field('Seed', seed))))),
    h('div', { class: 'foot' }, makeModel));

  async function submitPicture(): Promise<void> {
    await store.submit({ kind: 'picture', prompt: prompt.value, exact: exact.checked, seed: chosenSeed() });
  }
  async function submitModel(): Promise<void> {
    const item = store.selectedItem();
    if (item) await store.submit({ kind: 'model', item: item.id, recipe: recipe(), seed: chosenSeed() });
  }

  // ---- right: the stage
  const canvasHost = h('div', { class: 'canvas' });
  const maps = new Maps();
  const title = h('button', { type: 'button', class: 'title', title: 'Rename', onclick: () => void rename() });
  const facts = h('p', { class: 'facts' });
  const looks = segmented<Look>('View', [
    { value: 'textured', label: 'Textured', icon: 'model' }, { value: 'plain', label: 'Plain', icon: 'plain' },
    { value: 'wire', label: 'Wireframe', icon: 'wire' }, { value: 'uv', label: 'UV map', icon: 'map' },
    { value: 'colour', label: 'Colour', icon: 'colour' }, { value: 'roughness', label: 'Roughness', icon: 'roughness' },
    { value: 'metal', label: 'Metal', icon: 'metal' },
  ], (value) => showLook(value));
  let light: Light = 'studio';
  const lightButton = iconButton('light', 'Switch to even light', () => {
    light = light === 'studio' ? 'even' : 'studio';
    stage.setLight(light);
    lightButton.title = light === 'studio' ? 'Switch to even light' : 'Switch to studio light';
    lightButton.setAttribute('aria-label', lightButton.title);
    lightButton.setAttribute('aria-pressed', String(light === 'even'));
  });
  const resetButton = iconButton('reset', 'Reset view', () => (stage.resetView(), maps.reset()));
  const versionStrip = h('div', { class: 'versions', aria: { role: 'radiogroup', label: 'Colour version' } });
  const save = button('Save model', () => void exportModel(), { icon: 'save', look: 'main' });
  const folder = button('Show in folder', () => void store.attempt(() => api.showItem(store.selectedItem()!.id)), { icon: 'folder' });
  const tools = h('div', { class: 'tools' }, looks.element, h('div', { class: 'group' }, lightButton, resetButton));
  const results = h('div', { class: 'results' }, versionStrip, h('div', { class: 'actions' }, folder, save));
  const message = h('div', { class: 'message' });
  const stageElement = h('div', { class: 'stage' }, canvasHost, maps.element,
    h('div', { class: 'top' }, h('div', { class: 'about' }, title, facts), tools), message, results);
  const element = h('div', { class: 'view create' }, panel, stageElement);

  const stage = new Stage(canvasHost);
  let look: Look = 'textured';
  let shown = '';
  let shownItem: string | null = null;
  let hadModel = false;
  let mesh: Mesh | null = null;
  let painted: MeshStandardMaterial | null = null;

  function showLook(next: Look): void {
    look = next;
    const flat = !SURFACES.includes(look);
    maps.element.hidden = !flat;
    canvasHost.hidden = flat;
    lightButton.disabled = flat;
    if (flat && mesh && painted) maps.draw(look as MapKind, mesh, painted);
    if (!flat) stage.setSurface(look as Surface);
    looks.set(look);
  }

  async function rename(): Promise<void> {
    const item = store.selectedItem();
    const name = item && (await ask('Rename', item.name, 'Rename'));
    if (item && name && (await store.attempt(() => api.rename(item.id, name)))) await store.refresh();
  }

  async function exportModel(): Promise<void> {
    const file = await store.attempt(() => api.exportModel(store.selectedItem()!.id));
    if (file) toast(`Saved ${file.split('\\').pop()}`, { label: 'Show in folder', run: () => void store.attempt(() => api.showFile(file)) });
  }

  function fetchPacks(...ids: string[]): void {
    const running = store.get().jobs.filter(store.isActive).map((job) => job.title);
    for (const id of ids) {
      const pack = store.pack(id);
      if (pack && !pack.ready && !running.includes(pack.name)) void store.submit({ kind: 'download', pack: id });
    }
  }

  /** Puts the selected item on the turntable, if it is not there already. */
  async function place(item: Item | undefined): Promise<void> {
    const { settings } = store.get();
    const url = item ? (item.model ? fileUrl(settings, item, item.model.versions[item.model.chosen].glb) : coverUrl(settings, item)) : '';
    if (url === shown) return;
    const sameItem = shownItem === (item?.id ?? null);
    const [keepView, reveal] = [sameItem && hadModel, sameItem && !hadModel && !!item?.model];
    [shown, shownItem, hadModel] = [url, item?.id ?? null, !!item?.model];
    if (!item) {
      mesh = null;
      return stage.clear();
    }
    try {
      if (!item.model) {
        mesh = null;
        showLook('textured');
        return await stage.showPicture(url);
      }
      const loaded = await stage.showModel(url, item.model.view, keepView, reveal);
      if (!loaded) return;
      [mesh, painted] = [loaded, null];
      painted = stage.paintedMaterial;
      showLook(keepView ? look : 'textured');
      if (!keepView) maps.reset();
    } catch {
      shown = '';
      stage.clear();
      toast('This file can no longer be opened. It may have been moved or deleted.', undefined, 'problem');
    }
  }

  function showVersions(item: Item | undefined): void {
    const model = item?.model;
    versionStrip.hidden = !model || model.versions.length < 2;
    const key = item && model ? `${item.id}:${model.chosen}` : '';
    if (versionStrip.dataset.key === key) return;
    const hadFocus = versionStrip.contains(document.activeElement);
    versionStrip.dataset.key = key;
    if (!item || !model) return versionStrip.replaceChildren();
    versionStrip.replaceChildren(...model.versions.map((version, i) => {
      const input = h('input', { type: 'radio', name: 'version', checked: i === model.chosen, onchange: () => void pick(item.id, i),
        aria: { label: `Version ${i + 1}${i === model.closest ? ', closest to the picture' : ''}` } });
      return h('label', { title: i === model.closest ? 'Closest to the picture' : `Version ${i + 1}` },
        input, h('img', { src: fileUrl(store.get().settings, item, version.preview), alt: '' }),
        i === model.closest && h('span', { class: 'closest' }, 'Closest'));
    }));
    if (hadFocus) versionStrip.querySelector<HTMLInputElement>('input:checked')?.focus();
  }
  async function pick(id: string, version: number): Promise<void> {
    if (await store.attempt(() => api.chooseVersion(id, version))) await store.refresh();
  }

  /** What to say on an empty stage: what is still needed, or what to do first. */
  function showMessage(item: Item | undefined): void {
    const { packs, missing_builds: builds, jobs } = store.get();
    const needed = packs.filter((pack) => !pack.ready);
    const fetching = jobs.filter((job) => job.kind === 'download' && store.isActive(job)).map((job) => job.title);
    const loading = fetching.length > 0;
    const left = needed.filter((pack) => !fetching.includes(pack.name));
    const making = jobs.some((job) => job.kind === 'picture' && store.isActive(job));
    const key = item ? '' : JSON.stringify([making, needed.map((pack) => [pack.id, loading ? 0 : pack.missing]), builds, fetching]);
    if (message.dataset.key === key) return;
    message.dataset.key = key;
    message.hidden = !!item;
    message.classList.toggle('setup', needed.length > 0 || builds.length > 0);
    if (item) return;
    if (builds.length > 0) {
      message.replaceChildren(h('h1', {}, 'The 3D engine is not built yet'),
        h('p', {}, 'Run these two scripts in the project folder, then restart the app:'),
        h('pre', {}, 'scripts\\setup-engine.ps1\nscripts\\build-engine.ps1'));
    } else if (needed.length > 0) {
      const missing = left.reduce((sum, pack) => sum + pack.missing, 0);
      message.replaceChildren(h('h1', {}, loading ? 'Downloading the AI files' : 'Get the AI files first'),
        h('p', {}, 'Everything runs on this computer, so the files are stored here. You only need to download them once.'),
        h('ul', {}, ...needed.map((pack) => h('li', {}, h('span', {}, pack.name, h('small', {}, pack.purpose)), h('b', {}, bytes(pack.missing))))),
        loading ? h('p', { class: 'note' }, 'You can close the app at any time. The download continues where it stopped.') : '',
        left.length ? button(loading ? `Download the rest (${bytes(missing)})` : `Download ${bytes(missing)}`,
          () => fetchPacks(...left.map((pack) => pack.id)), { icon: 'download', look: 'main' }) : '');
    } else if (making) {
      message.replaceChildren(h('h1', {}, 'Making your picture…'), h('p', {}, 'It appears here when it is ready.'));
    } else {
      message.replaceChildren(h('h1', {}, 'Your model will stand here'),
        h('p', {}, 'Describe something, or drop a picture anywhere in the window.'));
    }
  }

  function update(): void {
    const { settings, view } = store.get();
    element.hidden = view !== 'create';
    const item = store.selectedItem();
    const job = item && store.activeJobFor(item.id);
    const working = store.get().jobs.find((j) => j.state === 'working' && j.kind !== 'download');
    const ready = (id: string) => !!store.pack(id)?.ready;

    makePicture.disabled = !prompt.value.trim();
    const missing = store.get().packs.filter((pack) => PICTURE_PACKS.includes(pack.id) && !pack.ready);
    makePicture.hidden = missing.length > 0;
    pictureFiles.hidden = missing.length === 0;
    pictureFiles.lastElementChild!.textContent = `Download the picture files (${bytes(missing.reduce((sum, pack) => sum + pack.missing, 0))})`;
    pictureFiles.disabled = missing.every((pack) => store.get().jobs.some((j) => j.kind === 'download' && store.isActive(j) && j.title === pack.name));

    source.classList.toggle('empty', !item);
    thumbnail.hidden = !item;
    if (item) {
      const url = fileUrl(settings, item, 'picture.png');
      if (thumbnail.src !== url) thumbnail.src = url;
    }
    sourceName.textContent = !item ? 'Make or choose a picture first' : item.model ? 'Made from this picture' : 'Uses this picture';
    quality.set(settings.recipe.quality);
    qualityNote.textContent = TIMES[settings.recipe.quality];
    versions.set(settings.recipe.versions);
    triangles.set(settings.recipe.triangles);
    texture.set(settings.recipe.texture);
    makeModel.disabled = !item || !!job || !MODEL_PACKS.every(ready) || store.get().missing_builds.length > 0;
    makeModel.lastElementChild!.textContent = job ? (job.state === 'waiting' ? 'Waiting for its turn' : 'Making the model') : item?.model ? 'Make another model' : 'Make 3D model';
    // One main action at a time: the next useful step.
    makeModel.classList.toggle('main', !!item && !item.model);
    makePicture.classList.toggle('main', !item);

    title.hidden = facts.hidden = !item;
    title.replaceChildren(h('span', {}, item?.name ?? ''), icon('pencil'));
    const model = item?.model;
    facts.textContent = model
      ? [`${count(model.triangles)} triangles`, model.uv_pieces && `${count(model.uv_pieces)} UV pieces`, `${model.recipe.texture} px`].filter(Boolean).join(', ')
      : '';
    tools.hidden = results.hidden = !model;
    showVersions(item);
    showMessage(item);
    void place(item);
    // The ring belongs to what is on the table; an empty table shows whatever is being made.
    stage.setProgress(job ? job.done : !item && working ? working.done : null);
    stageElement.classList.toggle('with-model', !!model);
  }
  return { element, update };
}

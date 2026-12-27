/** Everything made so far. */
import { api, coverUrl, type Item } from '../api';
import * as store from '../store';
import { button, h, icon, iconButton, segmented } from '../ui/dom';
import { ask, confirm } from '../ui/dialog';
import { toast } from '../ui/toast';

type Filter = 'all' | 'models' | 'pictures';
const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

export function galleryView(): { element: HTMLElement; update: () => void } {
  let filter: Filter = 'all';
  const search = h('input', { type: 'search', autocomplete: 'off', placeholder: 'Search…', aria: { label: 'Search the gallery' }, oninput: () => update() });
  const filters = segmented<Filter>('Show', [
    { value: 'all', label: 'All' }, { value: 'models', label: '3D models' }, { value: 'pictures', label: 'Pictures' },
  ], (value) => ((filter = value), update()));
  filters.set('all');
  const grid = h('ul', { class: 'grid' });
  const empty = h('div', { class: 'empty' });
  const bar = h('div', { class: 'bar' }, filters.element, h('label', { class: 'search' }, icon('search'), search));
  const element = h('div', { class: 'view gallery' }, bar, grid, empty);
  let drawn = '';

  function card(item: Item): HTMLElement {
    const job = store.activeJobFor(item.id);
    return h('li', { class: 'card', data: { id: item.id } },
      h('button', { type: 'button', class: 'open', onclick: () => store.open(item.id) },
        h('img', { src: coverUrl(store.get().settings, item), alt: '', loading: 'lazy' }),
        h('span', { class: 'name', title: item.name }, item.name),
        h('span', { class: 'when' }, icon(item.model ? 'model' : 'picture'),
          job ? (job.state === 'waiting' ? 'Waiting' : 'Making the model') : `${item.model ? '3D model' : 'Picture'}, ${day.format(item.created)}`)),
      h('div', { class: 'more' },
        iconButton('pencil', `Rename ${item.name}`, () => void rename(item)),
        iconButton('trash', `Delete ${item.name}`, () => void remove(item))));
  }

  async function rename(item: Item): Promise<void> {
    const name = await ask('Rename', item.name, 'Rename');
    if (name && (await store.attempt(() => api.rename(item.id, name)))) await store.refresh();
  }
  async function remove(item: Item): Promise<void> {
    const what = item.model ? 'The model and its picture go' : 'The picture goes';
    if (!(await confirm(`Delete “${item.name}”?`, `${what} to the recycle bin.`, 'Delete'))) return;
    if ((await store.attempt(async () => (await api.remove(item.id), true))) === undefined) return;
    toast('Moved to the recycle bin');
    await store.refresh();
  }

  function update(): void {
    const { items, view, jobs } = store.get();
    element.hidden = view !== 'gallery';
    if (element.hidden) return;
    const words = search.value.toLowerCase().trim();
    const found = items.filter((item) => (filter === 'all' || !!item.model === (filter === 'models'))
      && `${item.name} ${item.prompt ?? ''}`.toLowerCase().includes(words));
    const active = jobs.filter(store.isActive).map((job) => [job.item, job.state]);
    const key = JSON.stringify([found, active, items.length, filter, words]);
    if (key === drawn) return;
    drawn = key;
    bar.hidden = items.length === 0;
    grid.replaceChildren(...found.map(card));
    grid.hidden = found.length === 0;
    empty.hidden = found.length > 0;
    if (items.length === 0) {
      empty.replaceChildren(h('h1', {}, 'Nothing made yet'), h('p', {}, 'Pictures and 3D models you make are kept here.'),
        button('Make the first one', () => store.show('create'), { icon: 'create', look: 'main' }));
    } else if (found.length === 0) {
      empty.replaceChildren(h('h1', {}, 'No match'), button('Show everything', () => {
        [search.value, filter] = ['', 'all'];
        filters.set('all');
        update();
      }));
    }
  }
  return { element, update };
}

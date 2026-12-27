import '@fontsource-variable/schibsted-grotesk';
import './styles.css';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { api } from './api';
import { jobBar } from './jobbar';
import * as store from './store';
import { h, icon, type IconName } from './ui/dom';
import { confirm } from './ui/dialog';
import { toastRegion } from './ui/toast';
import { createView } from './views/create';
import { galleryView } from './views/gallery';
import { settingsView } from './views/settings';

const PAGES: { view: store.View; label: string; icon: IconName }[] = [
  { view: 'create', label: 'Create', icon: 'create' },
  { view: 'gallery', label: 'Gallery', icon: 'gallery' },
  { view: 'settings', label: 'Settings', icon: 'settings' },
];

async function main(): Promise<void> {
  await store.start();
  const tabs = PAGES.map((page) => h('button', { type: 'button', onclick: () => store.show(page.view) }, icon(page.icon), page.label));
  const drop = h('div', { class: 'drop', hidden: true }, icon('picture'), 'Drop the picture to use it');
  const parts = [createView(), galleryView(), settingsView(), jobBar()];
  const [create, gallery, settings, jobs] = parts.map((part) => part.element);
  document.querySelector('#app')!.append(
    h('nav', { aria: { label: 'Pages' } }, ...tabs), h('main', {}, create, gallery, settings), jobs, toastRegion, drop);

  const update = () => {
    PAGES.forEach((page, i) => (store.get().view === page.view ? tabs[i].setAttribute('aria-current', 'page') : tabs[i].removeAttribute('aria-current')));
    parts.forEach((part) => part.update());
  };
  store.onChange(update);
  update();

  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    drop.hidden = !(payload.type === 'enter' || payload.type === 'over');
    if (payload.type === 'drop' && payload.paths[0]) void store.useNewPicture(() => api.addPicture(payload.paths[0]));
  });
  document.addEventListener('paste', (event) => {
    const file = [...(event.clipboardData?.files ?? [])].find((f) => f.type.startsWith('image/'));
    if (!file) return;
    event.preventDefault();
    void store.useNewPicture(async () => api.pastePicture([...new Uint8Array(await file.arrayBuffer())]));
  });
  let asking = false;
  await listen('closing', async () => {
    if (asking) return;
    asking = true;
    if (await confirm('Stop and close?', 'The work under way will be lost. Downloads continue next time.', 'Stop and close')) await api.quit();
    asking = false;
  });
}

void main();

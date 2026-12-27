import '@fontsource-variable/schibsted-grotesk';
import './styles.css';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { api } from './api';
import { jobBar } from './jobbar';
import * as store from './store';
import { h, icon, type IconName } from './ui/dom';
import { confirm } from './ui/dialog';
import { toast, toastRegion } from './ui/toast';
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
    // Pictures dragged out of a web page bring no file, so the app can't take them.
    if (payload.type === 'enter') drop.hidden = payload.paths.length === 0;
    if (payload.type === 'leave' || payload.type === 'drop') drop.hidden = true;
    if (payload.type !== 'drop') return;
    if (payload.paths.length > 0) void addAll(payload.paths);
    else toast('Only picture files can be dropped. Copy the picture and paste it here instead.', undefined, 'problem');
  });
  document.addEventListener('paste', (event) => {
    const file = event.clipboardData?.files[0];
    if (!file) return;
    event.preventDefault();
    // Copied files keep their name. Copied pixels are always called this.
    const name = file.name === 'image.png' ? 'Pasted picture' : file.name.replace(/\.[^.]+$/, '');
    void store.useNewPicture(async () => api.pastePicture(name, await file.arrayBuffer()));
  });
  let asking = false;
  await listen('closing', async () => {
    if (asking) return;
    asking = true;
    if (await confirm('Stop and close?', 'The work under way will be lost. Downloads continue next time.', 'Stop and close')) await api.quit();
    asking = false;
  });
}

/** Several dropped pictures all go to the gallery; the last one stays on screen. */
async function addAll(paths: string[]): Promise<void> {
  for (const path of paths) await store.useNewPicture(() => api.addPicture(path));
}

void main();

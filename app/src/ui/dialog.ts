/** Questions and details in front of the page. Escape and "Cancel" both mean no. */
import { button, h } from './dom';

function open(title: string, body: Node[], actions: HTMLButtonElement[]): HTMLDialogElement {
  const heading = h('h2', { id: 'dialog-title' }, title);
  const dialog = h('dialog', { aria: { labelledby: heading.id } }, heading, ...body, h('div', { class: 'actions' }, ...actions));
  dialog.addEventListener('close', () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  return dialog;
}

export function confirm(title: string, text: string, yes: string): Promise<boolean> {
  return new Promise((resolve) => {
    const dialog = open(title, [h('p', {}, text)], [
      button('Cancel', () => dialog.close()),
      button(yes, () => (resolve(true), dialog.close()), { look: 'main' }),
    ]);
    dialog.addEventListener('close', () => resolve(false));
  });
}

export function ask(title: string, value: string, yes: string): Promise<string | null> {
  return new Promise((resolve) => {
    const input = h('input', { type: 'text', autocomplete: 'off', value, maxLength: 60, aria: { label: title } });
    const done = () => {
      if (!input.value.trim()) return input.focus();
      resolve(input.value);
      dialog.close();
    };
    input.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      event.preventDefault(); // or the same key press also hits the button that gets the focus back
      done();
    });
    const dialog = open(title, [input], [button('Cancel', () => dialog.close()), button(yes, done, { look: 'main' })]);
    dialog.addEventListener('close', () => resolve(null));
    input.select();
  });
}

export function details(title: string, text: string, lines: string[]): void {
  const dialog = open(title, [
    text ? h('p', {}, text) : h('span'),
    h('pre', { tabIndex: 0 }, lines.join('\n') || 'The engine printed nothing.'),
  ], [button('Close', () => dialog.close(), { look: 'main' })]);
}

/** Short messages that go away by themselves; problems stay a little longer. */
import { button, h, icon, iconButton } from './dom';

const SHOWN_MS = 5000;
const PROBLEM_MS = 12000;
const MOST = 3;

const region = h('div', { class: 'toasts', aria: { role: 'status', live: 'polite' } });
export const toastRegion = region;

export function toast(message: string, action?: { label: string; run: () => void }, kind: 'note' | 'problem' = 'note'): void {
  const element = h('div', { class: `toast ${kind}` },
    icon(kind === 'problem' ? 'alert' : 'check'),
    h('p', {}, message),
    action && button(action.label, () => (action.run(), element.remove()), { look: 'quiet' }),
    iconButton('x', 'Dismiss', () => element.remove()));
  region.append(element);
  while (region.children.length > MOST) region.firstElementChild?.remove();
  setTimeout(() => element.remove(), kind === 'problem' ? PROBLEM_MS : SHOWN_MS);
}

/** The strip at the bottom: what is being made, what waits, and what went wrong. */
import { api, type Job } from './api';
import * as store from './store';
import { button, duration, h, icon, iconButton } from './ui/dom';
import { details } from './ui/dialog';

const TITLES: Record<Job['kind'], string> = { picture: 'Picture', model: '3D model', download: 'Download' };

export function jobBar(): { element: HTMLElement; update: () => void } {
  const element = h('div', { class: 'jobs', aria: { role: 'region', label: 'Work under way' } });
  const rows = new Map<number, ReturnType<typeof row>>();
  setInterval(() => rows.forEach((r) => r.tick()), 1000);

  function row(job: Job) {
    const name = h('span', { class: 'name' });
    const steps = h('ol', { class: 'steps' });
    const now = h('span', { class: 'now', aria: { live: 'polite' } });
    const time = h('span', { class: 'time' });
    const bar = h('progress', { max: 1, aria: { label: 'Progress' } });
    const end = h('div', { class: 'actions' });
    const line = h('div', { class: 'job' }, h('div', { class: 'what' }, name, now), steps, time, end, bar);
    let latest = job;
    let drawn = '';

    const tick = () => (time.textContent = latest.state === 'working' && latest.started ? duration(Date.now() - latest.started) : '');
    function set(next: Job): void {
      latest = next;
      bar.value = next.done;
      const step = next.steps[next.step] ?? '';
      const text = next.state === 'waiting' ? 'Waiting for its turn'
        : next.state === 'failed' ? (next.problem?.message ?? 'Failed')
        : `${step}${next.detail ? `, ${next.detail}` : ''}`;
      if (now.textContent !== text) now.textContent = text;
      tick();
      const key = `${next.state}:${next.step}`;
      if (key === drawn) return;
      drawn = key;
      line.dataset.state = next.state;
      bar.hidden = next.state !== 'working';
      name.replaceChildren(...(next.state === 'failed' ? [icon('alert')] : []), h('b', {}, `${TITLES[next.kind]}: ${next.title}`));
      name.title = next.title;
      const showSteps = next.state === 'working' && next.steps.length > 1;
      steps.hidden = !showSteps;
      steps.replaceChildren(...(showSteps ? next.steps.map((s, i) =>
        h('li', { class: i < next.step ? 'past' : i === next.step ? 'current' : '' }, i < next.step && icon('check'), s)) : []));
      end.replaceChildren(...(next.state === 'failed' ? [
        ...(next.problem?.log.length ? [button('Details', () => details(next.problem!.message, next.problem!.hint ?? '', next.problem!.log))] : []),
        ...(store.canRetry(next) ? [button('Try again', () => void store.retry(next), { icon: 'reset' })] : []),
        iconButton('x', 'Dismiss', () => void api.forget(next.id)),
      ] : [button(next.state === 'waiting' ? 'Remove' : 'Cancel', () => void api.cancel(next.id), { icon: 'x' })]));
    }
    set(job);
    return { line, set, tick };
  }

  function update(): void {
    const order = { working: 0, failed: 1, waiting: 2, done: 3, cancelled: 3 };
    const visible = store.get().jobs.filter((job) => order[job.state] < 3).sort((a, b) => order[a.state] - order[b.state] || a.id - b.id);
    for (const id of rows.keys()) if (!visible.some((job) => job.id === id)) rows.delete(id);
    for (const job of visible) {
      const known = rows.get(job.id);
      if (known) known.set(job);
      else rows.set(job.id, row(job));
    }
    const lines = visible.map((job) => rows.get(job.id)!.line);
    if (lines.length !== element.children.length || lines.some((line, i) => element.children[i] !== line)) element.replaceChildren(...lines);
    element.hidden = visible.length === 0;
  }
  return { element, update };
}

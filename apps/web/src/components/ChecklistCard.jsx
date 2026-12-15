import { For, Show } from 'solid-js'
import { byArea, periodList, periodName, RATINGS } from '../lib/academics'

/** The part of a Nursery or Kinder report card that stands in for grades. */
export default function ChecklistCard(props) {
  const periods = () => periodList(props.periods)
  return (
    <Show when={props.checklist.skills.length} fallback={<p class="text-sm text-muted">No progress has been released yet.</p>}>
      <table class="w-full border-collapse text-sm">
        <thead>
          <tr class="border-b border-line text-left text-muted">
            <th class="py-1.5 pr-2 font-medium">Skill</th>
            <For each={periods()}>{(n) => <th class="w-10 px-1 py-1.5 text-center font-medium" aria-label={periodName(props.periods, n)}>{n}</th>}</For>
          </tr>
        </thead>
        <For each={byArea(props.checklist.skills)}>
          {([area, skills]) => (
            <tbody class="break-inside-avoid">
              <tr class="border-b border-line"><th class="pt-3 pb-1 text-left font-semibold" colspan={periods().length + 1}>{area}</th></tr>
              <For each={skills}>
                {(s) => (
                  <tr class="border-b border-line">
                    <td class="py-1 pr-2">{s.skill}</td>
                    <For each={periods()}>{(n) => <td class="px-1 py-1 text-center font-medium">{s.ratings[n - 1] ?? ''}</td>}</For>
                  </tr>
                )}
              </For>
            </tbody>
          )}
        </For>
      </table>
      <p class="mt-3 text-xs text-muted">{Object.entries(RATINGS).map(([r, name]) => `${r}: ${name}`).join('. ')}.</p>
      <Show when={props.checklist.remarks.length}>
        <h3 class="mt-4 mb-1 text-sm font-semibold">Remarks of the adviser</h3>
        <dl class="space-y-1 text-sm">
          <For each={props.checklist.remarks}>
            {([n, text]) => <div class="grid grid-cols-[6rem_1fr] gap-2"><dt class="text-muted">{periodName(props.periods, n)}</dt><dd>{text}</dd></div>}
          </For>
        </dl>
      </Show>
    </Show>
  )
}

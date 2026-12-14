import { createSignal, For, Show } from 'solid-js'
import { feeText } from '../lib/documents'

/** The documents ticked in a form, for the API. */
export function chosenDocuments(data) {
  const ids = data.getAll('document').map(Number)
  if (!ids.length) throw new Error('Choose at least one document.')
  return ids
}

/** The documents a school issues, with their fees. Any number can be ticked. */
export default function DocumentChoices(props) {
  const [chosen, setChosen] = createSignal([])
  const toggle = (t, on) => setChosen((c) => (on ? [...c, t] : c.filter((x) => x.id !== t.id)))
  return (
    <div>
      <div class="flex items-baseline justify-between gap-3 pb-2">
        <h2 class="font-semibold">Documents <span class="text-sm font-normal text-muted">Choose one or more</span></h2>
        <span class="text-sm text-muted">Fee</span>
      </div>
      <div class="divide-y divide-line border-y border-line">
        <For each={props.types}>
          {(t) => (
            <label class="flex min-h-11 cursor-pointer items-start gap-3 py-2.5 text-sm">
              <input type="checkbox" name="document" value={t.id} class="mt-0.5 size-4 shrink-0 accent-[var(--color-accent)]" onChange={(e) => toggle(t, e.currentTarget.checked)} />
              <span class="min-w-0 flex-1">
                {t.name}
                <span class="block text-muted">{t.processing_days} school {t.processing_days === 1 ? 'day' : 'days'}</span>
              </span>
              <span class="font-medium tabular-nums">{feeText(t.fee_centavos)}</span>
            </label>
          )}
        </For>
      </div>
      <Show when={chosen().length}>
        <p class="flex justify-between gap-3 pt-2.5 text-sm font-semibold" aria-live="polite">
          <span>Total for {chosen().length} {chosen().length === 1 ? 'document' : 'documents'}</span>
          <span class="tabular-nums">{feeText(chosen().reduce((sum, t) => sum + t.fee_centavos, 0))}</span>
        </p>
      </Show>
    </div>
  )
}

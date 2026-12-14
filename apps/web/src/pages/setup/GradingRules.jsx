import { createResource, createSignal, For, Show } from 'solid-js'
import Loading from '../../components/Loading'
import { Badge, createAction, Field, Message, PageHeader } from '../../components/ui'
import { GRADING_GROUPS } from '../../lib/academics'
import { api } from '../../lib/api'
import { can } from '../../lib/session'

const PARTS = [['ww', 'Written works'], ['pt', 'Performance tasks'], ['qa', 'Assessment or exam']]

function Rules(props) {
  const r = props.rules
  const editable = can('setup.manage') && r.id !== 1 && !r.in_use
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  const years = () => props.years.filter((y) => y.grading_rules_id === r.id).map((y) => y.name).join(', ')
  const weight = (group) => r.weights.find((w) => w.grading_group === group)
  function submit(e) {
    e.preventDefault()
    setSaved(false)
    const f = new FormData(e.currentTarget)
    const body = {
      passing_initial: Math.round(Number(f.get('passing')) * 100),
      confirmed: f.get('confirmed') === 'on',
      weights: Object.keys(GRADING_GROUPS).map((g) => ({ grading_group: g, ...Object.fromEntries(PARTS.map(([p]) => [p, Number(f.get(`${g}.${p}`))])) })),
    }
    run(() => api(`/setup/grading-rules/${r.id}`, { method: 'PUT', body })).then((ok) => { setSaved(ok); if (ok) props.onSaved() })
  }
  return (
    <form class="panel" onSubmit={submit} onInput={() => setSaved(false)}>
      <header class="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-3">
        <h2 class="font-semibold">{r.name}</h2>
        <Badge tone={r.provisional ? 'warn' : 'ok'}>{r.provisional ? 'Provisional' : 'Confirmed'}</Badge>
      </header>
      <div class="space-y-4 p-4">
        <Show when={r.provisional}>
          <Message>
            <span class="text-warn">These numbers come from news and teacher sites, not from the order itself, and the sites disagree on some groups. Compare them with the official text before a school year uses them.</span>
          </Message>
        </Show>
        <p class="text-sm text-muted">{years() ? `Used by ${years()}.` : 'No school year uses these rules.'}{r.in_use ? ' Grades were already submitted under them, so they can no longer change.' : ''}</p>
        <div class="overflow-x-auto">
          <table class="w-full min-w-[30rem] text-sm">
            <thead><tr class="border-b border-line text-left text-muted"><th class="py-2 pr-3 font-medium">Subjects</th><For each={PARTS}>{([, label]) => <th class="w-28 px-1 py-2 font-medium">{label}</th>}</For></tr></thead>
            <tbody class="divide-y divide-line">
              <For each={Object.entries(GRADING_GROUPS)}>
                {([group, label]) => (
                  <tr>
                    <td class="py-1.5 pr-3">{label}</td>
                    <For each={PARTS}>
                      {([part, name]) => (
                        <td class="px-1 py-1.5">
                          <Show when={editable} fallback={<span class="tabular-nums">{weight(group)?.[part]}%</span>}>
                            <input class="input w-20 tabular-nums" type="number" min="0" max="100" required name={`${group}.${part}`} aria-label={`${label}, ${name}, percent`} value={weight(group)?.[part]} />
                          </Show>
                        </td>
                      )}
                    </For>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
        <Show when={editable} fallback={<p class="text-sm">An initial grade of <span class="font-medium tabular-nums">{(r.passing_initial / 100).toFixed(2)}</span> becomes a 75.</p>}>
          <div class="max-w-xs">
            <Field label="Initial grade that becomes a 75" hint="From there up to 100, grades map evenly to 75 to 100. Use 75 for no transmutation of passing grades.">
              <input class="input tabular-nums" name="passing" type="number" min="50" max="75" step="0.01" required value={r.passing_initial / 100} />
            </Field>
          </div>
          <label class="flex gap-3 text-sm">
            <input type="checkbox" name="confirmed" checked={!r.provisional} class="mt-0.5 size-4 shrink-0 accent-[var(--color-accent)]" />
            <span>I compared these with the official text of the order.</span>
          </label>
          <Message tone="danger">{error()}</Message>
          <Message tone="ok">{saved() && 'Saved.'}</Message>
          <button class="btn btn-primary" disabled={busy()}>Save</button>
        </Show>
      </div>
    </form>
  )
}

/** How scores become grades. Each school year follows one of these. */
export default function GradingRules() {
  const [data, { refetch }] = createResource(() => api('/setup/lookups'))
  return (
    <div class="max-w-3xl">
      <PageHeader title="Grading rules" />
      <p class="mb-4 text-muted">Each school year follows one set of rules, chosen under School years, so earlier years keep the rules they were graded with.</p>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading />}>
          <div class="space-y-4"><For each={[...data.latest.grading_rules].reverse()}>{(rules) => <Rules rules={rules} years={data.latest.school_years} onSaved={refetch} />}</For></div>
        </Show>
      </Show>
    </div>
  )
}

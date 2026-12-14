import { createResource, createSignal, For, Show } from 'solid-js'
import { createAction, Field, formatDate, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import Loading from '../../components/Loading'

/** School-wide installment due dates. Every statement for the year follows them. */
export default function DueDates() {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [picked, setPicked] = createSignal(null)
  const year = () => lookups.latest?.school_years.find((y) => (picked() ? y.id === picked() : y.is_current))
  const [dates, { refetch }] = createResource(() => year()?.id, (id) => api(`/billing/due-dates?school_year_id=${id}`))
  const { busy, error, run } = createAction()
  const done = (ok) => ok && refetch()

  function add(e) {
    e.preventDefault()
    const form = e.currentTarget
    const due_on = new FormData(form).get('due_on')
    run(() => api('/billing/due-dates', { method: 'POST', body: { school_year_id: year().id, due_on } })).then((ok) => ok && (form.reset(), refetch()))
  }
  const move = (d, due_on) => due_on && run(() => api(`/billing/due-dates/${d.id}`, { method: 'PUT', body: { due_on } })).then(done)
  const remove = (d) => confirm(`Remove the ${formatDate(d.due_on)} due date? Every statement is recalculated.`) && run(() => api(`/billing/due-dates/${d.id}`, { method: 'DELETE' })).then(done)

  return (
    <>
      <PageHeader title="Payment due dates" />
      <p class="mb-4 max-w-2xl text-sm text-muted">
        After the downpayment, each student's balance is split evenly across these dates. Changes apply to every statement in the school year right away. Families get a reminder 3 days before each date and a notice the day after if it is still unpaid.
      </p>
      <select class="input mb-4 sm:w-64" aria-label="School year" onChange={(e) => setPicked(Number(e.currentTarget.value))}>
        <For each={lookups.latest?.school_years}>{(y) => <option value={y.id} selected={y.id === year()?.id}>{y.name}</option>}</For>
      </select>
      <Message tone="danger">{error()}</Message>
      <Show when={year()}>
        <div class="grid gap-4 md:grid-cols-[1fr_18rem]">
          <Show when={dates.latest} fallback={<div class="panel"><Loading /></div>}>
            <Show when={dates.latest.length} fallback={<p class="panel p-4 text-sm text-muted">No due dates yet. The whole balance after the downpayment shows as one amount with no due date.</p>}>
              <ol class="panel divide-y divide-line self-start text-sm">
                <For each={dates.latest}>
                  {(d, i) => (
                    <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-2">
                      <span class="w-28 text-muted">Installment {i() + 1}</span>
                      <input class="input flex-1 sm:max-w-48" type="date" value={d.due_on} aria-label={`Installment ${i() + 1} due date`} onChange={(e) => move(d, e.currentTarget.value)} disabled={busy()} />
                      <button class="btn btn-danger border-0" disabled={busy()} onClick={() => remove(d)}>Remove</button>
                    </li>
                  )}
                </For>
              </ol>
            </Show>
          </Show>
          <form class="panel space-y-3 self-start p-4" onSubmit={add}>
            <Field label="Add a due date" hint={`Between ${formatDate(year().starts_on)} and ${formatDate(year().ends_on)}.`}>
              <input class="input" type="date" name="due_on" min={year().starts_on} max={year().ends_on} required />
            </Field>
            <button class="btn btn-primary" disabled={busy()}>Add due date</button>
          </form>
        </div>
      </Show>
    </>
  )
}

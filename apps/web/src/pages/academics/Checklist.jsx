import { A, useNavigate, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { createStore } from 'solid-js/store'
import Loading from '../../components/Loading'
import { Badge, createAction, Drawer, Field, Message, PageHeader } from '../../components/ui'
import { byArea, periodList, periodName, RATINGS, SHEET_STATUSES, sheetTone } from '../../lib/academics'
import { api } from '../../lib/api'
import { can } from '../../lib/session'

/** One learner: a rating for each skill, and remarks for the family. */
function LearnerForm(props) {
  const [ratings, setRatings] = createStore({ ...props.learner.ratings })
  const { busy, error, run } = createAction()
  const active = () => props.items.filter((i) => i.active)
  const left = () => active().filter((i) => !ratings[i.id]).length
  let form
  const save = (next) => {
    const body = {
      ratings: Object.fromEntries(active().filter((i) => ratings[i.id]).map((i) => [i.id, ratings[i.id]])),
      remarks: new FormData(form).get('remarks') ?? '',
    }
    run(() => api(`${props.path}/learners/${props.learner.enrollment_id}`, { method: 'PUT', body })).then((ok) => ok && props.onSaved(next))
  }
  return (
    <form ref={form} class="space-y-5" onSubmit={(e) => { e.preventDefault(); save(props.hasNext) }}>
      <For each={byArea(props.items)}>
        {([area, skills]) => (
          <section>
            <h3 class="mb-1 font-semibold">{area}</h3>
            <ul class="divide-y divide-line border-y border-line">
              <For each={skills}>
                {(i) => (
                  <li class="flex flex-wrap items-center justify-between gap-2 py-2 text-sm">
                    <span class="min-w-40 flex-1">{i.skill}{!i.active && <span class="text-muted"> (no longer on the list)</span>}</span>
                    <Show when={props.canEdit && i.active} fallback={<span class="font-medium">{RATINGS[ratings[i.id]] ?? 'Not rated'}</span>}>
                      <div role="radiogroup" aria-label={i.skill} class="flex">
                        <For each={Object.entries(RATINGS)}>
                          {([r, name], j) => (
                            <button
                              type="button" role="radio" aria-checked={ratings[i.id] === r} aria-label={name} title={name}
                              class="min-h-11 min-w-11 border border-line px-2 text-sm md:min-h-8"
                              classList={{
                                'rounded-l-md': j() === 0,
                                'rounded-r-md': j() === 2,
                                '-ml-px': j() > 0,
                                'relative z-[1] border-accent bg-accent text-surface': ratings[i.id] === r,
                                'bg-surface hover:bg-canvas': ratings[i.id] !== r,
                              }}
                              onClick={() => setRatings(i.id, r)}
                            >
                              {r}
                            </button>
                          )}
                        </For>
                      </div>
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </For>
      <Show when={props.canEdit} fallback={<Show when={props.learner.remarks}><p class="text-sm"><span class="text-muted">Remarks: </span>{props.learner.remarks}</p></Show>}>
        <Field label="Remarks for the family" hint="Optional. Printed on the report card.">
          <textarea class="input min-h-20 py-2" name="remarks" maxlength="500" value={props.learner.remarks} />
        </Field>
        <Message tone="danger">{error()}</Message>
        <div class="flex flex-wrap items-center gap-2">
          <button class="btn btn-primary" disabled={busy()}>{props.hasNext ? 'Save and go to the next' : 'Save'}</button>
          <Show when={props.hasNext}><button type="button" class="btn" disabled={busy()} onClick={() => save(false)}>Save and close</button></Show>
          <span class="text-sm text-muted tabular-nums">{left() ? `${left()} not rated yet` : 'All rated'}</span>
        </div>
      </Show>
    </form>
  )
}

/** The progress checklist of a Nursery or Kinder section for one grading period. */
export default function Checklist() {
  const params = useParams()
  const navigate = useNavigate()
  const path = () => `/sections/${params.id}/checklist/${params.period}`
  const [data, { refetch }] = createResource(path, api)
  const [open, setOpen] = createSignal(null)
  const [returning, setReturning] = createSignal(false)
  const { busy, error, run } = createAction()
  const d = () => data.latest
  const index = () => d()?.learners.findIndex((l) => l.enrollment_id === open()) ?? -1
  const active = () => d().items.filter((i) => i.active)
  const rated = (l) => active().filter((i) => l.ratings[i.id]).length
  const period = () => periodName(d().section.periods, d().period)
  const back = () => (can('grades.view') ? ['/grades', 'Grades'] : ['/my/classes', 'My classes'])

  async function saved(next) {
    const following = next ? d().learners[index() + 1]?.enrollment_id : null
    await refetch()
    setOpen(following ?? null)
  }
  const act = (action, question) => confirm(question) && run(() => api(`${path()}/${action}`, { method: 'POST' })).then(refetch)
  const giveBack = (e) => {
    e.preventDefault()
    const reason = new FormData(e.currentTarget).get('reason')
    run(() => api(`${path()}/return`, { method: 'POST', body: { reason } })).then((ok) => ok && (setReturning(false), refetch()))
  }

  return (
    <>
      <A href={back()[0]} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> {back()[1]}</A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={d()} fallback={<Loading />}>
          <PageHeader title={`Progress checklist, ${d().section.grade_level} ${d().section.name}`}>
            <Show when={d().can_edit && d().learners.length}>
              <button class="btn btn-primary" disabled={busy()} onClick={() => act('submit', `Submit the checklist of ${period().toLowerCase()} to the Registrar? You cannot change it after that unless it is returned.`)}>Submit to Registrar</button>
            </Show>
            <Show when={d().can_manage && ['submitted', 'released'].includes(d().status)}>
              <button class="btn" disabled={busy()} onClick={() => setReturning(true)}>Return to adviser</button>
            </Show>
            <Show when={d().can_manage && d().status === 'submitted'}>
              <button class="btn btn-primary" disabled={busy()} onClick={() => act('release', `Release ${period().toLowerCase()} of ${d().section.grade_level} ${d().section.name}? Families are notified and see it on the report card.`)}>Release</button>
            </Show>
          </PageHeader>
          <p class="mb-4 text-sm text-muted">School year {d().section.school_year}, adviser {d().section.adviser ?? 'not assigned'}</p>
          <div class="mb-4 flex flex-wrap items-center gap-3">
            <select class="input w-auto" aria-label="Grading period" onChange={(e) => navigate(`/sections/${params.id}/checklist/${e.currentTarget.value}`)}>
              <For each={periodList(d().section.periods)}>{(n) => <option value={n} selected={n === d().period}>{periodName(d().section.periods, n)}</option>}</For>
            </select>
            <Badge tone={sheetTone(d().status)}>{SHEET_STATUSES[d().status]}</Badge>
            <span class="text-sm text-muted">{Object.entries(RATINGS).map(([r, name]) => `${r} ${name}`).join(', ')}</span>
          </div>
          <div class="mb-4 space-y-2">
            <Message tone="danger">{error()}</Message>
            <Show when={d().status === 'draft' && d().returned_reason}>
              <Message tone="danger">Returned by the Registrar: {d().returned_reason}</Message>
            </Show>
          </div>
          <Show when={active().length} fallback={<p class="panel p-4 text-muted">There are no skills on the list of this level yet. The Admin adds them under School setup, Grade levels.</p>}>
            <Show when={d().learners.length} fallback={<p class="panel p-4 text-muted">No learners are enrolled in this section.</p>}>
              <ul class="panel divide-y divide-line">
                <For each={d().learners}>
                  {(l) => (
                    <li class="flex flex-wrap items-center justify-between gap-2 px-4 py-2">
                      <span class="min-w-0">
                        <span class="block truncate">{l.name}</span>
                        <span class="text-xs text-muted"><span class="font-mono">{l.student_number}</span><A href={`/report-cards/${l.enrollment_id}`} class="ml-3 underline">Report card</A></span>
                      </span>
                      <span class="flex items-center gap-3">
                        <span class="text-sm tabular-nums" classList={{ 'text-muted': rated(l) < active().length }}>{rated(l)} of {active().length} rated</span>
                        <button class="btn" aria-label={`${d().can_edit ? 'Rate' : 'View'} ${l.name}`} onClick={() => setOpen(l.enrollment_id)}>{d().can_edit ? 'Rate' : 'View'}</button>
                      </span>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </Show>
          <Drawer open={index() >= 0} onClose={() => setOpen(null)} title={d().learners[index()]?.name ?? ''}>
            <Show when={open()} keyed>
              <LearnerForm learner={d().learners[index()]} items={d().items} canEdit={d().can_edit} path={path()} hasNext={index() < d().learners.length - 1} onSaved={saved} />
            </Show>
          </Drawer>
          <Drawer open={returning()} onClose={() => setReturning(false)} title="Return to adviser">
            <form class="space-y-4" onSubmit={giveBack}>
              <Show when={d().status === 'released'}><p class="text-sm text-muted">Families will not see this period until it is released again.</p></Show>
              <Field label="What should be changed"><textarea class="input min-h-24 py-2" name="reason" required minlength="3" maxlength="300" /></Field>
              <Message tone="danger">{error()}</Message>
              <button class="btn btn-primary" disabled={busy()}>Return</button>
            </form>
          </Drawer>
        </Show>
      </Show>
    </>
  )
}

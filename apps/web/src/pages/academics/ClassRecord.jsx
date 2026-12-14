import { A, useNavigate, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createComputed, createResource, createSignal, For, Show } from 'solid-js'
import { createStore, reconcile } from 'solid-js/store'
import { CsvButton, Badge, createAction, Drawer, Field, Message, PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { hundredths, initialGrade, periodName, SHEET_STATUSES, sheetTone, transmute } from '../../lib/academics'
import { can } from '../../lib/session'
import Loading from '../../components/Loading'

const COMPONENTS = [
  ['ww', 'Written works'],
  ['pt', 'Performance tasks'],
  ['qa', 'Quarterly assessment'],
]

const toScore = (v) => (v === '' || v == null ? null : Number(v))

/** DepEd summary class record: raw totals per component against the highest possible score. */
export default function ClassRecord() {
  const params = useParams()
  const navigate = useNavigate()
  const path = () => `/grade-sheets/${params.offering}/${params.quarter}`
  const [view, { mutate, refetch }] = createResource(path, (p) => api(p))
  const [max, setMax] = createStore({ ww: '', pt: '', qa: '' })
  const [scores, setScores] = createStore({})
  const [dirty, setDirty] = createSignal(false)
  const [returning, setReturning] = createSignal(false)
  const { busy, error, run } = createAction()

  // Runs before render, so the inputs never read a row that is not loaded yet.
  createComputed(() => {
    const v = view.latest
    if (!v) return
    setMax(reconcile({ ww: v.sheet?.ww_max || '', pt: v.sheet?.pt_max || '', qa: v.sheet?.qa_max || '' }))
    setScores(reconcile(Object.fromEntries(v.rows.map((r) => [r.enrollment_id, { ww: r.ww ?? '', pt: r.pt ?? '', qa: r.qa ?? '' }]))))
    setDirty(false)
  })

  const v = () => view.latest
  const status = () => v()?.sheet?.status ?? 'not_started'
  const maxima = () => COMPONENTS.map(([k]) => Number(max[k]) || 0)
  const over = (k, value) => value !== '' && (Number(value) < 0 || Number(value) > (Number(max[k]) || 0))
  /** Initial grade in hundredths and the quarterly grade, or null until all three scores are in. */
  function computed(id) {
    const s = scores[id]
    if (!s || maxima().includes(0)) return null
    const values = COMPONENTS.map(([k]) => s[k])
    if (values.some((x) => x === '') || COMPONENTS.some(([k]) => over(k, s[k]))) return null
    const ig = initialGrade(values.map(Number), maxima(), v().weights)
    return [ig, transmute(ig, v().class.passing_initial)]
  }
  /** The grade here, or the one submitted in the section the learner moved from. */
  const gradeOf = (r) => computed(r.enrollment_id)?.[1] ?? r.carried_grade
  const missing = () => v()?.rows.filter((r) => gradeOf(r) == null).length ?? 0

  const body = () => ({
    ww_max: Number(max.ww) || 0,
    pt_max: Number(max.pt) || 0,
    qa_max: Number(max.qa) || 0,
    entries: v().rows.map((r) => ({ enrollment_id: r.enrollment_id, ...Object.fromEntries(COMPONENTS.map(([k]) => [k, toScore(scores[r.enrollment_id][k])])) })),
  })
  const save = () => run(async () => mutate(await api(path(), { method: 'PUT', body: body() })))
  async function submit() {
    if (!confirm('Submit this class record to the Registrar? You cannot change it after submitting unless the Registrar returns it.')) return
    const ok = await run(async () => {
      await api(path(), { method: 'PUT', body: body() })
      await api(`${path()}/submit`, { method: 'POST' })
    })
    refetch()
    if (ok) setDirty(false)
  }
  const lock = () => run(() => api(`${path()}/lock`, { method: 'POST' })).then((ok) => ok && refetch())
  function sendBack(e) {
    e.preventDefault()
    const reason = new FormData(e.currentTarget).get('reason')
    run(() => api(`${path()}/return`, { method: 'POST', body: { reason } })).then((ok) => ok && (setReturning(false), refetch()))
  }

  const input = (id, k) => (
    <input
      class="input w-16 px-2 text-right tabular-nums md:w-20"
      classList={{ 'border-danger text-danger': over(k, scores[id][k]) }}
      inputmode="numeric"
      aria-label={COMPONENTS.find(([c]) => c === k)[1]}
      value={scores[id][k]}
      onInput={(e) => (setScores(id, k, e.currentTarget.value.replace(/\D/g, '')), setDirty(true))}
    />
  )

  return (
    <>
      <A href={can('grades.view') ? '/grades' : '/my/classes'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> {can('grades.view') ? 'Grades' : 'My classes'}
      </A>
      <Show when={!view.error} fallback={<p class="panel p-4 text-danger" role="alert">{view.error.message}</p>}>
        <Show when={v()} fallback={<Loading />}>
          <PageHeader title={`${v().class.subject_name}, ${v().class.grade_level} ${v().class.section}`}>
            <Show when={v().can_manage && status() === 'submitted'}>
              <button class="btn btn-primary" disabled={busy()} onClick={lock}>Lock</button>
            </Show>
            <Show when={v().can_manage && ['submitted', 'locked', 'released'].includes(status())}>
              <button class="btn btn-danger" onClick={() => setReturning(true)}>Return to teacher</button>
            </Show>
          </PageHeader>
          <div class="mb-4 flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
            <span class="text-muted">
              <span class="font-mono">{v().class.subject_code}</span>, {v().class.school_year}, teacher {v().class.teacher ?? 'not assigned'}
            </span>
            <Badge tone={sheetTone(status())}>{SHEET_STATUSES[status()]}</Badge>
            <Show when={v().sheet?.submitted_at && status() !== 'draft'}>
              <span class="text-muted">Submitted {when(v().sheet.submitted_at)}</span>
            </Show>
          </div>
          <nav aria-label="Grading period" class="mb-4 flex gap-2">
            <For each={v().quarters}>
              {(q) => (
                <button
                  class="btn"
                  classList={{ 'border-accent text-accent': q === v().quarter }}
                  aria-current={q === v().quarter ? 'page' : undefined}
                  onClick={() => (!dirty() || confirm('Leave without saving your changes?')) && navigate(`/class-records/${params.offering}/${q}`)}
                >
                  {periodName(v().class.periods, q)}
                </button>
              )}
            </For>
          </nav>
          <Show when={v().sheet?.returned_reason && status() === 'draft'}>
            <div class="mb-4"><Message tone="danger">Returned by the Registrar: {v().sheet.returned_reason}</Message></div>
          </Show>
          <div class="mb-4"><Message tone="danger">{error()}</Message></div>

          <section class="panel mb-4 p-4">
            <h2 class="mb-3 text-sm font-medium">Highest possible score</h2>
            <div class="grid gap-3 sm:grid-cols-3">
              <For each={COMPONENTS}>
                {([k, label], i) => (
                  <Field label={`${label}, ${v().weights[i()]}%`}>
                    <input
                      class="input tabular-nums"
                      inputmode="numeric"
                      disabled={!v().can_edit}
                      value={max[k]}
                      onInput={(e) => (setMax(k, e.currentTarget.value.replace(/\D/g, '')), setDirty(true))}
                    />
                  </Field>
                )}
              </For>
            </div>
          </section>

          <Show when={v().rows.length} fallback={<p class="panel p-4 text-muted">No learners are enrolled in this class yet.</p>}>
            <div class="panel overflow-x-auto">
              <table class="w-full text-left text-sm">
                <thead class="border-b border-line text-muted">
                  <tr>
                    <th class="sticky left-0 bg-surface px-3 py-2 font-medium">Learner</th>
                    <th class="px-2 py-2 text-right font-medium" title="Written works">WW</th>
                    <th class="px-2 py-2 text-right font-medium" title="Performance tasks">PT</th>
                    <th class="px-2 py-2 text-right font-medium" title="Quarterly assessment">QA</th>
                    <th class="px-2 py-2 text-right font-medium">Initial</th>
                    <th class="px-3 py-2 text-right font-medium">Grade</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-line">
                  <For each={v().rows}>
                    {(r, i) => (
                      <>
                        <Show when={i() === 0 || v().rows[i() - 1].sex !== r.sex}>
                          <tr class="bg-canvas"><td colspan="6" class="px-3 py-1 text-xs font-medium text-muted">{r.sex === 'female' ? 'Female' : 'Male'}</td></tr>
                        </Show>
                        <tr>
                          <td class="sticky left-0 max-w-44 bg-surface px-3 py-1.5">
                            <span class="block truncate">{r.name}</span>
                            <span class="block font-mono text-xs text-muted">{r.student_number}</span>
                            <Show when={r.carried_grade != null}><span class="block text-xs text-muted">Grade from {r.carried_from}</span></Show>
                          </td>
                          <For each={COMPONENTS}>
                            {([k]) => (
                              <td class="px-2 py-1.5 text-right tabular-nums">
                                <Show when={v().can_edit && r.carried_grade == null} fallback={scores[r.enrollment_id]?.[k] === '' ? '' : scores[r.enrollment_id]?.[k]}>
                                  {input(r.enrollment_id, k)}
                                </Show>
                              </td>
                            )}
                          </For>
                          <td class="px-2 py-1.5 text-right text-muted tabular-nums">{computed(r.enrollment_id) ? hundredths(computed(r.enrollment_id)[0]) : ''}</td>
                          <td class="px-3 py-1.5 text-right font-medium tabular-nums" classList={{ 'text-danger': gradeOf(r) != null && gradeOf(r) < 75 }}>
                            {gradeOf(r) ?? ''}
                          </td>
                        </tr>
                      </>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
            <CsvButton
              name={`class-record-${v().class.subject_code}-${periodName(v().class.periods, v().quarter).toLowerCase().replace(' ', '-')}`}
              rows={v().rows}
              columns={[
                { label: 'Student no.', cell: (r) => r.student_number },
                { label: 'Learner', cell: (r) => r.name },
                { label: 'Sex', cell: (r) => (r.sex === 'female' ? 'Female' : 'Male') },
                ...COMPONENTS.map(([k, label]) => ({ label: `${label} (of ${max[k]})`, cell: (r) => scores[r.enrollment_id]?.[k] })),
                { label: 'Initial grade', cell: (r) => (computed(r.enrollment_id) ? hundredths(computed(r.enrollment_id)[0]) : '') },
                { label: 'Grade', cell: gradeOf },
              ]}
            />
            <Show when={v().can_edit}>
              <div class="mt-4 flex flex-wrap items-center gap-2">
                <button class="btn" disabled={busy()} onClick={save}>Save draft</button>
                <button class="btn btn-primary" disabled={busy() || missing() > 0} onClick={submit}>Submit to Registrar</button>
                <span class="text-sm text-muted">
                  {missing() > 0 ? `${missing()} of ${v().rows.length} learners have no grade yet.` : 'Every learner has a grade.'}
                  {dirty() ? ' Unsaved changes.' : ''}
                </span>
              </div>
            </Show>
          </Show>

          <Drawer open={returning()} onClose={() => setReturning(false)} title="Return to teacher">
            <form class="space-y-4" onSubmit={sendBack}>
              <Message tone="danger">{error()}</Message>
              <Show when={status() === 'released'}>
                <p class="text-sm">These grades are released. Families stop seeing this subject's grade until it is released again.</p>
              </Show>
              <Field label="What needs to change" hint="The teacher sees this on the class record and gets a notification.">
                <textarea class="input min-h-24 py-2" name="reason" required minlength="5" maxlength="300" />
              </Field>
              <button class="btn btn-danger" disabled={busy()}>Return class record</button>
            </form>
          </Drawer>
        </Show>
      </Show>
    </>
  )
}

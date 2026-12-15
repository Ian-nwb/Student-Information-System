import { A, useNavigate, useParams } from '@solidjs/router'
import { ChevronLeft, Plus, X } from 'lucide-solid'
import { createComputed, createMemo, createResource, createSignal, For, Show, untrack } from 'solid-js'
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
const digits = (v) => v.replace(/\D/g, '')
/** Activities can be listed for these two; the quarterly assessment is one score. */
const LISTED = [
  ['ww', 'Written works', 'Quiz'],
  ['pt', 'Performance tasks', 'Task'],
]

/**
 * DepEd class record: raw totals per component against the highest possible score. Written
 * works and performance tasks can also be kept one column per activity; their totals and
 * highest scores are then the sums.
 */
export default function ClassRecord() {
  const params = useParams()
  const navigate = useNavigate()
  const path = () => `/grade-sheets/${params.offering}/${params.quarter}`
  const [view, { mutate, refetch }] = createResource(path, (p) => api(p))
  const [max, setMax] = createStore({ ww: '', pt: '', qa: '' })
  const [scores, setScores] = createStore({})
  // [{ component, title, max_score, scores: { [enrollment_id]: '' } }]
  const [acts, setActs] = createStore([])
  const [dirty, setDirty] = createSignal(false)
  const [returning, setReturning] = createSignal(false)
  const { busy, error, run } = createAction()

  // Runs before render, so the inputs never read a row that is not loaded yet.
  createComputed(() => {
    const v = view.latest
    if (!v) return
    setMax(reconcile({ ww: v.sheet?.ww_max || '', pt: v.sheet?.pt_max || '', qa: v.sheet?.qa_max || '' }))
    setScores(reconcile(Object.fromEntries(v.rows.map((r) => [r.enrollment_id, { ww: r.ww ?? '', pt: r.pt ?? '', qa: r.qa ?? '' }]))))
    setActs(reconcile((v.activities ?? []).map((a) => ({ ...a, max_score: String(a.max_score), scores: Object.fromEntries(a.scores.map((s) => [s.enrollment_id, String(s.score)])) }))))
    setDirty(false)
  })

  const v = () => view.latest
  const status = () => v()?.sheet?.status ?? 'not_started'
  const listed = (k) => acts.map((a, i) => [a, i]).filter(([a]) => a.component === k)
  /** The highest possible score: the sum of the activities when there are some. */
  const maxOf = (k) => (listed(k).length ? listed(k).reduce((sum, [a]) => sum + (Number(a.max_score) || 0), 0) : Number(max[k]) || 0)
  /** A learner's total: the sum of their activity scores, blank until they have one. */
  function scoreOf(id, k) {
    if (!listed(k).length) return scores[id]?.[k] ?? ''
    const given = listed(k).map(([a]) => a.scores[id] ?? '').filter((x) => x !== '')
    return given.length ? String(given.reduce((sum, x) => sum + Number(x), 0)) : ''
  }
  const maxima = () => COMPONENTS.map(([k]) => maxOf(k))
  const over = (k, value) => value !== '' && (Number(value) < 0 || Number(value) > maxOf(k))
  const overActivity = (a, value) => value !== '' && Number(value) > (Number(a.max_score) || 0)
  const anyOver = (id) => acts.some((a) => overActivity(a, a.scores[id] ?? ''))
  /** Initial grade in hundredths and the quarterly grade, or null until all three scores are in. */
  function computed(id) {
    const s = scores[id]
    if (!s || maxima().includes(0)) return null
    const values = COMPONENTS.map(([k]) => scoreOf(id, k))
    if (values.some((x) => x === '') || COMPONENTS.some(([k], i) => over(k, values[i])) || anyOver(id)) return null
    const ig = initialGrade(values.map(Number), maxima(), v().weights)
    return [ig, transmute(ig, v().class.passing_initial)]
  }
  /** The grade here, or the one submitted in the section the learner moved from. */
  const gradeOf = (r) => computed(r.enrollment_id)?.[1] ?? r.carried_grade
  const missing = () => v()?.rows.filter((r) => gradeOf(r) == null).length ?? 0

  const body = () => ({
    ww_max: maxOf('ww'),
    pt_max: maxOf('pt'),
    qa_max: maxOf('qa'),
    entries: v().rows.map((r) => ({ enrollment_id: r.enrollment_id, ...Object.fromEntries(COMPONENTS.map(([k]) => [k, toScore(scoreOf(r.enrollment_id, k))])) })),
    activities: acts.map((a) => ({
      component: a.component,
      title: a.title.trim(),
      max_score: Number(a.max_score) || 0,
      scores: Object.entries(a.scores).filter(([, x]) => x !== '').map(([id, x]) => ({ enrollment_id: Number(id), score: Number(x) })),
    })),
  })
  const change = (fn) => (fn(), setDirty(true))
  const addActivity = (k, word) => change(() => setActs(acts.length, { component: k, title: `${word} ${listed(k).length + 1}`, max_score: '', scores: {} }))
  const removeActivity = (i) => (acts[i].scores && Object.values(acts[i].scores).every((x) => x === '') || confirm(`Remove ${acts[i].title} and its scores?`)) && change(() => setActs(acts.filter((_, j) => j !== i)))
  // Rebuilt only when an activity is added or removed, so typing keeps the focus.
  const shape = createMemo(() => acts.map((a) => a.component).join())
  const groups = createMemo(() => (shape(), untrack(() => Object.fromEntries(LISTED.map(([k]) => [k, listed(k)])))))
  /** Columns of the table: each activity, then the total, or one input per component. */
  const columns = createMemo(() =>
    COMPONENTS.flatMap(([k, label]) => {
      const list = groups()[k] ?? []
      return list.length ? [...list.map(([a, i]) => ({ k, a, i })), { k, total: true, label }] : [{ k, label }]
    }),
  )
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
      onInput={(e) => (setScores(id, k, digits(e.currentTarget.value)), setDirty(true))}
    />
  )
  const activityInput = (id, a, i) => (
    <input
      class="input w-14 px-2 text-right tabular-nums md:w-16"
      classList={{ 'border-danger text-danger': overActivity(a, a.scores[id] ?? '') }}
      inputmode="numeric"
      aria-label={a.title}
      value={a.scores[id] ?? ''}
      onInput={(e) => change(() => setActs(i, 'scores', id, digits(e.currentTarget.value)))}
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
                  <Field label={`${label}, ${v().weights[i()]}%`} hint={listed(k).length ? `The sum of ${listed(k).length} ${listed(k).length === 1 ? 'activity' : 'activities'}.` : undefined}>
                    <input
                      class="input tabular-nums"
                      inputmode="numeric"
                      disabled={!v().can_edit || listed(k).length > 0}
                      value={listed(k).length ? maxOf(k) : max[k]}
                      onInput={(e) => (setMax(k, digits(e.currentTarget.value)), setDirty(true))}
                    />
                  </Field>
                )}
              </For>
            </div>
          </section>

          <Show when={v().can_edit || acts.length}>
            <section class="panel mb-4 p-4">
              <h2 class="text-sm font-medium">Activities</h2>
              <p class="mb-3 max-w-2xl text-sm text-muted">
                Optional. List each quiz, seatwork or project to enter its scores in its own column. A learner's total is the sum of their scores; a blank counts as zero once they have any score in that component.
              </p>
              <div class="grid gap-4 md:grid-cols-2">
                <For each={LISTED}>
                  {([k, label, word]) => (
                    <div>
                      <h3 class="mb-2 text-sm text-muted">{label}</h3>
                      <ul class="space-y-2">
                        <For each={groups()[k]}>
                          {([a, i]) => (
                            <li class="flex items-center gap-2">
                              <input class="input min-w-0 flex-1" aria-label="Activity" maxlength="60" disabled={!v().can_edit} value={a.title} onInput={(e) => change(() => setActs(i, 'title', e.currentTarget.value))} />
                              <input class="input w-20 tabular-nums" aria-label={`Highest score of ${a.title}`} placeholder="Score" inputmode="numeric" disabled={!v().can_edit} value={a.max_score} onInput={(e) => change(() => setActs(i, 'max_score', digits(e.currentTarget.value)))} />
                              <Show when={v().can_edit}>
                                <button type="button" class="btn px-2" aria-label={`Remove ${a.title}`} onClick={() => removeActivity(i)}><X size={16} /></button>
                              </Show>
                            </li>
                          )}
                        </For>
                      </ul>
                      <Show when={v().can_edit}>
                        <button type="button" class="btn mt-2" onClick={() => addActivity(k, word)}><Plus size={16} /> Add {word.toLowerCase()}</button>
                      </Show>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </Show>

          <Show when={v().rows.length} fallback={<p class="panel p-4 text-muted">No learners are enrolled in this class yet.</p>}>
            <div class="panel overflow-x-auto">
              <table class="w-full text-left text-sm">
                <thead class="border-b border-line text-muted">
                  <tr>
                    <th class="sticky left-0 bg-surface px-3 py-2 font-medium">Learner</th>
                    <For each={columns()}>
                      {(c) => (
                        <th class="px-2 py-2 text-right align-bottom font-medium" title={c.a ? c.a.title : c.label}>
                          <Show when={c.a} fallback={<>{c.k.toUpperCase()}<Show when={c.total}><span class="block text-xs font-normal">total</span></Show></>}>
                            <span class="block max-w-20 truncate">{c.a.title}</span>
                            <span class="block text-xs font-normal">of {c.a.max_score || 0}</span>
                          </Show>
                        </th>
                      )}
                    </For>
                    <th class="px-2 py-2 text-right font-medium">Initial</th>
                    <th class="px-3 py-2 text-right font-medium">Grade</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-line">
                  <For each={v().rows}>
                    {(r, i) => (
                      <>
                        <Show when={i() === 0 || v().rows[i() - 1].sex !== r.sex}>
                          <tr class="bg-canvas"><td colspan={columns().length + 3} class="px-3 py-1 text-xs font-medium text-muted">{r.sex === 'female' ? 'Female' : 'Male'}</td></tr>
                        </Show>
                        <tr>
                          <td class="sticky left-0 max-w-44 bg-surface px-3 py-1.5">
                            <span class="block truncate">{r.name}</span>
                            <span class="block font-mono text-xs text-muted">{r.student_number}</span>
                            <Show when={r.carried_grade != null}><span class="block text-xs text-muted">Grade from {r.carried_from}</span></Show>
                          </td>
                          <For each={columns()}>
                            {(c) => (
                              <td class="px-2 py-1.5 text-right tabular-nums" classList={{ 'font-medium': c.total, 'text-danger': c.total && over(c.k, scoreOf(r.enrollment_id, c.k)) }}>
                                <Show when={!c.total} fallback={scoreOf(r.enrollment_id, c.k)}>
                                  <Show when={v().can_edit && r.carried_grade == null} fallback={c.a ? c.a.scores[r.enrollment_id] ?? '' : scores[r.enrollment_id]?.[c.k] ?? ''}>
                                    {c.a ? activityInput(r.enrollment_id, c.a, c.i) : input(r.enrollment_id, c.k)}
                                  </Show>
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
                ...acts.map((a) => ({ label: `${a.title} (of ${a.max_score})`, cell: (r) => a.scores[r.enrollment_id] ?? '' })),
                ...COMPONENTS.map(([k, label]) => ({ label: `${label} (of ${maxOf(k)})`, cell: (r) => scoreOf(r.enrollment_id, k) })),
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

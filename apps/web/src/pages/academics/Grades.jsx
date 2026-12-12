import { A } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Message, PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { SHEET_STATUSES, sheetTone } from '../../lib/academics'
import { can } from '../../lib/session'

// shortcut: the starting quarter is guessed from the month, not from the school's quarter dates; add those dates to school years when schools need them.
const QUARTER_BY_MONTH = [3, 4, 4, 4, 4, 1, 1, 1, 2, 2, 3, 3]

/** The Registrar's view of every class record for a quarter: lock, return and release. */
export default function Grades() {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [year, setYear] = createSignal(null)
  const [quarter, setQuarter] = createSignal(QUARTER_BY_MONTH[new Date().getMonth()])
  const [status, setStatus] = createSignal('')
  const yearId = () => year() ?? lookups.latest?.school_years.find((y) => y.is_current)?.id
  const [sheets, { refetch }] = createResource(
    () => yearId() && [yearId(), quarter()],
    ([y, q]) => api(`/grades/sheets?school_year_id=${y}&quarter=${q}`),
  )
  const { busy, error, run } = createAction()
  const [notice, setNotice] = createSignal('')
  const statusOf = (s) => s.status ?? 'not_started'
  const count = (st) => sheets.latest?.filter((s) => statusOf(s) === st).length ?? 0
  const shown = () => sheets.latest?.filter((s) => !status() || statusOf(s) === status())

  async function release() {
    if (!confirm(`Release ${count('locked')} locked class records for quarter ${quarter()}? Students and parents are notified and can see these grades on the report card.`)) return
    setNotice('')
    await run(async () => {
      const r = await api('/grades/release', { method: 'POST', body: { school_year_id: yearId(), quarter: quarter() } })
      setNotice(`${r.released} class records released.`)
    })
    refetch()
  }

  return (
    <>
      <PageHeader title="Grades">
        <Show when={can('grades.manage')}>
          <button class="btn btn-primary" disabled={busy() || count('locked') === 0} onClick={release}>
            Release quarter {quarter()}
          </button>
        </Show>
      </PageHeader>
      <p class="mb-4 max-w-2xl text-sm text-muted">
        Teachers submit each class record. Check it, then lock it or return it with a reason. Releasing a quarter shows every locked grade to students and parents at once.
      </p>
      <div class="mb-3 flex flex-wrap gap-2">
        <select class="input sm:w-48" aria-label="School year" onChange={(e) => setYear(Number(e.currentTarget.value))}>
          <For each={lookups.latest?.school_years}>{(y) => <option value={y.id} selected={y.id === yearId()}>{y.name}</option>}</For>
        </select>
        <select class="input sm:w-40" aria-label="Quarter" onChange={(e) => setQuarter(Number(e.currentTarget.value))}>
          <For each={[1, 2, 3, 4]}>{(q) => <option value={q} selected={q === quarter()}>Quarter {q}</option>}</For>
        </select>
      </div>
      <div class="mb-3 flex flex-wrap gap-2" role="group" aria-label="Status">
        <For each={['', ...Object.keys(SHEET_STATUSES)]}>
          {(st) => (
            <button class="btn" classList={{ 'border-accent text-accent': status() === st }} aria-pressed={status() === st} onClick={() => setStatus(st)}>
              {st ? SHEET_STATUSES[st] : 'All'} <span class="tabular-nums text-muted">{st ? count(st) : (sheets.latest?.length ?? 0)}</span>
            </button>
          )}
        </For>
      </div>
      <div class="mb-3 space-y-2">
        <Message tone="danger">{error()}</Message>
        <Message tone="ok">{notice()}</Message>
      </div>
      <Async resource={sheets} refetch={refetch} rows={shown} empty="No class records match.">
        {(rows) => (
          <DataTable
            csv="grades"
            rows={rows()}
            columns={[
              { label: 'Class', cell: (s) => `${s.grade_level} ${s.section}` },
              { label: 'Subject', cell: (s) => <><span class="font-mono">{s.subject_code}</span> {s.subject_name}</> },
              { label: 'Teacher', cell: (s) => s.teacher ?? <span class="text-muted">Not assigned</span> },
              { label: 'Graded', cell: (s) => <span class="whitespace-nowrap tabular-nums">{s.graded} of {s.students}</span> },
              { label: 'Status', cell: (s) => <Badge tone={sheetTone(statusOf(s))}>{SHEET_STATUSES[statusOf(s)]}</Badge> },
              { label: 'Submitted', cell: (s) => (s.submitted_at && statusOf(s) !== 'draft' ? when(s.submitted_at) : '') },
              { label: '', cell: (s) => <A class="btn" href={`/class-records/${s.offering_id}/${quarter()}`}>Open</A> },
            ]}
            mobile={(s) => (
              <A href={`/class-records/${s.offering_id}/${quarter()}`} class="block">
                <span class="flex items-center justify-between gap-2">
                  <span class="font-medium">{s.grade_level} {s.section}, {s.subject_code}</span>
                  <Badge tone={sheetTone(statusOf(s))}>{SHEET_STATUSES[statusOf(s)]}</Badge>
                </span>
                <span class="block text-sm text-muted">{s.teacher ?? 'No teacher'}, {s.graded} of {s.students} graded</span>
              </A>
            )}
          />
        )}
      </Async>
    </>
  )
}

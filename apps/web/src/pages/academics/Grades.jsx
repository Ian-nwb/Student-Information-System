import { A } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, manila, Message, PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { periodList, periodName, periodOn, SHEET_STATUSES, sheetTone } from '../../lib/academics'
import { pickYear, yearIn } from '../../lib/year'
import { can } from '../../lib/session'

/** The Registrar's view of every class record for a quarter: lock, return and release. */
export default function Grades() {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [picked, setPicked] = createSignal(null)
  const [status, setStatus] = createSignal('')
  const yearId = () => yearIn(lookups.latest?.school_years)?.id
  const schoolYear = () => lookups.latest?.school_years.find((y) => y.id === yearId())
  const periods = () => schoolYear()?.periods ?? 4
  // Opens on the period in progress, whatever the year.
  const quarter = () => Math.min(periods(), picked() ?? (schoolYear() ? periodOn(schoolYear(), manila()) : 1))
  const period = () => periodName(periods(), quarter())
  const [grade, setGrade] = createSignal('')
  const [section, setSection] = createSignal('')
  const [q, setQ] = createSignal('')
  const [sheets, { refetch }] = createResource(
    () => yearId() && [yearId(), quarter()],
    ([y, q]) => api(`/grades/sheets?school_year_id=${y}&quarter=${q}`),
  )
  const [checklists] = createResource(
    () => yearId() && [yearId(), quarter()],
    ([y, q]) => api(`/grades/checklists?school_year_id=${y}&quarter=${q}`),
  )
  const { busy, error, run } = createAction()
  const [notice, setNotice] = createSignal('')
  const statusOf = (s) => s.status ?? 'not_started'
  const all = () => sheets.latest ?? []
  const unique = (list) => [...new Set(list)]
  const grades = () => unique(all().map((s) => s.grade_level))
  const sections = () => unique(all().filter((s) => !grade() || s.grade_level === grade()).map((s) => s.section))
  const matches = (s) =>
    (!grade() || s.grade_level === grade()) &&
    (!section() || s.section === section()) &&
    `${s.subject_code} ${s.subject_name} ${s.teacher ?? ''}`.toLowerCase().includes(q().trim().toLowerCase())
  const filtered = () => all().filter(matches)
  const count = (st) => filtered().filter((s) => statusOf(s) === st).length
  const shown = () => filtered().filter((s) => !status() || statusOf(s) === status())
  // Releasing covers the whole school, not only what the filters show.
  const locked = () => all().filter((s) => statusOf(s) === 'locked').length

  const toCheck = () => (checklists.error ? [] : (checklists.latest ?? [])).filter((s) => s.status === 'submitted').length

  async function release() {
    if (!confirm(`Release all ${locked()} locked class records of ${period().toLowerCase()}, in every section? Students and parents are notified and can see these grades on the report card.`)) return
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
          <button class="btn btn-primary" disabled={busy() || locked() === 0} onClick={release}>
            Release {period().toLowerCase()}
          </button>
        </Show>
      </PageHeader>
      <p class="mb-4 max-w-2xl text-sm text-muted">
        Teachers submit each class record. Check it, then lock it or return it with a reason. Releasing shows every locked grade of the period to students and parents at once.
        <Show when={toCheck()}>{' '}<a href="#checklists" class="text-ink underline underline-offset-2">{toCheck() === 1 ? '1 preschool checklist is' : `${toCheck()} preschool checklists are`} waiting below.</a></Show>
      </p>
      <div class="mb-3 grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-[1fr_1fr_1fr_1fr_1.4fr]">
        <select class="input" aria-label="School year" onChange={(e) => { setPicked(null); pickYear(lookups.latest?.school_years, Number(e.currentTarget.value)) }}>
          <For each={lookups.latest?.school_years}>{(y) => <option value={y.id} selected={y.id === yearId()}>{y.name}</option>}</For>
        </select>
        <select class="input" aria-label="Grading period" onChange={(e) => setPicked(Number(e.currentTarget.value))}>
          <For each={periodList(periods())}>{(n) => <option value={n} selected={n === quarter()}>{periodName(periods(), n)}</option>}</For>
        </select>
        <select class="input" aria-label="Grade level" onChange={(e) => { setGrade(e.currentTarget.value); setSection('') }}>
          <option value="">All grade levels</option>
          <For each={grades()}>{(g) => <option selected={g === grade()}>{g}</option>}</For>
        </select>
        <select class="input" aria-label="Section" onChange={(e) => setSection(e.currentTarget.value)}>
          <option value="" selected={!section()}>All sections</option>
          <For each={sections()}>{(n) => <option selected={n === section()}>{n}</option>}</For>
        </select>
        <input class="input col-span-2 sm:col-span-2 lg:col-span-1" type="search" placeholder="Subject or teacher" aria-label="Search subject or teacher" onInput={(e) => setQ(e.currentTarget.value)} />
      </div>
      <div class="mb-3 flex flex-wrap gap-2" role="group" aria-label="Status">
        <For each={['', ...Object.keys(SHEET_STATUSES)]}>
          {(st) => (
            <button class="btn" classList={{ 'border-accent text-accent': status() === st }} aria-pressed={status() === st} onClick={() => setStatus(st)}>
              {st ? SHEET_STATUSES[st] : 'All'} <span class="tabular-nums text-muted">{st ? count(st) : filtered().length}</span>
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
      <Show when={!checklists.error && checklists.latest?.length}>
        <h2 id="checklists" class="mt-8 mb-1 scroll-mt-20 font-semibold">Nursery and Kinder checklists</h2>
        <p class="mb-3 max-w-2xl text-sm text-muted">Each adviser submits one checklist for the section. Open it to check, return or release it.</p>
        <ul class="panel divide-y divide-line">
          <For each={checklists.latest}>
            {(s) => (
              <li class="flex flex-wrap items-center justify-between gap-2 px-4 py-2">
                <span>
                  <span class="block font-medium">{s.grade_level} {s.section}</span>
                  <span class="text-sm text-muted tabular-nums">{s.adviser ?? 'No adviser'}, {s.rated} of {s.students} learners rated</span>
                </span>
                <span class="flex items-center gap-3">
                  <Badge tone={sheetTone(s.status)}>{SHEET_STATUSES[s.status]}</Badge>
                  <A class="btn" href={`/sections/${s.section_id}/checklist/${quarter()}`}>Open</A>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </>
  )
}

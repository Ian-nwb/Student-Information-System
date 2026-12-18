import { A, useParams, useSearchParams } from '@solidjs/router'
import { ChevronLeft, Download, FileUp } from 'lucide-solid'
import { createEffect, createResource, createSignal, For, Show } from 'solid-js'
import { createStore, reconcile } from 'solid-js/store'
import { createAction, Drawer, Field, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { ATTENDANCE } from '../../lib/academics'
import { readRows } from '../../lib/sheet'
import { can, me } from '../../lib/session'
import Loading from '../../components/Loading'

const STATUS_KEYS = Object.keys(ATTENDANCE)
const countRows = (n) => `${n} ${n === 1 ? 'row' : 'rows'}`

/** A file teachers fill in or copy into: the roster, one row per learner for the chosen day. */
function downloadTemplate(day) {
  const cell = (v) => (/[",\n]/.test(v ?? '') ? `"${v.replaceAll('"', '""')}"` : (v ?? ''))
  const lines = [['Student number', 'LRN', 'Name', 'Date', 'Status'], ...day.rows.map((r) => [r.student_number, r.lrn, r.name, day.day, ''])]
  // The byte order mark makes Excel read names such as Peñaflorida correctly.
  const blob = new Blob(['﻿' + lines.map((l) => l.map(cell).join(',')).join('\r\n') + '\r\n'], { type: 'text/csv' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = `attendance-${day.section.grade_level}-${day.section.name}${day.subject ? `-${day.subject}` : ''}.csv`.replaceAll(' ', '-').toLowerCase()
  a.click()
  URL.revokeObjectURL(a.href)
}

function ImportForm(props) {
  const [rows, setRows] = createSignal(null)
  const [columns, setColumns] = createStore({ student: '', date: '', status: '' })
  const [result, setResult] = createSignal(null)
  const [skipped, setSkipped] = createSignal(0)
  const { busy, error, run } = createAction()
  const header = () => rows()?.[0] ?? []
  const guess = (saved, words) => header().find((h) => h === saved) ?? header().find((h) => words.some((w) => h.toLowerCase().includes(w))) ?? ''

  async function pick(e) {
    const file = e.currentTarget.files[0]
    setResult(null)
    if (!file) return setRows(null)
    let parsed
    try {
      parsed = await readRows(file)
    } catch (err) {
      return run(() => Promise.reject(err))
    }
    if (parsed.length < 2) return setRows([]), undefined
    setRows(parsed)
    const saved = props.mapping ?? {}
    setColumns({
      student: guess(saved.student, ['student', 'lrn', 'id']),
      date: guess(saved.date, ['date', 'day']),
      status: guess(saved.status, ['status', 'remark', 'attendance']),
    })
  }

  function submit(e) {
    e.preventDefault()
    const index = Object.fromEntries(Object.entries(columns).map(([k, h]) => [k, header().indexOf(h)]))
    const body = {
      mapping: { ...columns },
      // Line 1 is the header, so data starts on line 2 as a spreadsheet shows it.
      rows: rows()
        .slice(1)
        .map((r, i) => ({ line: i + 2, student: r[index.student] ?? '', date: r[index.date] ?? '', status: r[index.status] ?? '' }))
        .filter((r) => r.status.trim() !== ''),
    }
    setSkipped(rows().length - 1 - body.rows.length)
    if (!body.rows.length) return setResult({ imported: 0, problems: [] })
    run(async () => setResult(await api(`${props.url}/import`, { method: 'POST', body }))).then((ok) => ok && props.onImported())
  }

  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm text-muted">
        Use the template, or a CSV file from a biometric or RFID device. Each row needs the learner's student number or LRN, a date such as 2026-12-11 or 12/11/2026, and a status: P, A, L or E, or the full word. A CSV or Excel (.xlsx) file works; only its first sheet is read.
      </p>
      <button type="button" class="btn" onClick={() => downloadTemplate(props.day)}><Download size={16} /> Download template</button>
      <Message tone="danger">{error()}</Message>
      <Field label="CSV or Excel file">
        <input class="input py-2" type="file" accept=".csv,text/csv,.xlsx,.xls" required onChange={pick} />
      </Field>
      <Show when={rows() && rows().length === 0}>
        <Message tone="danger">The file has no rows below the header.</Message>
      </Show>
      <Show when={rows()?.length > 1}>
        <p class="text-sm tabular-nums">{rows().length - 1} rows. Match the columns:</p>
        <For each={[['student', 'Student number or LRN'], ['date', 'Date'], ['status', 'Status']]}>
          {([k, label]) => (
            <Field label={label}>
              <select class="input" required value={columns[k]} onChange={(e) => setColumns(k, e.currentTarget.value)}>
                <option value="">Choose a column</option>
                <For each={header()}>{(h) => <option value={h}>{h}</option>}</For>
              </select>
            </Field>
          )}
        </For>
        <button class="btn btn-primary" disabled={busy()}>Import</button>
      </Show>
      <Show when={result()}>
        <Message tone={result().problems.length ? undefined : 'ok'}>
          {countRows(result().imported)} imported.{skipped() ? ` ${countRows(skipped())} with no status left out.` : ''}{result().problems.length ? ` ${countRows(result().problems.length)} not imported:` : ''}
        </Message>
        <Show when={result().problems.length}>
          <ul class="panel max-h-72 divide-y divide-line overflow-y-auto text-sm">
            <For each={result().problems}>
              {(p) => (
                <li class="px-3 py-2">
                  <span class="font-medium tabular-nums">Line {p.line}</span>
                  <span class="text-muted">{p.value ? `, "${p.value}"` : ''}: {p.reason}</span>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </form>
  )
}

/**
 * The adviser's daily attendance for a section, with what each subject teacher marked that day.
 * With `of="classes"`, the attendance of one class, taken by its subject teacher.
 */
export default function Attendance(props) {
  const params = useParams()
  const [search] = useSearchParams()
  const url = () => `/${props.of ?? 'sections'}/${params.id}/attendance`
  const [day, setDay] = createSignal(search.day ?? manila())
  const [data, { refetch }] = createResource(() => [url(), day()], ([path, d]) => api(`${path}?day=${d}`))
  const [mapping] = createResource(() => api('/attendance/mapping'))
  const [marks, setMarks] = createStore({})
  const [importing, setImporting] = createSignal(false)
  const [saved, setSaved] = createSignal(false)
  const { busy, error, run } = createAction()

  createEffect(() => data.latest && setMarks(reconcile(Object.fromEntries(data.latest.rows.map((r) => [r.enrollment_id, r.status ?? ''])))))
  const d = () => data.latest
  // The classes that took attendance that day, and a learner's marks in them other than present.
  const classes = () => [...new Map(d().class_marks.map((m) => [m.offering_id, m.subject_name]))]
  const missed = (id) => d().class_marks.filter((m) => m.enrollment_id === id && m.status !== 'present')
  const unmarked = () => d()?.rows.filter((r) => !marks[r.enrollment_id]).length ?? 0
  const mark = (id, s) => (setMarks(id, s), setSaved(false))
  const allPresent = () => d().rows.forEach((r) => marks[r.enrollment_id] || mark(r.enrollment_id, 'present'))

  function save() {
    const entries = d().rows.filter((r) => marks[r.enrollment_id]).map((r) => ({ enrollment_id: r.enrollment_id, status: marks[r.enrollment_id] }))
    run(() => api(url(), { method: 'PUT', body: { day: d().day, entries } })).then((ok) => ok && setSaved(true))
  }

  return (
    <>
      <A href={can('attendance.view') ? '/setup/sections' : '/my/classes'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> {can('attendance.view') ? 'Sections' : 'My classes'}
      </A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={d()} fallback={<Loading />}>
          <PageHeader title={`${d().subject ? `${d().subject} attendance` : 'Attendance'}, ${d().section.grade_level} ${d().section.name}`}>
            <Show when={d().can_edit}>
              <button class="btn" onClick={() => setImporting(true)}><FileUp size={16} /> Import file</button>
            </Show>
          </PageHeader>
          <p class="mb-4 text-sm text-muted">
            School year {d().section.school_year}, {d().subject ? `teacher ${d().teacher ?? 'not assigned'}` : `adviser ${d().section.adviser ?? 'not assigned'}`}
          </p>
          <div class="mb-4 flex flex-wrap items-end gap-3">
            <Field label="Date">
              <input
                class="input w-44"
                type="date"
                value={day()}
                min={d().section.starts_on}
                max={manila() < d().section.ends_on ? manila() : d().section.ends_on}
                onChange={(e) => e.currentTarget.value && setDay(e.currentTarget.value)}
              />
            </Field>
            <Show when={d().can_edit && unmarked() > 0}>
              <button class="btn" onClick={allPresent}>Mark the rest present</button>
            </Show>
          </div>
          <Show when={classes().length}>
            <p class="mb-4 text-sm">
              Attendance by subject:{' '}
              <For each={classes()}>
                {([id, name], i) => <>{i() ? ', ' : ''}<A href={`/classes/${id}/attendance?day=${d().day}`} class="underline">{name}</A></>}
              </For>
            </p>
          </Show>
          <div class="mb-4"><Message tone="danger">{error()}</Message></div>
          <Show when={d().rows.length} fallback={<p class="panel p-4 text-muted">No learners are enrolled in this section.</p>}>
            <ul class="panel divide-y divide-line">
              <For each={d().rows}>
                {(r, i) => (
                  <>
                    <Show when={i() === 0 || d().rows[i() - 1].sex !== r.sex}>
                      <li class="bg-canvas px-4 py-1 text-xs font-medium text-muted">{r.sex === 'female' ? 'Female' : 'Male'}</li>
                    </Show>
                    <li class="flex flex-wrap items-center justify-between gap-2 px-4 py-2">
                      <span class="min-w-0">
                        <span class="block truncate">{r.name}</span>
                        <span class="text-xs text-muted">
                          <span class="font-mono">{r.student_number}</span>
                          <Show when={d().section.adviser_id === me()?.id || can('grades.view')}>
                            <A href={`/report-cards/${r.enrollment_id}`} class="ml-3 underline">Report card</A>
                          </Show>
                        </span>
                        <Show when={missed(r.enrollment_id).length}>
                          <span class="block text-sm">{missed(r.enrollment_id).map((m) => `${m.subject_name}: ${ATTENDANCE[m.status]}`).join(', ')}</span>
                        </Show>
                      </span>
                      <Show when={d().can_edit} fallback={<span class="text-sm">{ATTENDANCE[marks[r.enrollment_id]] ?? 'Not recorded'}</span>}>
                        <div role="radiogroup" aria-label={`Attendance of ${r.name}`} class="flex">
                          <For each={STATUS_KEYS}>
                            {(s, j) => (
                              <button
                                role="radio"
                                aria-checked={marks[r.enrollment_id] === s}
                                class="min-h-11 min-w-11 border border-line px-2 text-sm md:min-h-8"
                                classList={{
                                  'rounded-l-md': j() === 0,
                                  'rounded-r-md': j() === STATUS_KEYS.length - 1,
                                  '-ml-px': j() > 0,
                                  'relative z-[1] border-accent bg-accent text-surface': marks[r.enrollment_id] === s,
                                  'bg-surface hover:bg-canvas': marks[r.enrollment_id] !== s,
                                }}
                                title={ATTENDANCE[s]}
                                onClick={() => mark(r.enrollment_id, s)}
                              >
                                <span class="md:hidden">{ATTENDANCE[s][0]}</span>
                                <span class="hidden md:inline">{ATTENDANCE[s]}</span>
                              </button>
                            )}
                          </For>
                        </div>
                      </Show>
                    </li>
                  </>
                )}
              </For>
            </ul>
            <Show when={d().can_edit}>
              <div class="mt-4 flex flex-wrap items-center gap-3">
                <button class="btn btn-primary" disabled={busy()} onClick={save}>Save attendance</button>
                <span class="text-sm text-muted" role="status">
                  {saved() ? 'Saved.' : unmarked() ? `${unmarked()} learners not marked.` : ''}
                </span>
              </div>
            </Show>
          </Show>
          <Drawer open={importing()} onClose={() => setImporting(false)} title="Import attendance">
            <ImportForm url={url()} day={d()} mapping={mapping.latest?.mapping} onImported={refetch} />
          </Drawer>
        </Show>
      </Show>
    </>
  )
}

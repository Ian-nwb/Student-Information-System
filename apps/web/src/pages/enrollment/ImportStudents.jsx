import { A } from '@solidjs/router'
import { ChevronLeft, Download } from 'lucide-solid'
import { createMemo, createResource, createSignal, For, Show } from 'solid-js'
import Loading from '../../components/Loading'
import { createAction, Field, Message, PageHeader } from '../../components/ui'
import { parseCsv } from '../../lib/academics'
import { api } from '../../lib/api'
import { download } from '../../lib/csv'
import { school } from '../../lib/session'

/** Field, heading in the template, other headings that mean the same, and whether it can be left out. */
const COLUMNS = [
  ['student_number', 'Student number', ['student no', 'id number'], true],
  ['lrn', 'LRN', ['learner reference number'], true],
  ['last_name', 'Last name', ['surname', 'family name']],
  ['first_name', 'First name', ['given name']],
  ['middle_name', 'Middle name', [], true],
  ['suffix', 'Suffix', ['name extension'], true],
  ['sex', 'Sex', ['gender']],
  ['birthdate', 'Birthdate', ['date of birth', 'birthday']],
  ['address', 'Address', ['home address']],
  ['student_email', 'Student email', [], true],
  ['grade_level', 'Grade level', ['grade', 'year level']],
  ['section', 'Section', []],
  ['guardian_name', 'Guardian name', ['parent name', 'parent or guardian']],
  ['guardian_relationship', 'Relationship', ['relation']],
  ['guardian_email', 'Guardian email', ['parent email']],
  ['guardian_phone', 'Guardian mobile', ['parent mobile', 'contact number', 'mobile number']],
  ['paid', 'Paid so far', ['amount paid', 'total paid']],
]
const plain = (text) => text.toLowerCase().replace(/[^a-z]+/g, ' ').trim()

/** Saves the empty file with one example line, which the import recognizes and leaves out. */
const EXAMPLE = ['', '136540000001', 'Example', 'Maria', 'Santos', '', 'Female', '2014-03-25', '12 Mabini St., Marikina City', '', 'Grade 7', 'Rizal', 'Lorna Example', 'Mother', 'lorna@example.com', '0917 123 4567', '12500']
const template = () => download('students-to-import', [COLUMNS.map((c) => c[1]), EXAMPLE].map((r) => r.map((v) => (v.includes(',') ? `"${v}"` : v)).join(',')).join('\r\n'))

/** "2, 5 to 9, 14" */
function ranges(lines) {
  const out = []
  for (const n of lines) {
    const last = out.at(-1)
    if (last && n === last[1] + 1) last[1] = n
    else out.push([n, n])
  }
  return out.map(([a, b]) => (a === b ? a : b === a + 1 ? `${a}, ${b}` : `${a} to ${b}`)).join(', ')
}

/** Registrar: brings in the students a school already has, with their sections and balances. */
export default function ImportStudents() {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [year, setYear] = createSignal(null)
  const yearId = () => year() ?? (lookups.latest?.school_years.find((y) => y.is_current) ?? lookups.latest?.school_years[0])?.id
  const [rows, setRows] = createSignal(null)
  const [checked, setChecked] = createSignal(null)
  const [fileError, setFileError] = createSignal('')
  const { busy, error, run } = createAction()

  // The same problem on many lines reads better once, with the lines it is on.
  const problems = createMemo(() => {
    const by = new Map()
    for (const p of checked()?.problems ?? []) by.set(p.reason, [...(by.get(p.reason) ?? []), p.line])
    return [...by].sort((a, b) => b[1].length - a[1].length)
  })
  const badLines = () => new Set((checked()?.problems ?? []).map((p) => p.line)).size
  const send = (body) => run(async () => setChecked(await api('/enrollments/import', { method: 'POST', body: { school_year_id: yearId(), rows: rows(), ...body } })))

  async function read(input) {
    setChecked(null)
    setFileError('')
    setRows(null)
    const file = input.files[0]
    if (!file) return
    if (/\.xlsx?$/i.test(file.name)) return setFileError('This is an Excel file. Open it, choose Save As, pick CSV UTF-8, and choose that file here.')
    const [head = [], ...lines] = parseCsv((await file.text()).replace(/^﻿/, ''))
    const heads = head.map(plain)
    const at = COLUMNS.map(([, label, others]) => heads.findIndex((h) => [label, ...others].some((name) => plain(name) === h)))
    const missing = COLUMNS.filter(([, , , optional], i) => at[i] < 0 && !optional).map((c) => c[1])
    if (missing.length) return setFileError(`These columns are missing: ${missing.join(', ')}. Use the headings of the template.`)
    const found = lines
      .map((line, i) => ({ line: i + 2, ...Object.fromEntries(COLUMNS.map(([key], c) => [key, (at[c] < 0 ? '' : line[at[c]] ?? '').trim()])) }))
      .filter((r) => r.guardian_email !== 'lorna@example.com' || r.last_name !== 'Example')
    if (!found.length) return setFileError('The file has no students below the headings.')
    setRows(found)
    await send({ save: false })
  }

  function save(e) {
    e.preventDefault()
    send({ save: true, consent: new FormData(e.currentTarget).get('consent') === 'on' })
  }

  return (
    <div class="max-w-3xl">
      <A href="/enrollment" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Enrollment</A>
      <PageHeader title="Import existing students" />
      <p class="mb-4 text-muted">
        For students who are already enrolled in the school but not yet in this system. New students and transferees use the application form.
      </p>
      <Show when={!lookups.error} fallback={<p class="panel p-4 text-danger" role="alert">{lookups.error.message}</p>}>
        <Show when={lookups.latest} fallback={<Loading />}>
          <section class="panel mb-4 p-4">
            <h2 class="mb-2 font-semibold">1. Prepare the file</h2>
            <p class="mb-3">Set up the sections and fees of the school year first. Then fill in one line for each student and save it as CSV.</p>
            <ul class="mb-4 list-disc space-y-1 pl-5 text-sm">
              <li><span class="font-medium">Section</span> is the name only, such as Rizal, and has to exist in the school year.</li>
              <li><span class="font-medium">Student number</span> can stay blank. The system then gives one.</li>
              <li><span class="font-medium">Paid so far</span> is everything the family has paid for this school year. Write 0 if nothing.</li>
              <li><span class="font-medium">Guardian email</span> becomes the parent's account. Use the same one for brothers and sisters.</li>
              <li>In a spreadsheet, format the LRN column as text so its digits are kept.</li>
            </ul>
            <button class="btn" onClick={template}><Download size={16} /> Download the template</button>
            <h3 class="mt-5 mb-2 text-sm font-semibold">Good to know</h3>
            <ul class="list-disc space-y-1 pl-5 text-sm">
              <li>No sign-in emails are sent. Families get their first password link from the sign-in page.</li>
              <li>Payment reminders do go out to these families, as to everyone else.</li>
              <li>Every student needs a guardian email, because it becomes the parent's account.</li>
              <li>Grades and attendance from before are not imported.</li>
              <li>Lines with problems are left out. Correct them and import the same file again; nobody is added twice.</li>
            </ul>
          </section>

          <section class="panel mb-4 space-y-4 p-4">
            <h2 class="font-semibold">2. Check it</h2>
            <div class="grid gap-4 sm:grid-cols-2">
              <Field label="School year">
                <select class="input" disabled={!!checked()?.saved} onChange={(e) => { setYear(Number(e.currentTarget.value)); if (rows()) send({ save: false }) }}>
                  <For each={lookups.latest.school_years}>{(y) => <option value={y.id} selected={y.id === yearId()}>{y.name}</option>}</For>
                </select>
              </Field>
              <Field label="CSV file">
                <input class="input" type="file" accept=".csv,text/csv,.xlsx,.xls" disabled={busy()} onClick={(e) => (e.currentTarget.value = '')} onChange={(e) => read(e.currentTarget)} />
              </Field>
            </div>
            <Message tone="danger">{fileError() || error()}</Message>
            <Show when={busy()}><Loading small /></Show>
            <Show when={checked() && !busy()}>
              <Show when={!checked().saved}>
                <p class="text-lg font-semibold" classList={{ 'text-ok': !badLines(), 'text-warn': !!badLines() }}>
                  {checked().ready} of {rows().length} {rows().length === 1 ? 'student is' : 'students are'} ready{badLines() ? `, ${badLines()} to correct` : ''}.
                </p>
              </Show>
              <Show when={problems().length && !checked().saved}>
                <ul class="divide-y divide-line rounded-md border border-line text-sm">
                  <For each={problems()}>
                    {([reason, lines]) => (
                      <li class="px-3 py-2">
                        <span class="block font-medium">{reason}</span>
                        <span class="text-muted tabular-nums">{lines.length === 1 ? 'Line' : 'Lines'} {ranges(lines)}</span>
                      </li>
                    )}
                  </For>
                </ul>
                <p class="text-sm text-muted">Correct these in the file, save it, and choose it again. Nothing has been imported yet.</p>
              </Show>
            </Show>
          </section>

          <Show when={checked()?.ready > 0 && !busy()}>
            <section class="panel p-4">
              <Show
                when={!checked().saved}
                fallback={
                  <div class="space-y-3">
                    <h2 class="font-semibold">{checked().ready} students imported</h2>
                    <p>They are enrolled in their sections, with their fees and what was already paid.</p>
                    <Show when={badLines()}><Message>{badLines()} lines were left out. Correct them and import the file again; those already in are not added twice.</Message></Show>
                    <p>
                      {school().can_email
                        ? 'No emails were sent. Tell families to open the sign-in page, choose "First time here, or forgot your password?", and enter the guardian email or the student number. A link to set a password is sent to them.'
                        : 'Email is not set up, so each family needs a set-password link. An administrator makes it under Users, with Reset password.'}
                    </p>
                    <A href="/enrollment" class="btn btn-primary">See the students</A>
                  </div>
                }
              >
                <form class="space-y-4" onSubmit={save}>
                  <h2 class="font-semibold">3. Import</h2>
                  <ul class="grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
                    <For each={checked().sections}>{([name, n]) => <li class="flex justify-between border-b border-line py-1"><span>{name}</span><span class="tabular-nums">{n}</span></li>}</For>
                  </ul>
                  <label class="flex gap-3 text-sm">
                    <input type="checkbox" name="consent" required class="mt-0.5 size-4 shrink-0 accent-[var(--color-accent)]" />
                    <span>The school has each family's consent to keep these records, in line with the Data Privacy Act of 2012.</span>
                  </label>
                  <button class="btn btn-primary">Import {checked().ready} {checked().ready === 1 ? 'student' : 'students'}</button>
                  <Show when={badLines()}><p class="text-sm text-muted">The {badLines()} {badLines() === 1 ? 'line' : 'lines'} to correct will be left out.</p></Show>
                </form>
              </Show>
            </section>
          </Show>
        </Show>
      </Show>
    </div>
  )
}

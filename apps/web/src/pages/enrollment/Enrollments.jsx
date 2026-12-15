import { A } from '@solidjs/router'
import { FileUp, Settings2 } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, formatDate, Message, PageHeader, Pager, when } from '../../components/ui'
import { api } from '../../lib/api'
import { DOCUMENT_MODES, KINDS, STATUSES, statusTone } from '../../lib/enrollment'
import { pickYear, yearIn } from '../../lib/year'
import { can } from '../../lib/session'

function PeriodForm(props) {
  const p = props.period
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const body = { opens_on: f.opens_on || null, closes_on: f.closes_on || null, document_mode: f.document_mode }
    run(() => api(`/enrollment/periods/${p.id}`, { method: 'PUT', body })).then((ok) => ok && props.onSaved())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm text-muted">
        The public application form is open between these dates. Students still Registered without a downpayment after the
        closing date are dropped and their slot is released.
      </p>
      <Message tone="danger">{error()}</Message>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Opens on"><input class="input" type="date" name="opens_on" value={p.enrollment_opens_on ?? ''} /></Field>
        <Field label="Closes on"><input class="input" type="date" name="closes_on" value={p.enrollment_closes_on ?? ''} /></Field>
      </div>
      <fieldset>
        <legend class="mb-1 text-sm font-medium">Document submission</legend>
        <div class="space-y-2">
          <For each={Object.entries(DOCUMENT_MODES)}>
            {([value, label]) => (
              <label class="flex min-h-11 items-center gap-3 rounded-md border border-line px-3 text-sm md:min-h-9">
                <input type="radio" name="document_mode" value={value} checked={p.document_mode === value} class="accent-[var(--color-accent)]" />
                {label}
              </label>
            )}
          </For>
        </div>
      </fieldset>
      <button class="btn btn-primary" disabled={busy()}>Save period</button>
    </form>
  )
}

export default function Enrollments() {
  const [periods, { refetch: refetchPeriods }] = createResource(() => api('/enrollment/periods'))
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [filter, setFilter] = createSignal({ status: '', grade: '', q: '', sort: '', page: 1 })
  const year = () => {
    const all = periods.latest ?? []
    return yearIn(all, () => all.find((p) => p.is_open) ?? all.find((p) => p.is_current) ?? all[0])
  }
  const load = (f) => api(`/enrollments?school_year_id=${f.year}&status=${f.status}&q=${encodeURIComponent(f.q)}&sort=${f.sort}&page=${f.page}${f.grade === '' ? '' : `&grade_level_id=${f.grade}`}`)
  const query = () => year() && { ...filter(), year: year().id }
  const [list, { refetch }] = createResource(query, load)
  const [editing, setEditing] = createSignal(false)
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }

  const periodText = () => {
    const p = year()
    if (!p?.enrollment_opens_on) return 'No enrollment period set.'
    const range = `${formatDate(p.enrollment_opens_on)} to ${formatDate(p.enrollment_closes_on)}`
    return `${p.is_open ? 'Open' : 'Closed'}, ${range}. ${DOCUMENT_MODES[p.document_mode]}.`
  }

  return (
    <>
      <PageHeader title="Enrollment">
        <Show when={can('enrollment.manage') && year()}>
          <A href="/enrollment/import" class="btn"><FileUp size={16} /> Import students</A>
          <button class="btn" onClick={() => setEditing(true)}><Settings2 size={16} /> Enrollment period</button>
        </Show>
      </PageHeader>
      <Show
        when={!periods.latest || periods.latest.length}
        fallback={<p class="panel p-4">Create a school year first. <A href="/setup/school-years" class="underline">Go to school years</A></p>}
      >
        <Show when={year()}>
          <p class="mb-3 text-sm text-muted">{year().name}: {periodText()}</p>
        </Show>
        <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          <select class="input" aria-label="School year" onChange={(e) => { pickYear(periods.latest, Number(e.currentTarget.value)); set({}) }}>
            <For each={periods.latest}>{(p) => <option value={p.id} selected={p.id === year()?.id}>{p.name}</option>}</For>
          </select>
          <select class="input" aria-label="Status" onChange={(e) => set({ status: e.currentTarget.value })}>
            <option value="">All statuses</option>
            <For each={Object.entries(STATUSES)}>{([v, l]) => <option value={v}>{l}</option>}</For>
          </select>
          <select class="input" aria-label="Grade level" onChange={(e) => set({ grade: e.currentTarget.value })}>
            <option value="">All grade levels</option>
            <For each={lookups.latest?.grade_levels}>{(g) => <option value={g.id}>{g.name}</option>}</For>
          </select>
          <input class="input" type="search" placeholder="Name, LRN or student number" aria-label="Search applications" onInput={(e) => search(e.currentTarget.value)} />
        </div>
        <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty="No applications match.">
          {(rows) => (
            <>
              <DataTable
                csv="enrollment"
                load={(page) => load({ ...query(), page })}
                sort={filter().sort}
                onSort={(sort) => set({ sort })}
                rows={rows()}
                columns={[
                  { label: 'Ref.', sort: 'ref', cell: (r) => <span class="font-mono tabular-nums">APP-{String(r.id).padStart(6, '0')}</span> },
                  { label: 'Student', sort: 'student', cell: (r) => <A href={`/enrollment/${r.id}`} class="font-medium underline-offset-2 hover:underline">{r.student_name}</A> },
                  { label: 'Grade', sort: 'grade', cell: (r) => `${r.grade_level}${r.strand ? ` ${r.strand}` : ''}` },
                  { label: 'Type', sort: 'type', cell: (r) => KINDS[r.kind] },
                  { label: 'Section', sort: 'section', cell: (r) => r.section ?? <span class="text-muted">None</span> },
                  { label: 'Status', sort: 'status', cell: (r) => <Badge tone={statusTone(r.status)}>{STATUSES[r.status]}</Badge> },
                  { label: 'Submitted', sort: 'submitted', cell: (r) => <span class="tabular-nums">{when(r.submitted_at)}</span> },
                ]}
                mobile={(r) => (
                  <A href={`/enrollment/${r.id}`} class="block">
                    <span class="flex items-start justify-between gap-3">
                      <span class="font-medium">{r.student_name}</span>
                      <Badge tone={statusTone(r.status)}>{STATUSES[r.status]}</Badge>
                    </span>
                    <span class="block text-sm text-muted">{r.grade_level}{r.strand ? ` ${r.strand}` : ''}, {KINDS[r.kind]}{r.section ? `, ${r.section}` : ''}</span>
                  </A>
                )}
              />
              <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
            </>
          )}
        </Async>
      </Show>
      <Drawer open={editing()} onClose={() => setEditing(false)} title={`Enrollment period, ${year()?.name ?? ''}`}>
        <PeriodForm period={year()} onSaved={() => { refetchPeriods(); setEditing(false) }} />
      </Drawer>
    </>
  )
}

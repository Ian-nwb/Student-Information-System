import { A } from '@solidjs/router'
import { createResource, createSignal, For } from 'solid-js'
import { Async, Badge, DataTable, PageHeader, Pager, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { pickYear, yearIn } from '../../lib/year'
import { STATUSES, statusTone } from '../../lib/enrollment'

export default function Statements() {
  // Every billing role can read enrollment periods; school setup is not theirs.
  const [years] = createResource(() => api('/enrollment/periods'))
  const [filter, setFilter] = createSignal({ q: '', unpaid: false, sort: '', page: 1 })
  const year = () => yearIn(years.latest)
  const load = (f) => api(`/billing/statements?school_year_id=${f.year}&q=${encodeURIComponent(f.q)}&unpaid=${f.unpaid}&sort=${f.sort}&page=${f.page}`)
  const query = () => year() && { ...filter(), year: year().id }
  const [list, { refetch }] = createResource(query, load)
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }
  const balance = (r) => r.total_centavos - r.paid_centavos

  return (
    <>
      <PageHeader title="Statements of account" />
      <div class="mb-3 grid gap-2 sm:grid-cols-3">
        <select class="input" aria-label="School year" onChange={(e) => { pickYear(years.latest, Number(e.currentTarget.value)); set({}) }}>
          <For each={years.latest}>{(y) => <option value={y.id} selected={y.id === year()?.id}>{y.name}</option>}</For>
        </select>
        <input class="input" type="search" placeholder="Name, student number or LRN" aria-label="Search statements" onInput={(e) => search(e.currentTarget.value)} />
        <label class="flex min-h-11 items-center gap-2 text-sm md:min-h-9">
          <input type="checkbox" class="size-4 accent-[var(--color-accent)]" onChange={(e) => set({ unpaid: e.currentTarget.checked })} />
          With a balance only
        </label>
      </div>
      <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty="No registered or enrolled students match.">
        {(rows) => (
          <>
            <DataTable
              csv="statements"
              load={(page) => load({ ...query(), page })}
              sort={filter().sort}
              onSort={(sort) => set({ sort })}
              rows={rows()}
              columns={[
                { label: 'Student', sort: 'student', cell: (r) => <A href={`/statements/${r.enrollment_id}`} class="font-medium underline-offset-2 hover:underline">{r.student_name}</A> },
                { label: 'Student no.', sort: 'number', cell: (r) => <span class="font-mono tabular-nums">{r.student_number}</span> },
                { label: 'Grade and section', sort: 'grade', cell: (r) => `${r.grade_level}${r.section ? `, ${r.section}` : ''}` },
                { label: 'Status', sort: 'status', cell: (r) => <Badge tone={statusTone(r.status)}>{STATUSES[r.status]}</Badge> },
                { label: 'Total', sort: 'total', cell: (r) => <span class="tabular-nums">{peso(r.total_centavos)}</span> },
                { label: 'Paid', sort: 'paid', cell: (r) => <span class="tabular-nums">{peso(r.paid_centavos)}</span> },
                {
                  label: 'Balance',
                  sort: 'balance',
                  csv: (r) => peso(balance(r)),
                  cell: (r) => (
                    <span class="tabular-nums" classList={{ 'font-medium': balance(r) > 0 }}>
                      {peso(balance(r))}
                      {r.pending_centavos ? <span class="block text-xs text-muted">{peso(r.pending_centavos)} to verify</span> : ''}
                    </span>
                  ),
                },
              ]}
              mobile={(r) => (
                <A href={`/statements/${r.enrollment_id}`} class="block">
                  <span class="flex items-start justify-between gap-3">
                    <span class="font-medium">{r.student_name}</span>
                    <span class="tabular-nums">{peso(balance(r))}</span>
                  </span>
                  <span class="flex items-center justify-between gap-3 text-sm text-muted">
                    <span>{r.grade_level}{r.section ? `, ${r.section}` : ''}</span>
                    <Badge tone={statusTone(r.status)}>{STATUSES[r.status]}</Badge>
                  </span>
                </A>
              )}
            />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
    </>
  )
}

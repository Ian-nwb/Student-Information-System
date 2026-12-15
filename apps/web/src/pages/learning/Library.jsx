import { useNavigate } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, DataTable, Drawer, PageHeader, Pager } from '../../components/ui'
import { api } from '../../lib/api'
import { offeredStrands } from '../../lib/enrollment'
import { LIBRARY_STATUSES, libraryTone } from '../../lib/learning'
import { can } from '../../lib/session'
import EntryForm from './EntryForm'

const status = (e) => <Badge tone={libraryTone(e.status)}>{LIBRARY_STATUSES[e.status]}</Badge>

function Entries(props) {
  const navigate = useNavigate()
  return (
    <DataTable
      csv="e-library"
      load={props.load}
      sort={props.sort}
      onSort={props.onSort}
      rows={props.rows}
      onSelect={(e) => navigate(`/library/${e.id}`)}
      selectLabel="Open"
      columns={[
        { label: 'Title', sort: 'title', cell: (e) => <><span class="font-medium">{e.title}</span><span class="block text-muted">{e.authors}</span></> },
        { label: 'Strand', sort: 'strand', cell: (e) => e.strand },
        { label: 'School year', sort: 'school_year', cell: (e) => <span class="whitespace-nowrap">{e.school_year}</span> },
        ...(props.status ? [{ label: 'Status', sort: 'status', cell: status }] : []),
      ]}
      mobile={(e) => (
        <>
          <span class="block font-medium">{e.title}</span>
          <span class="block text-sm text-muted">{e.authors}</span>
          <span class="mt-1 flex items-center justify-between gap-2 text-sm text-muted"><span>{e.strand}, {e.school_year}</span>{props.status && status(e)}</span>
        </>
      )}
    />
  )
}

export default function Library() {
  const manages = can('library.manage')
  const [filter, setFilter] = createSignal({ q: '', strand: '', school_year: '', status: '', sort: '', page: 1 })
  const load = (f) => api(`/library?${new URLSearchParams(f)}`)
  const [list, { refetch }] = createResource(filter, load)
  const [mine, { refetch: refetchMine }] = createResource(() => can('library.submit'), () => api('/library/mine'))
  const [adding, setAdding] = createSignal(false)
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }
  return (
    <>
      <PageHeader title="E-library">
        <Show when={can('library.submit')}><button class="btn btn-primary" onClick={() => setAdding(true)}>Submit research</button></Show>
      </PageHeader>
      <Show when={!mine.error && mine.latest?.length}>
        <h2 class="mb-2 text-sm font-medium text-muted">Submitted by you</h2>
        <div class="mb-6"><Entries rows={mine.latest} status /></div>
        <h2 class="mb-2 text-sm font-medium text-muted">Published research</h2>
      </Show>
      <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
        <input class="input" type="search" placeholder="Title, author or keyword" aria-label="Search the e-library" onInput={(e) => search(e.currentTarget.value)} />
        <select class="input" aria-label="Strand" onChange={(e) => set({ strand: e.currentTarget.value })}><option value="">All strands</option><For each={offeredStrands()}>{(s) => <option>{s}</option>}</For></select>
        <select class="input" aria-label="School year" onChange={(e) => set({ school_year: e.currentTarget.value })}><option value="">All school years</option><For each={list.latest?.years}>{(y) => <option selected={y === filter().school_year}>{y}</option>}</For></select>
        <Show when={manages}>
          <select class="input" aria-label="Status" onChange={(e) => set({ status: e.currentTarget.value })}><option value="">All statuses</option><For each={Object.entries(LIBRARY_STATUSES)}>{([v, l]) => <option value={v}>{l}</option>}</For></select>
        </Show>
      </div>
      <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty="No research matches.">
        {(rows) => (
          <>
            <Entries rows={rows()} load={(page) => load({ ...filter(), page })} sort={filter().sort} onSort={(sort) => set({ sort })} status={manages} />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
      <Drawer open={adding()} onClose={() => setAdding(false)} title="Submit research"><EntryForm onDone={() => { setAdding(false); refetchMine() }} /></Drawer>
    </>
  )
}

import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, PageHeader, Pager } from '../../components/ui'
import { api } from '../../lib/api'
import { DEPARTMENTS, myDepartments, TICKET_STATUSES } from '../../lib/tickets'
import TicketTable from './TicketTable'

/** The tickets of the departments the user works for, most urgent first. */
export default function Queue() {
  const both = myDepartments().length > 1
  const [filter, setFilter] = createSignal({ department: '', status: 'active', q: '', sort: '', page: 1 })
  const load = (f) => api(`/tickets?${new URLSearchParams(f)}`)
  const [list, { refetch }] = createResource(filter, load)
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }
  return (
    <>
      <PageHeader title={both ? 'Ticket queue' : `${DEPARTMENTS[myDepartments()[0]]} tickets`} />
      <div class="mb-3 grid gap-2 sm:grid-cols-3">
        <select class="input" aria-label="Status" onChange={(e) => set({ status: e.currentTarget.value })}>
          <option value="active">Not closed</option>
          <For each={Object.entries(TICKET_STATUSES)}>{([v, l]) => <option value={v}>{l}</option>}</For>
          <option value="">All tickets</option>
        </select>
        <Show when={both}>
          <select class="input" aria-label="Department" onChange={(e) => set({ department: e.currentTarget.value })}><option value="">Both departments</option><For each={Object.entries(DEPARTMENTS)}>{([v, l]) => <option value={v}>{l}</option>}</For></select>
        </Show>
        <input class="input" type="search" placeholder="Location, category, text or name" aria-label="Search tickets" onInput={(e) => search(e.currentTarget.value)} />
      </div>
      <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty="No tickets here.">
        {(rows) => (
          <>
            <TicketTable rows={rows()} load={(page) => load({ ...filter(), page })} sort={filter().sort} onSort={(sort) => set({ sort })} department={both} queue />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
    </>
  )
}

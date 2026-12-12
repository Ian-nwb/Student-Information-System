import { createResource, createSignal } from 'solid-js'
import { Async, DataTable, PageHeader, Pager, when } from '../components/ui'
import { api } from '../lib/api'

export default function AuditLog() {
  const load = (p) => api(`/audit-logs?page=${p}`)
  const [page, setPage] = createSignal(1)
  const [log, { refetch }] = createResource(page, load)
  return (
    <>
      <PageHeader title="Audit log" />
      <Async resource={log} refetch={refetch} rows={(d) => d.rows} empty="Nothing has been recorded yet.">
        {(rows) => (
          <>
            <DataTable
              csv="audit-log"
              load={load}
              rows={rows()}
              columns={[
                { label: 'When', cell: (r) => <span class="whitespace-nowrap">{when(r.created_at)}</span> },
                { label: 'Who', cell: (r) => r.actor ?? 'Deleted user' },
                { label: 'Action', cell: (r) => <span class="font-mono">{r.action}</span> },
                { label: 'Detail', cell: (r) => <span class="break-all">{r.detail}</span> },
              ]}
              mobile={(r) => (
                <>
                  <span class="block font-mono text-sm">{r.action}</span>
                  <span class="block text-sm break-all">{r.detail}</span>
                  <span class="block text-xs text-muted">{r.actor ?? 'Deleted user'}, {when(r.created_at)}</span>
                </>
              )}
            />
            <Pager page={page()} total={log.latest.total} size={log.latest.page_size} onPage={setPage} />
          </>
        )}
      </Async>
    </>
  )
}

import { useNavigate } from '@solidjs/router'
import { createResource, createSignal } from 'solid-js'
import { Async, Badge, DataTable, Drawer, formatDate, manila, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { partName } from '../../lib/academics'
import { school } from '../../lib/session'
import FormEditor from './FormEditor'

export const dates = (f) => `${formatDate(f.opens_on)} to ${formatDate(f.closes_on)}`
export const state = (f) => (f.opens_on > manila() ? <Badge>Not open yet</Badge> : f.closes_on < manila() ? <Badge>Closed</Badge> : <Badge tone="ok">Open</Badge>)

/** Admin: faculty evaluations, newest first. */
export default function Evaluations() {
  const navigate = useNavigate()
  const [forms, { refetch }] = createResource(() => api('/evaluations'))
  const [adding, setAdding] = createSignal(false)
  return (
    <>
      <PageHeader title="Faculty evaluation"><button class="btn btn-primary" onClick={() => setAdding(true)}>New evaluation</button></PageHeader>
      <Async resource={forms} refetch={refetch} empty="No evaluations yet.">
        {(rows) => (
          <DataTable
            csv="evaluations"
            rows={rows()}
            onSelect={(f) => navigate(`/evaluations/${f.id}`)}
            selectLabel="Open"
            columns={[
              { label: 'Evaluation', cell: (f) => <span class="font-medium">{f.title}</span> },
              { label: 'Covers', cell: (f) => `${f.school_year}, ${f.semester ? partName(school().periods, f.semester).toLowerCase() : 'whole year'}` },
              { label: 'Dates', cell: dates },
              { label: 'Answers', cell: (f) => f.responses },
              { label: 'Status', cell: state },
            ]}
            mobile={(f) => (
              <>
                <span class="flex items-start justify-between gap-3"><span class="font-medium">{f.title}</span>{state(f)}</span>
                <span class="block text-sm text-muted">{dates(f)}, {f.responses} answers</span>
              </>
            )}
          />
        )}
      </Async>
      <Drawer open={adding()} onClose={() => setAdding(false)} title="New evaluation"><FormEditor previous={forms.latest?.[0]} onDone={() => { setAdding(false); refetch() }} /></Drawer>
    </>
  )
}

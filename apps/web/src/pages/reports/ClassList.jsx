import { useParams } from '@solidjs/router'
import { createResource } from 'solid-js'
import { Async, DataTable } from '../../components/ui'
import { api } from '../../lib/api'
import { STATUSES } from '../../lib/enrollment'
import Report from './Report'

/** A section's students, to print or save. */
export default function ClassList() {
  const params = useParams()
  const [data, { refetch }] = createResource(async () => {
    const [section, rows] = await Promise.all([api(`/setup/sections/${params.id}`), api(`/sections/${params.id}/students`)])
    return { section, rows: rows.map((r, i) => ({ ...r, no: i + 1 })) }
  })
  const s = () => (data.error ? null : data.latest?.section)
  const title = () => (s() ? `Class list, ${s().grade_level} ${s().name}${s().strand ? ` (${s().strand})` : ''}` : 'Class list')
  return (
    <Report title={title()} covers={`Adviser ${s()?.adviser ?? 'not assigned'}. ${data.error ? 0 : data.latest?.rows.length ?? 0} students`}>
      <Async resource={data} refetch={refetch} rows={(d) => d.rows} empty="No students registered in this section yet.">
        {(rows) => (
          <DataTable
            csv="class-list"
            rows={rows()}
            columns={[
              { label: 'No.', cell: (r) => r.no },
              { label: 'Name', cell: (r) => <span class="font-medium">{r.name}</span> },
              { label: 'Sex', cell: (r) => (r.sex === 'male' ? 'Male' : 'Female') },
              { label: 'Student no.', cell: (r) => <span class="font-mono">{r.student_number}</span> },
              { label: 'LRN', csv: (r) => r.lrn && `LRN ${r.lrn}`, cell: (r) => <span class="font-mono">{r.lrn}</span> },
              { label: 'Status', cell: (r) => STATUSES[r.status] },
            ]}
            mobile={(r) => <><span class="font-medium">{r.no}. {r.name}</span><span class="block font-mono text-xs text-muted">{r.student_number}{r.lrn ? `, LRN ${r.lrn}` : ''}</span></>}
          />
        )}
      </Async>
    </Report>
  )
}

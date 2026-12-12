import { createResource, createSignal, For } from 'solid-js'
import { Async, DataTable } from '../../components/ui'
import { api } from '../../lib/api'
import Report, { Figures } from './Report'

const sum = (rows, key) => rows.reduce((n, r) => n + r[key], 0)

export default function EnrollmentSummary() {
  const [years] = createResource(() => api('/enrollment/periods'))
  const [picked, setPicked] = createSignal(null)
  const year = () => years.latest?.find((y) => (picked() ? y.id === picked() : y.is_current)) ?? years.latest?.[0]
  const [rows, { refetch }] = createResource(() => year()?.id, (id) => api(`/reports/enrollment?school_year_id=${id}`))
  const name = (r) => `${r.grade_level}${r.strand ? ` ${r.strand}` : ''}`
  return (
    <Report
      title="Enrollment summary"
      covers={`School year ${year()?.name ?? ''}`}
      filters={
        <select class="input max-w-xs" aria-label="School year" onChange={(e) => setPicked(Number(e.currentTarget.value))}>
          <For each={years.latest}>{(y) => <option value={y.id} selected={y.id === year()?.id}>{y.name}</option>}</For>
        </select>
      }
    >
      <Async resource={years.error ? years : rows} refetch={refetch} empty="No sections or applications in this school year.">
        {(list) => (
          <>
            <Figures items={[
              ['Enrolled', sum(list(), 'enrolled'), `${sum(list(), 'male')} male, ${sum(list(), 'female')} female`],
              ['Seats', sum(list(), 'capacity'), `${sum(list(), 'sections')} sections`],
              ['To be paid', sum(list(), 'registered'), 'Registered, no downpayment yet'],
              ['To review', sum(list(), 'applied'), 'Applications'],
            ]} />
            <DataTable
              csv="enrollment-summary"
              rows={list()}
              columns={[
                { label: 'Grade level', cell: (r) => <span class="font-medium whitespace-nowrap">{name(r)}</span> },
                { label: 'Sections', cell: (r) => r.sections },
                { label: 'Seats', cell: (r) => r.capacity },
                { label: 'Enrolled', cell: (r) => <span class="font-medium">{r.enrolled}</span> },
                { label: 'Male', cell: (r) => r.male },
                { label: 'Female', cell: (r) => r.female },
                { label: 'Registered', cell: (r) => r.registered },
                { label: 'To review', cell: (r) => r.applied },
                { label: 'Dropped', cell: (r) => r.dropped },
              ]}
              mobile={(r) => (
                <>
                  <span class="flex justify-between gap-3"><span class="font-medium">{name(r)}</span><span class="tabular-nums">{r.enrolled} of {r.capacity}</span></span>
                  <span class="block text-sm text-muted">{r.male} male, {r.female} female, {r.registered} registered, {r.applied} to review, {r.dropped} dropped</span>
                </>
              )}
            />
          </>
        )}
      </Async>
    </Report>
  )
}

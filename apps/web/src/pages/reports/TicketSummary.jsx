import { createResource } from 'solid-js'
import { Async, DataTable } from '../../components/ui'
import { api } from '../../lib/api'
import { DEPARTMENTS } from '../../lib/tickets'
import Report, { createPeriod, Figures, PeriodForm, periodText } from './Report'

const time = (hours) => (hours == null ? '' : hours < 48 ? `${Math.max(1, Math.round(hours))} hr` : `${Math.round(hours / 24)} days`)

export default function TicketSummary() {
  const [period, setPeriod] = createPeriod()
  const [rows, { refetch }] = createResource(period, (p) => api(`/reports/tickets?from=${p.from}&to=${p.to}`))
  const sum = (list, key) => list.reduce((n, r) => n + r[key], 0)
  const average = (list) => {
    const resolved = sum(list, 'resolved')
    return resolved ? list.reduce((n, r) => n + (r.hours ?? 0) * r.resolved, 0) / resolved : null
  }
  return (
    <Report title="Ticket summary" covers={`Tickets filed ${periodText(period())}`} filters={<PeriodForm period={period()} onChange={setPeriod} />}>
      <Async resource={rows} refetch={refetch} empty="No tickets were filed in this period.">
        {(list) => (
          <>
            <Figures items={[
              ['Filed', sum(list(), 'filed')],
              ['Resolved', sum(list(), 'resolved')],
              ['Not resolved yet', sum(list(), 'unresolved')],
              ['Average time to resolve', time(average(list())) || 'None yet'],
            ]} />
            <DataTable
              csv="ticket-summary"
              rows={list()}
              columns={[
                { label: 'Department', cell: (r) => DEPARTMENTS[r.department] },
                { label: 'Category', cell: (r) => <span class="font-medium">{r.category}</span> },
                { label: 'Filed', cell: (r) => r.filed },
                { label: 'Resolved', cell: (r) => r.resolved },
                { label: 'Not resolved yet', cell: (r) => r.unresolved },
                { label: 'Average time to resolve', cell: (r) => time(r.hours) },
              ]}
              mobile={(r) => (
                <>
                  <span class="flex justify-between gap-3"><span class="font-medium">{r.category}</span><span class="tabular-nums">{r.filed} filed</span></span>
                  <span class="block text-sm text-muted">{DEPARTMENTS[r.department]}, {r.unresolved} not resolved{r.hours ? `, ${time(r.hours)} on average` : ''}</span>
                </>
              )}
            />
          </>
        )}
      </Async>
    </Report>
  )
}

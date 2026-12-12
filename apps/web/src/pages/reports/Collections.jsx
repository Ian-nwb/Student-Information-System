import { createResource } from 'solid-js'
import { Async, DataTable, formatDate, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { METHODS, orNumber } from '../../lib/billing'
import Report, { createPeriod, Figures, Heading, PeriodForm, periodText } from './Report'

const LABELS = { ...METHODS, refund: 'Refunds' }

/** Rows added up by a key, in the order the keys first appear. */
function groupBy(rows, key) {
  const groups = new Map()
  for (const r of rows) {
    const g = groups.get(r[key]) ?? { key: r[key], count: 0, amount: 0 }
    g.count += 1
    g.amount += r.amount_centavos
    groups.set(r[key], g)
  }
  return [...groups.values()]
}

const count = (rows, word) => `${rows.length} ${word}${rows.length === 1 ? '' : 's'}`

const total = (rows) => rows.reduce((n, r) => n + r.amount_centavos, 0)

function Groups(props) {
  return (
    <DataTable
      csv={props.csv}
      rows={props.rows}
      columns={[
        { label: props.label, cell: (g) => props.name(g.key) },
        { label: 'Entries', cell: (g) => g.count },
        { label: 'Amount', cell: (g) => peso(g.amount) },
      ]}
      mobile={(g) => <span class="flex justify-between gap-3"><span>{props.name(g.key)}<span class="text-muted">, {g.count}</span></span><span class="tabular-nums">{peso(g.amount)}</span></span>}
    />
  )
}

export default function Collections() {
  const [period, setPeriod] = createPeriod()
  const [rows, { refetch }] = createResource(period, (p) => api(`/reports/collections?from=${p.from}&to=${p.to}`))
  const or = (r) => (r.receipt_number ? orNumber(r.receipt_number) : '')
  return (
    <Report title="Collection report" covers={periodText(period())} filters={<PeriodForm period={period()} onChange={setPeriod} />}>
      <Async resource={rows} refetch={refetch} empty="Nothing was posted or refunded in this period.">
        {(list) => {
          const paid = () => list().filter((r) => r.method !== 'refund')
          const refunds = () => list().filter((r) => r.method === 'refund')
          return (
            <>
              <Figures items={[
                ['Collected', peso(total(paid())), count(paid(), 'payment')],
                ['Refunded', peso(-total(refunds())), count(refunds(), 'refund')],
                ['Net', peso(total(list()))],
                ['Document fees', peso(total(paid().filter((r) => r.paid_for !== 'School fees'))), 'Included in collected'],
              ]} />
              <div class="grid items-start gap-x-6 lg:grid-cols-2 print:grid-cols-2">
                <div><Heading>By method</Heading><Groups csv="collections-by-method" label="Method" rows={groupBy(list(), 'method')} name={(m) => LABELS[m]} /></div>
                <div><Heading>By day</Heading><Groups csv="collections-by-day" label="Day" rows={groupBy(list(), 'day')} name={formatDate} /></div>
              </div>
              <Heading>Payments and refunds</Heading>
              <DataTable
                csv="collections"
                rows={list()}
                columns={[
                  { label: 'Day', cell: (r) => <span class="whitespace-nowrap">{formatDate(r.day)}</span> },
                  { label: 'OR no.', cell: (r) => <span class="font-mono">{or(r)}</span> },
                  { label: 'Student', cell: (r) => r.student_name },
                  { label: 'Student no.', cell: (r) => <span class="font-mono">{r.student_number}</span> },
                  { label: 'For', cell: (r) => r.paid_for },
                  { label: 'Method', cell: (r) => (r.method === 'refund' ? 'Refund' : LABELS[r.method]) },
                  { label: 'Amount', cell: (r) => <span class="whitespace-nowrap">{peso(r.amount_centavos)}</span> },
                  { label: 'Handled by', cell: (r) => r.handled_by ?? '' },
                ]}
                mobile={(r) => (
                  <>
                    <span class="flex justify-between gap-3"><span class="font-medium">{r.student_name}</span><span class="tabular-nums">{peso(r.amount_centavos)}</span></span>
                    <span class="block text-sm text-muted">{[formatDate(r.day), r.paid_for, r.method !== 'refund' && LABELS[r.method], or(r) && `OR ${or(r)}`].filter(Boolean).join(', ')}</span>
                  </>
                )}
              />
            </>
          )
        }}
      </Async>
    </Report>
  )
}

import { A, useNavigate } from '@solidjs/router'
import { ChevronLeft, Download } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, DataTable, manila, Message, PageHeader, peso } from '../../components/ui'
import { api } from '../../lib/api'

/** Tax due less tax withheld: to collect from the employee, or to refund. */
export const settle = (d) => (d > 0 ? `${peso(d)} to collect` : d < 0 ? `${peso(-d)} to refund` : 'Settled')

/** HR: each employee's year, for BIR Form 2316 and the alphalist. */
export default function YearEnd() {
  const navigate = useNavigate()
  const thisYear = Number(manila().slice(0, 4))
  const [year, setYear] = createSignal(thisYear)
  const [data, { refetch }] = createResource(year, (y) => api(`/payroll/year-end?year=${y}`))
  return (
    <>
      <A href="/payroll" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Payroll</A>
      <PageHeader title="Year-end tax">
        <a class="btn" href={`/api/payroll/year-end/alphalist.csv?year=${year()}`} download target="_self"><Download size={16} /> Alphalist CSV</a>
      </PageHeader>
      <p class="mb-3 max-w-3xl text-sm text-muted">
        Totals of the approved and released payrolls whose cutoff ends in the year. Tax due uses the annual table of the TRAIN law; the difference from what was withheld is settled in the last payroll of the year. Copy each employee's figures onto the official BIR Form 2316.
      </p>
      <div class="mb-3 flex flex-wrap items-center gap-3">
        <select class="input w-32" aria-label="Year" onChange={(e) => setYear(Number(e.currentTarget.value))}>
          <For each={[thisYear, thisYear - 1, thisYear - 2]}>{(y) => <option value={y} selected={y === year()}>{y}</option>}</For>
        </select>
        <Show when={data.latest && !data.latest.employer.tin}>
          <Message><span class="text-warn">The school's TIN is blank. The Owner or Admin enters it under Payments and refunds setup, Receipts, so it prints on Form 2316.</span></Message>
        </Show>
      </div>
      <Async resource={data} refetch={refetch} rows={(d) => d.rows} empty="No approved payroll ends in this year.">
        {(rows) => (
          <DataTable
            csv={`year-end-${year()}`}
            rows={rows()}
            onSelect={(r) => navigate(`/payroll/year-end/${r.employee_id}/${year()}`)}
            selectLabel="Form 2316"
            columns={[
              { label: 'Employee', cell: (r) => <><span class="font-medium">{r.full_name}</span><span class="block font-mono text-xs text-muted">{r.employee_number}</span></> },
              { label: 'TIN', cell: (r) => (r.tin ? <span class="font-mono">{r.tin}</span> : <span class="text-warn">Missing</span>) },
              { label: 'Gross', cell: (r) => <span class="tabular-nums">{peso(r.gross)}</span> },
              { label: 'Non-taxable', cell: (r) => <span class="tabular-nums">{peso(r.non_taxable)}</span> },
              { label: 'Taxable', cell: (r) => <span class="tabular-nums">{peso(r.taxable)}</span> },
              { label: 'Tax due', cell: (r) => <span class="tabular-nums">{peso(r.tax_due)}</span> },
              { label: 'Withheld', cell: (r) => <span class="tabular-nums">{peso(r.withheld)}</span> },
              { label: 'Difference', cell: (r) => <span class="whitespace-nowrap tabular-nums" classList={{ 'text-warn': r.difference !== 0 }}>{settle(r.difference)}</span> },
            ]}
            mobile={(r) => (
              <span class="flex justify-between gap-3">
                <span><span class="block font-medium">{r.full_name}</span><span class="block text-sm text-muted">Tax due {peso(r.tax_due)}, withheld {peso(r.withheld)}</span></span>
                <span class="text-sm tabular-nums">{settle(r.difference)}</span>
              </span>
            )}
          />
        )}
      </Async>
    </>
  )
}

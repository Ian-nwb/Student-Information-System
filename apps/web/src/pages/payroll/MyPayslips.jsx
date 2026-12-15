import { A, useNavigate } from '@solidjs/router'
import { createResource, For, Show } from 'solid-js'
import { Async, DataTable, PageHeader, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { period } from '../../lib/payroll'

export default function MyPayslips() {
  const navigate = useNavigate()
  const [slips, { refetch }] = createResource(() => api('/my/payslips'))
  const [me] = createResource(() => api('/my/employee'))
  // Years with a released payslip, for the Form 2316 figures.
  const years = () => [...new Set((slips.latest ?? []).map((s) => Number(s.ends_on.slice(0, 4))))]
  return (
    <>
      <PageHeader title="My payslips" />
      <Show when={me.latest?.employee_id && years().length}>
        <p class="mb-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          <span class="text-muted">Tax certificate (Form 2316 figures):</span>
          <For each={years()}>{(y) => <A class="underline underline-offset-2" href={`/payroll/year-end/${me.latest.employee_id}/${y}`}>{y}</A>}</For>
        </p>
      </Show>
      <Async resource={slips} refetch={refetch} empty="No payslips yet. You are notified when one is released.">
        {(rows) => (
          <DataTable
            csv="my-payslips"
            rows={rows()}
            onSelect={(s) => navigate(`/payslips/${s.id}`)}
            selectLabel="Open"
            columns={[
              { label: 'Cutoff', cell: (s) => <span class="font-medium">{period(s)}</span> },
              { label: 'Gross pay', cell: (s) => peso(s.gross_centavos) },
              { label: 'Deductions', cell: (s) => peso(s.deductions_centavos) },
              { label: 'Net pay', cell: (s) => <span class="font-medium">{peso(s.net_centavos)}</span> },
            ]}
            mobile={(s) => <span class="flex justify-between gap-3"><span class="font-medium">{period(s)}</span><span class="tabular-nums">{peso(s.net_centavos)}</span></span>}
          />
        )}
      </Async>
    </>
  )
}

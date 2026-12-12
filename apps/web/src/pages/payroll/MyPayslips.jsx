import { useNavigate } from '@solidjs/router'
import { createResource } from 'solid-js'
import { Async, DataTable, PageHeader, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { period } from '../../lib/payroll'

export default function MyPayslips() {
  const navigate = useNavigate()
  const [slips, { refetch }] = createResource(() => api('/my/payslips'))
  return (
    <>
      <PageHeader title="My payslips" />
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

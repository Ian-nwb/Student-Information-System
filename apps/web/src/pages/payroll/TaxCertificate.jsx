import { A, useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { Message, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { can } from '../../lib/session'
import Loading from '../../components/Loading'

const formatDay = (d) => (d ? new Date(`${d}T00:00:00`).toLocaleDateString('en-PH', { year: 'numeric', month: 'short', day: 'numeric' }) : '')

/** The figures of BIR Form 2316 for one employee and year, to copy onto the official form. */
export default function TaxCertificate() {
  const params = useParams()
  const [data] = createResource(() => [params.employee, params.year], ([e, y]) => api(`/payroll/year-end/${e}?year=${y}`))
  const y = () => data.latest.rows[0]
  const hr = can('hr.manage')
  const lines = () => [
    ['Gross compensation income', y().gross, true],
    ['13th month pay and other benefits, up to the tax-free limit', y().benefits_exempt],
    ['De minimis benefits and tax-free allowances', y().allowances],
    ["SSS, PhilHealth and Pag-IBIG, employee's share", y().contributions],
    ['Total non-taxable compensation', y().non_taxable, true],
    ['Taxable compensation income', y().taxable, true],
    ['Tax due', y().tax_due, true],
    ['Tax withheld', y().withheld],
  ]
  return (
    <>
      <A href={hr ? '/payroll/year-end' : '/my/payslips'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0 print:hidden">
        <ChevronLeft size={16} /> {hr ? 'Year-end tax' : 'My payslips'}
      </A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading />}>
          <div class="mb-3 flex flex-wrap items-center justify-between gap-3 print:hidden">
            <Message>These are the figures for BIR Form 2316. Copy them onto the official form and have both copies signed.</Message>
            <button class="btn" onClick={() => window.print()}><Printer size={16} /> Print</button>
          </div>
          <article class="sheet panel mx-auto max-w-[210mm] p-6 text-sm md:p-10">
            <header class="mb-6 border-b border-ink pb-3">
              <p class="text-xs text-muted">Figures for BIR Form 2316</p>
              <h1 class="text-lg font-semibold">Certificate of compensation payment and tax withheld, {data.latest.year}</h1>
            </header>
            <div class="mb-6 grid gap-6 sm:grid-cols-2">
              <dl class="space-y-1">
                <dt class="text-xs font-medium text-muted">Employee</dt>
                <dd class="font-medium">{y().full_name}</dd>
                <dd>TIN <span class="font-mono">{y().tin || '____________'}</span></dd>
                <dd>Employee no. <span class="font-mono">{y().employee_number}</span>, {y().position}</dd>
                <dd class="text-muted">Employed {formatDay(y().hired_on)}{y().separated_on ? ` to ${formatDay(y().separated_on)}` : ''}</dd>
              </dl>
              <dl class="space-y-1">
                <dt class="text-xs font-medium text-muted">Employer</dt>
                <dd class="font-medium">{data.latest.employer.name}</dd>
                <dd>TIN <span class="font-mono">{data.latest.employer.tin || '____________'}</span></dd>
                <dd class="text-muted">{data.latest.employer.address}</dd>
              </dl>
            </div>
            <table class="w-full">
              <tbody>
                <For each={lines()}>
                  {([label, amount, strong]) => (
                    <tr class="border-b border-line" classList={{ 'font-semibold': strong }}>
                      <td class="py-1.5" classList={{ 'pl-4': !strong }}>{label}</td>
                      <td class="py-1.5 text-right tabular-nums">{peso(amount)}</td>
                    </tr>
                  )}
                </For>
                <tr class="font-semibold">
                  <td class="py-1.5">{y().difference > 0 ? 'Tax still to be withheld' : y().difference < 0 ? 'Tax withheld in excess, to refund' : 'Tax due less tax withheld'}</td>
                  <td class="py-1.5 text-right tabular-nums">{peso(Math.abs(y().difference))}</td>
                </tr>
              </tbody>
            </table>
            <p class="mt-4 text-xs text-muted">
              From {y().cutoffs} approved {y().cutoffs === 1 ? 'payroll' : 'payrolls'} of {data.latest.year}. The tax-free limit of 13th month pay and other benefits is {peso(data.latest.benefits_limit)}.
            </p>
            <div class="mt-16 grid grid-cols-2 gap-10 text-center text-xs">
              <div class="border-t border-ink pt-1">Employer or authorized agent</div>
              <div class="border-t border-ink pt-1">Employee</div>
            </div>
          </article>
        </Show>
      </Show>
    </>
  )
}

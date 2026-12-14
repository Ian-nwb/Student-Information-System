import { A } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createEffect, createResource, createSignal, For, Show } from 'solid-js'
import { createStore } from 'solid-js/store'
import { createAction, Field, Message, PageHeader, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import Loading from '../../components/Loading'

// Percentages are plain numbers; amounts are pesos here and centavos in the API.
const GROUPS = [
  ['SSS', [['sss_employee', 'Employee share, %'], ['sss_employer', 'Employer share, %'], ['sss_min_credit', 'Lowest salary credit', true], ['sss_max_credit', 'Highest salary credit', true], ['sss_ec_low', 'EC, low', true], ['sss_ec_high', 'EC, high', true], ['sss_ec_from', 'High EC from credit of', true]]],
  ['PhilHealth', [['philhealth', 'Premium, %'], ['philhealth_min_salary', 'Lowest salary used', true], ['philhealth_max_salary', 'Highest salary used', true]]],
  ['Pag-IBIG', [['pagibig_employee', 'Employee share, %'], ['pagibig_employer', 'Employer share, %'], ['pagibig_max_salary', 'Highest salary used', true]]],
  ['Tax-free limits', [['rice_limit', 'Rice, per month', true], ['clothing_limit', 'Uniform and clothing, per month', true], ['laundry_limit', 'Laundry, per month', true], ['medical_limit', 'Medical for dependents, per month', true], ['benefits_limit', '13th month and other benefits, per year', true]]],
  ['Night work, 10 PM to 6 AM', [['night_rate', 'Added to the hourly rate, %']]],
]
const AMOUNTS = GROUPS.flatMap(([, fields]) => fields).filter((f) => f[2]).map((f) => f[0])
const pesos = (c) => (c / 100).toFixed(2)

export default function Rates() {
  const [data] = createResource(() => api('/payroll/rates'))
  const [form, setForm] = createStore({ rates: null, brackets: [] })
  const [saved, setSaved] = createSignal(false)
  const { busy, error, run } = createAction()
  createEffect(() => {
    if (data.error || !data.latest) return
    const { rates, brackets } = data.latest
    setForm({
      rates: Object.fromEntries(Object.entries(rates).map(([k, v]) => [k, AMOUNTS.includes(k) ? pesos(v) : String(v)])),
      brackets: brackets.map((b) => ({ over: pesos(b.over_centavos), base: pesos(b.base_centavos), rate: String(b.rate) })),
    })
  })
  function submit(e) {
    e.preventDefault()
    const amount = (text) => {
      const c = toCentavos(text)
      if (Number.isNaN(c)) throw new Error(`"${text}" is not a valid amount`)
      return c
    }
    run(() => {
      const body = Object.fromEntries(Object.entries(form.rates).map(([k, v]) => [k, AMOUNTS.includes(k) ? amount(v) : Number(v)]))
      body.brackets = form.brackets.map((b) => ({ over_centavos: amount(b.over), base_centavos: amount(b.base), rate: Number(b.rate) }))
      return api('/payroll/rates', { method: 'PUT', body })
    }).then(setSaved)
  }
  const bracket = (i, key, label, percent) => (
    <input class="input tabular-nums" aria-label={`${label}, bracket ${i + 1}`} value={form.brackets[i][key]} required type={percent ? 'number' : 'text'} min="0" max="100" step="any" inputmode="decimal" onInput={(e) => { setSaved(false); setForm('brackets', i, key, e.currentTarget.value) }} />
  )
  return (
    <div class="max-w-2xl">
      <A href="/payroll" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Payroll</A>
      <PageHeader title="Contribution and tax tables" />
      <p class="mb-4 text-sm text-muted">Set to the rates in effect for 2026. Check them against the latest SSS, PhilHealth, Pag-IBIG and BIR issuances before the first payroll and every January. Changes apply to drafts computed after saving.</p>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={form.rates} fallback={<Loading />}>
          <form class="space-y-6" onSubmit={submit}>
            <For each={GROUPS}>
              {([title, fields]) => (
                <section>
                  <h2 class="mb-2 font-semibold">{title}</h2>
                  <div class="panel grid gap-3 p-4 sm:grid-cols-2">
                    <For each={fields}>
                      {([key, label, isAmount]) => (
                        <Field label={label}><input class="input tabular-nums" value={form.rates[key]} required type={isAmount ? 'text' : 'number'} min="0" max="100" step="any" inputmode="decimal" onInput={(e) => { setSaved(false); setForm('rates', key, e.currentTarget.value) }} /></Field>
                      )}
                    </For>
                  </div>
                </section>
              )}
            </For>
            <section>
              <h2 class="mb-1 font-semibold">Withholding tax, semi-monthly</h2>
              <p class="mb-2 text-sm text-muted">Taxable pay up to the first amount is exempt.</p>
              <div class="panel space-y-2 p-4">
                <div class="grid grid-cols-[1fr_1fr_5rem] gap-2 text-sm font-medium"><span>Pay over</span><span>Fixed tax</span><span>Plus, %</span></div>
                <For each={form.brackets}>
                  {(_, i) => <div class="grid grid-cols-[1fr_1fr_5rem] gap-2">{bracket(i(), 'over', 'Pay over')}{bracket(i(), 'base', 'Fixed tax')}{bracket(i(), 'rate', 'Percent', true)}</div>}
                </For>
              </div>
            </section>
            <Message tone="danger">{error()}</Message>
            <button class="btn btn-primary" disabled={busy()}>{saved() ? 'Saved' : 'Save tables'}</button>
          </form>
        </Show>
      </Show>
    </div>
  )
}

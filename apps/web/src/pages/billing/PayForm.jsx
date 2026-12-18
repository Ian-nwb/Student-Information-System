import { createResource, createSignal, For, Match, Show, Switch } from 'solid-js'
import { createAction, Field, Message, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import { amountError, METHODS } from '../../lib/billing'
import { school } from '../../lib/session'

const MAX_BYTES = 10 * 1024 * 1024

/**
 * Family: how to pay, and the form to send proof of a QR or bank payment to `url`.
 * `due` is the suggested amount in centavos; with `fixed` it cannot be changed.
 * `slip` is what to show at the Cashier's window; without one, paying there needs nothing here.
 * `fields` are sent along with the proof. With `paid`, only the notice that cash was already
 * paid at the window and is not deducted yet.
 */
export default function PayForm(props) {
  const [details] = createResource(() => api('/billing/payment-details'))
  const [method, setMethod] = createSignal(props.paid ? 'onsite' : 'qr')
  const { busy, error, run } = createAction()
  const [sent, setSent] = createSignal(false)

  function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    const amount = props.fixed ? props.due : toCentavos(form.get('amount'))
    const problem = props.fixed ? '' : amountError(form.get('amount'))
    const file = form.get('file')
    if (problem) return run(() => Promise.reject(new Error(problem)))
    if (!file.size) form.delete('file')
    if (file.size > MAX_BYTES) return run(() => Promise.reject(new Error('Files must be 10 MB or smaller')))
    form.set('amount_centavos', amount)
    form.delete('amount')
    form.set('method', method())
    for (const [key, value] of Object.entries(props.fields ?? {})) form.set(key, value)
    run(() => api(props.url, { method: 'POST', form })).then((ok) => ok && (setSent(true), props.onDone()))
  }

  return (
    <Show
      when={!sent()}
      fallback={
        <Message tone="ok">
          {method() === 'onsite'
            ? 'Sent. The Cashier will check it against the cash received and deduct it from the balance. You will be notified.'
            : 'Sent. The Cashier will verify it, usually within one school day, and you will be notified.'}
        </Message>
      }
    >
      <div class="space-y-4">
        <p class="text-sm">{props.intro}</p>
        <Show when={!props.paid}>
          <fieldset>
            <legend class="mb-1 text-sm font-medium">How are you paying?</legend>
            <div class="grid gap-2">
              <For each={Object.entries(METHODS)}>
                {([value, label]) => (
                  <label class="flex min-h-11 items-center gap-3 rounded-md border border-line px-3 text-sm">
                    <input type="radio" name="pick" value={value} checked={method() === value} onChange={() => setMethod(value)} class="accent-[var(--color-accent)]" />
                    {label}
                  </label>
                )}
              </For>
            </div>
          </fieldset>
        </Show>

        <Show when={!props.paid && details.latest}>
          <Switch>
            <Match when={method() === 'qr'}>
              <Show when={details.latest.has_qr} fallback={<p class="text-sm text-muted">The school has not set up QR payments yet. Use bank transfer or pay at the Cashier.</p>}>
                <img src="/api/billing/qr" alt="School payment QR code" class="mx-auto w-56 rounded-md border border-line" />
                <p class="text-center text-sm text-muted">Scan with GCash, Maya or your bank app.</p>
              </Show>
            </Match>
            <Match when={method() === 'bank'}>
              <Show when={details.latest.bank_account_number} fallback={<p class="text-sm text-muted">The school has not set up bank transfers yet. Use QR or pay at the Cashier.</p>}>
                <dl class="divide-y divide-line rounded-md border border-line text-sm">
                  <For each={[['Bank', details.latest.bank_name], ['Account name', details.latest.bank_account_name], ['Account number', details.latest.bank_account_number]]}>
                    {([label, value]) => (
                      <div class="grid grid-cols-[8rem_1fr] gap-3 px-3 py-2"><dt class="text-muted">{label}</dt><dd class="font-mono">{value}</dd></div>
                    )}
                  </For>
                </dl>
              </Show>
            </Match>
            <Match when={method() === 'onsite' && !props.slip}>
              <div class="space-y-2 rounded-md border border-line p-3 text-sm">
                <p class="font-medium">Pay at the Cashier's window of {school().school_name}</p>
                <p>You do not need to open this to pay. Give the student's name, pay any amount, and keep the official receipt.</p>
                <p>The Cashier records it and it is deducted from the balance here. If it is not deducted after you paid, choose I already paid on the Bills page.</p>
              </div>
            </Match>
            <Match when={method() === 'onsite'}>
              <div class="rounded-md border border-line p-3 text-sm">
                <p class="mb-2 font-medium">Payment slip</p>
                <p>Show this screen at the Cashier's window of {school().school_name}.</p>
                {props.slip}
              </div>
            </Match>
          </Switch>
        </Show>

        <Show when={method() !== 'onsite' || props.paid}>
          <form class="space-y-4" classList={{ 'border-t border-line pt-4': !props.paid }} onSubmit={submit}>
            <Show when={!props.paid}><p class="text-sm font-medium">After paying, send the receipt</p></Show>
            <Message tone="danger">{error()}</Message>
            <Show when={!props.fixed}>
              <Field label="Amount paid (PHP)">
                <input class="input tabular-nums" name="amount" inputmode="decimal" required value={props.due && !props.paid ? (props.due / 100).toFixed(2) : ''} />
              </Field>
            </Show>
            <Show
              when={props.paid}
              fallback={
                <>
                  <Field label="Reference number" hint="From the app or deposit slip.">
                    <input class="input font-mono" name="reference" required minlength="4" maxlength="60" autocapitalize="characters" />
                  </Field>
                  <Field label="Receipt" hint="Screenshot or photo, PDF, JPG or PNG, up to 10 MB.">
                    <input class="input" name="file" type="file" accept="application/pdf,image/jpeg,image/png" required />
                  </Field>
                </>
              }
            >
              <Field label="Official receipt number or date paid" hint="Optional. Helps the Cashier find it.">
                <input class="input" name="reference" maxlength="60" />
              </Field>
              <Field label="Photo of the receipt" hint="Optional. JPG, PNG or PDF, up to 10 MB.">
                <input class="input" name="file" type="file" accept="application/pdf,image/jpeg,image/png" />
              </Field>
            </Show>
            <button class="btn btn-primary w-full" disabled={busy()}>
              {busy() ? 'Sending' : props.paid ? 'Send to the Cashier' : 'Send for verification'}
            </button>
          </form>
        </Show>
      </div>
    </Show>
  )
}

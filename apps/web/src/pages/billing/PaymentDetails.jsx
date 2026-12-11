import { createResource, createSignal, Show } from 'solid-js'
import { createAction, Field, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'

export default function PaymentDetails() {
  const [details, { refetch }] = createResource(() => api('/billing/payment-details'))
  const [qrVersion, setQrVersion] = createSignal(Date.now())
  const bank = createAction()
  const qr = createAction()
  const [saved, setSaved] = createSignal(false)

  function save(e) {
    e.preventDefault()
    setSaved(false)
    bank.run(() => api('/billing/payment-details', { method: 'PUT', body: Object.fromEntries(new FormData(e.currentTarget)) })).then((ok) => ok && setSaved(true))
  }
  function upload(input) {
    const file = input.files[0]
    input.value = ''
    if (!file) return
    const form = new FormData()
    form.append('file', file)
    qr.run(() => api('/billing/qr', { method: 'POST', form })).then((ok) => ok && (setQrVersion(Date.now()), refetch()))
  }
  const removeQr = () => confirm('Remove the QR code? Families will not see QR payment until a new one is uploaded.') && qr.run(() => api('/billing/qr', { method: 'DELETE' })).then((ok) => ok && refetch())

  return (
    <>
      <PageHeader title="Payment details" />
      <p class="mb-4 max-w-2xl text-sm text-muted">Shown to students and parents when they pay. Double-check the account number: payments sent to a wrong account cannot be recovered by the school.</p>
      <Show when={details.latest} fallback={<p class="text-muted" role="status">{details.error ? details.error.message : 'Loading'}</p>}>
        <div class="grid gap-4 md:grid-cols-2">
          <form class="panel space-y-4 self-start p-4" onSubmit={save}>
            <h2 class="font-semibold">Bank transfer</h2>
            <Message tone="danger">{bank.error()}</Message>
            <Show when={saved()}><Message tone="ok">Saved.</Message></Show>
            <Field label="Bank"><input class="input" name="bank_name" value={details.latest.bank_name} maxlength="80" placeholder="BDO, BPI, Landbank" /></Field>
            <Field label="Account name"><input class="input" name="bank_account_name" value={details.latest.bank_account_name} maxlength="120" /></Field>
            <Field label="Account number"><input class="input font-mono" name="bank_account_number" value={details.latest.bank_account_number} maxlength="40" /></Field>
            <button class="btn btn-primary" disabled={bank.busy()}>Save bank details</button>
          </form>
          <section class="panel space-y-4 self-start p-4">
            <h2 class="font-semibold">QR payment</h2>
            <p class="text-sm text-muted">The school's GCash, Maya or InstaPay QR code, as PNG or JPG.</p>
            <Message tone="danger">{qr.error()}</Message>
            <Show when={details.latest.has_qr} fallback={<p class="rounded-md border border-dashed border-line p-6 text-center text-sm text-muted">No QR code uploaded</p>}>
              <img src={`/api/billing/qr?v=${qrVersion()}`} alt="Current payment QR code" class="mx-auto w-48 rounded-md border border-line" />
            </Show>
            <div class="flex flex-wrap gap-2">
              <label class="btn" classList={{ 'pointer-events-none opacity-60': qr.busy() }}>
                {details.latest.has_qr ? 'Replace QR code' : 'Upload QR code'}
                <input type="file" class="sr-only" accept="image/png,image/jpeg" disabled={qr.busy()} onChange={(e) => upload(e.currentTarget)} />
              </label>
              <Show when={details.latest.has_qr}>
                <button class="btn btn-danger" disabled={qr.busy()} onClick={removeQr}>Remove</button>
              </Show>
            </div>
          </section>
        </div>
      </Show>
    </>
  )
}

import { createResource, createSignal, Show } from 'solid-js'
import { createAction, Field, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import Loading from '../../components/Loading'

export default function PaymentDetails() {
  const [details, { refetch }] = createResource(() => api('/billing/payment-details'))
  const [qrVersion, setQrVersion] = createSignal(Date.now())
  const bank = createAction()
  const qr = createAction()
  const receipt = createAction()
  const refund = createAction()
  const [policySaved, setPolicySaved] = createSignal(false)
  function savePolicy(e) {
    e.preventDefault()
    setPolicySaved(false)
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const body = { before_pct: Number(f.before_pct), week1_pct: Number(f.week1_pct), week2_pct: Number(f.week2_pct) }
    refund.run(() => api('/billing/refund-policy', { method: 'PUT', body })).then((ok) => ok && (setPolicySaved(true), refetch()))
  }
  const [receiptSaved, setReceiptSaved] = createSignal(false)
  function saveReceipt(e) {
    e.preventDefault()
    setReceiptSaved(false)
    const body = Object.fromEntries(new FormData(e.currentTarget))
    body.next_receipt_number = Number(body.next_receipt_number)
    receipt.run(() => api('/billing/receipt-settings', { method: 'PUT', body })).then((ok) => ok && (setReceiptSaved(true), refetch()))
  }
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
      <PageHeader title="Payment, receipts and refunds" />
      <p class="mb-4 max-w-2xl text-sm text-muted">Shown to students and parents when they pay. Double-check the account number: payments sent to a wrong account cannot be recovered by the school.</p>
      <Show when={details.latest} fallback={details.error ? <p class="text-danger" role="alert">{details.error.message}</p> : <Loading />}>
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
          <form class="panel space-y-4 p-4 md:col-span-2" onSubmit={saveReceipt}>
            <h2 class="font-semibold">Receipts</h2>
            <p class="text-sm text-muted">Match these to the school's BIR registration. They print on every receipt from now on.</p>
            <Message tone="danger">{receipt.error()}</Message>
            <Show when={receiptSaved()}><Message tone="ok">Saved.</Message></Show>
            <div class="grid gap-4 md:grid-cols-3">
              <Field label="Title"><input class="input" name="receipt_title" value={details.latest.receipt_title} required maxlength="60" /></Field>
              <Field label="TIN"><input class="input font-mono" name="receipt_tin" value={details.latest.receipt_tin} maxlength="30" placeholder="000-000-000-000" /></Field>
              <Field label="Next receipt number" hint="Can only move forward.">
                <input class="input font-mono tabular-nums" name="next_receipt_number" type="number" min="1" value={details.latest.next_receipt_number} required />
              </Field>
            </div>
            <div class="grid gap-4 md:grid-cols-2">
              <Field label="Header lines" hint="Registered name, address, BIR permit or ATP number. One per line.">
                <textarea class="input min-h-24" name="receipt_header" maxlength="500">{details.latest.receipt_header}</textarea>
              </Field>
              <Field label="Footer" hint="For example the validity statement your BIR permit requires.">
                <textarea class="input min-h-24" name="receipt_footer" maxlength="500">{details.latest.receipt_footer}</textarea>
              </Field>
            </div>
            <button class="btn btn-primary" disabled={receipt.busy()}>Save receipt settings</button>
          </form>
          <form class="panel space-y-4 p-4 md:col-span-2" onSubmit={savePolicy}>
            <h2 class="font-semibold">Refund policy</h2>
            <p class="text-sm text-muted">
              The share of the year's amount due the school keeps when a student withdraws. After the second week of classes the full amount is kept.
              The defaults follow the DepEd Manual of Regulations for Private Schools.
            </p>
            <Message tone="danger">{refund.error()}</Message>
            <Show when={policySaved()}><Message tone="ok">Saved.</Message></Show>
            <div class="grid gap-4 sm:grid-cols-3">
              <Field label="Before classes start (%)"><input class="input tabular-nums" name="before_pct" type="number" min="0" max="100" value={details.latest.refund_charge_before_pct} required /></Field>
              <Field label="First week of classes (%)"><input class="input tabular-nums" name="week1_pct" type="number" min="0" max="100" value={details.latest.refund_charge_week1_pct} required /></Field>
              <Field label="Second week of classes (%)"><input class="input tabular-nums" name="week2_pct" type="number" min="0" max="100" value={details.latest.refund_charge_week2_pct} required /></Field>
            </div>
            <button class="btn btn-primary" disabled={refund.busy()}>Save refund policy</button>
          </form>
        </div>
      </Show>
    </>
  )
}

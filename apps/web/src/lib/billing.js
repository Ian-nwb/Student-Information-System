import { toCentavos } from '../components/ui'

export const METHODS = { qr: 'QR payment', bank: 'Bank transfer', onsite: 'Cash at the Cashier' }

export const PAYMENT_STATUSES = { pending: 'Waiting for verification', posted: 'Posted', rejected: 'Rejected' }

export const paymentTone = (s) => ({ posted: 'ok', rejected: 'danger' })[s]

export const soa = (enrollmentId) => `SOA-${String(enrollmentId).padStart(6, '0')}`

export const orNumber = (n) => String(n).padStart(6, '0')

/** What is owed now: the rest of the earliest installment that is not fully paid. */
export function dueNow(installments) {
  const next = installments.find((i) => i.paid_centavos < i.amount_centavos)
  return next ? { ...next, owed: next.amount_centavos - next.paid_centavos } : null
}

export function amountError(text) {
  const c = toCentavos(text)
  return Number.isNaN(c) || c <= 0 ? 'Enter the amount as a number, for example 5000 or 2500.50' : ''
}

export const paidFor = (p) => (p.batch_size > 1 ? `${p.document} and ${p.batch_size - 1} more` : p.document ?? 'School fees')

/** The whole amount of a payment, with the other requests paid together with it. */
export const paymentTotal = (p) => (p.batch_size > 1 ? p.batch_total_centavos : p.amount_centavos)

/** Where a payment's account is: the statement, or the document request it paid for. */
export const accountPath = (p) => (p.document_request_id ? `/document-requests/${p.document_request_id}` : `/statements/${p.enrollment_id}`)

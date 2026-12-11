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

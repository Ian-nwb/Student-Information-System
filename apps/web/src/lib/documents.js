import { formatDate, peso } from '../components/ui'

export const REQUEST_STATUSES = {
  requested: 'Requested',
  for_payment: 'For payment',
  verified: 'Verified',
  processing: 'Processing',
  ready: 'Ready for release',
  released: 'Released',
  rejected: 'Rejected',
}

export const requestTone = (s) => ({ for_payment: 'warn', ready: 'ok', released: 'ok', rejected: 'danger' })[s]

export const docRef = (id) => `DOC-${String(id).padStart(6, '0')}`

export const feeText = (centavos) => (centavos ? peso(centavos) : 'Free')

export const offerText = (t) =>
  `${t.name}, ${feeText(t.fee_centavos).toLowerCase()}, ${t.processing_days} school ${t.processing_days === 1 ? 'day' : 'days'}`

/** What happens next, in the requester's terms. */
export function nextStep(r) {
  const by = r.ready_on ? ` Expected on ${formatDate(r.ready_on)}.` : ''
  return {
    requested: 'Waiting for the Registrar to check the request.',
    for_payment: r.payment_pending ? 'The Cashier is verifying the payment.' : `Pay ${peso(r.fee_centavos)} so the Registrar can prepare it.`,
    verified: `Matched to the student record.${by}`,
    processing: `The Registrar is preparing it.${by}`,
    ready: "Claim it at the Registrar's office and bring a valid ID.",
    released: 'Claimed.',
    rejected: r.rejection_reason,
  }[r.status]
}

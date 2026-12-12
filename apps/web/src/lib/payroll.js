import { hasRole } from './session'
import { cutoffText } from './hr'

export const RUN_STATUSES = { draft: 'Draft', for_approval: 'For approval', approved: 'Approved', released: 'Released' }
export const runTone = (status) => ({ for_approval: 'warn', approved: 'ok', released: 'ok' })[status]
export const period = (r) => cutoffText({ from: r.starts_on, to: r.ends_on })
export const isOwner = () => hasRole('owner')

/** Sum of a payslip's lines of one kind, and one code if given. */
export const total = (slip, kind, code) => slip.lines.filter((l) => l.kind === kind && (!code || l.code === code)).reduce((sum, l) => sum + l.amount_centavos, 0)

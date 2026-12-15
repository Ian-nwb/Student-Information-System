import { school } from './session'

export const DOCUMENTS = {
  birth_certificate: 'PSA birth certificate',
  report_card: 'Previous report card (SF9)',
  good_moral: 'Good moral certificate',
  photo: '2x2 ID photo',
}

export const STATUSES = {
  submitted: 'Submitted',
  under_review: 'Under review',
  registered: 'Registered',
  enrolled: 'Enrolled',
  rejected: 'Rejected',
  dropped: 'Dropped',
  withdrawn: 'Withdrawn',
}

export const statusTone = (s) => ({ enrolled: 'ok', rejected: 'danger', dropped: 'danger', withdrawn: 'danger' })[s]

export const KINDS = { new: 'New student', transferee: 'Transferee', returning: 'Returning' }

export const STRANDS = ['STEM', 'ABM', 'HUMSS', 'GAS', 'TVL']
/** The strands to choose from: those the school offers, and the one a record already has. */
export const offeredStrands = (current) => STRANDS.filter((s) => s === current || (school()?.strands ?? STRANDS).includes(s))

/** "Nursery to Grade 6, Grade 11 to Grade 12" for the levels a school offers. */
export function levelRange(levels) {
  const runs = []
  for (const g of levels) {
    const run = runs.at(-1)
    if (run && run.at(-1).id === g.id - 1) run.push(g)
    else runs.push([g])
  }
  return runs.map((r) => (r.length > 1 ? `${r[0].name} to ${r.at(-1).name}` : r[0].name)).join(', ')
}

export const DOCUMENT_MODES = {
  online: 'Upload online only',
  onsite: 'Submit at the Registrar only',
  both: 'Upload online or submit at the Registrar',
}

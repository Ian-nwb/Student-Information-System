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

export const DOCUMENT_MODES = {
  online: 'Upload online only',
  onsite: 'Submit at the Registrar only',
  both: 'Upload online or submit at the Registrar',
}

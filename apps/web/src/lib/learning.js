export const LIBRARY_STATUSES = { submitted: 'Submitted', published: 'Published', returned: 'Returned', unpublished: 'Unpublished' }
export const libraryTone = (status) => ({ submitted: 'warn', published: 'ok', returned: 'danger' })[status]

export const SCORES = { 5: 'Excellent', 4: 'Very good', 3: 'Good', 2: 'Fair', 1: 'Poor' }
export const score = (n) => (n == null ? 'None' : n.toFixed(2))
export const SEMESTERS = { 1: 'First semester', 2: 'Second semester' }

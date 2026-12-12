import { can } from './session'

export const DEPARTMENTS = { maintenance: 'Maintenance', it: 'IT' }
export const PRIORITIES = { low: 'Low', normal: 'Normal', high: 'High', urgent: 'Urgent' }
export const TICKET_STATUSES = { open: 'Open', assigned: 'Assigned', in_progress: 'In progress', resolved: 'Resolved', closed: 'Closed' }
export const ticketTone = (status) => ({ open: 'warn', resolved: 'ok' })[status]
export const priorityTone = (p) => ({ high: 'warn', urgent: 'danger' })[p]
export const ticketRef = (id) => `TKT-${String(id).padStart(5, '0')}`
/** Departments whose queue the user works. */
export const myDepartments = () => Object.keys(DEPARTMENTS).filter((d) => can(`tickets.${d}`))

import { formatDate } from '../components/ui'

/** The half-month a date falls in: the 1st to the 15th, or the 16th to the end of the month. */
export function cutoffOf(iso) {
  const month = iso.slice(0, 7)
  if (Number(iso.slice(8)) <= 15) return { from: `${month}-01`, to: `${month}-15` }
  const [y, m] = month.split('-').map(Number)
  return { from: `${month}-16`, to: `${month}-${new Date(y, m, 0).getDate()}` }
}

/** The cutoff before (-1) or after (1) this one. */
export function moveCutoff(cutoff, step) {
  const edge = new Date(`${step < 0 ? cutoff.from : cutoff.to}T12:00:00Z`)
  edge.setUTCDate(edge.getUTCDate() + step)
  return cutoffOf(edge.toISOString().slice(0, 10))
}

export const cutoffText = (c) => `${formatDate(c.from)} to ${formatDate(c.to)}`

/** 75 as "1h 15m". Blank for zero, so tables show only what needs attention. */
export const duration = (minutes) => (minutes ? [Math.floor(minutes / 60) && `${Math.floor(minutes / 60)}h`, minutes % 60 && `${minutes % 60}m`].filter(Boolean).join(' ') : '')

/** "16:05:10" as "4:05 PM". */
export function clockTime(time) {
  const [h, m] = time.split(':')
  return `${h % 12 || 12}:${m} ${h < 12 ? 'AM' : 'PM'}`
}

export const photoUrl = (entry, side) => `/api/time-entries/${entry.id}/photo/${side}`

/** Label and tone for a day, or nothing for an ordinary one. */
export function dayStatus(d) {
  if (d.holiday) return [d.holiday]
  const worked = d.entries.some((t) => !t.void)
  if (d.leave?.half) {
    const half = `${d.leave.name} leave, ${d.leave.half}${d.leave.paid < d.leave.length ? ', without pay' : ''}`
    if (d.absent) return [`${half}; absent the other half`, 'danger']
    return d.incomplete ? ['No time out', 'warn'] : [half]
  }
  if (d.leave && worked) return ['Worked on leave', 'warn']
  if (d.leave) return [`${d.leave.name} leave${d.leave.paid === 1 ? '' : d.leave.paid ? ', half without pay' : ', without pay'}`]
  if (d.absent) return ['Absent', 'danger']
  if (d.incomplete) return ['No time out', 'warn']
  if (!d.starts_at) return ['Rest day']
  return null
}

export const LEAVE_STATUSES = { pending: 'Pending', approved: 'Approved', rejected: 'Rejected', cancelled: 'Cancelled' }
export const leaveTone = (status) => ({ pending: 'warn', approved: 'ok', rejected: 'danger' })[status]

export const daysText = (n) => (n === 0.5 ? 'half a day' : `${n} ${n === 1 ? 'day' : 'days'}`)
export const leaveDates = (r) => (r.starts_on === r.ends_on ? formatDate(r.starts_on) : `${formatDate(r.starts_on)} to ${formatDate(r.ends_on)}`)
export const creditsLeft = (c) => Math.max(0, c.days + c.carried - c.used)

/** "5 days, 2 without pay". Pay is settled on approval, so a pending request shows only its days. */
export const leaveLength = (r) => (r.half ? `Half day, ${r.half}` : daysText(r.days)) + (r.status === 'approved' && r.paid_days < r.days ? (r.half ? ', without pay' : `, ${r.days - r.paid_days} without pay`) : '')

/** The day before an ISO date. */
export const dayBefore = (iso) => new Date(Date.parse(`${iso}T00:00:00Z`) - 86400000).toISOString().slice(0, 10)

/**
 * Entries to show for today, from the record of yesterday and today: today's, and last
 * night's if it is still open, as for a shift past midnight. An entry can be closed up to
 * 16 hours after its time in; `open` is the one a time out would close.
 */
export function todaysEntries(days) {
  const since = Date.now() - 16 * 3600 * 1000
  const today = days.at(-1)
  const lastNight = days.length > 1 ? days[0].entries.filter((t) => !t.void && !t.time_out && Date.parse(`${days[0].day}T${t.time_in}+08:00`) > since) : []
  const entries = [...lastNight.map((t) => ({ ...t, yesterday: true })), ...(today?.entries ?? []).filter((t) => !t.void)]
  return { entries, open: entries.find((t) => !t.time_out && (t.yesterday || Date.parse(`${today.day}T${t.time_in}+08:00`) > since)) }
}

export const entryText = (t) => `In ${clockTime(t.time_in)}${t.yesterday ? ' yesterday' : ''}${t.time_out ? `, out ${clockTime(t.time_out)}${t.time_out < t.time_in ? ' the next day' : ''}` : ''}`

/** Marks a time out on the morning after the time in. */
export const nextDay = (t) => (t.time_out && t.time_out < t.time_in ? ' the next day' : '')

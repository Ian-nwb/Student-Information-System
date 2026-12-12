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
  if (d.absent) return ['Absent', 'danger']
  if (d.incomplete) return ['No time out', 'warn']
  if (!d.starts_at) return ['Rest day']
  return null
}

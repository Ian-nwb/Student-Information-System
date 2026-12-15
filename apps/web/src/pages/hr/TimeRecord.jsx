import { ChevronLeft, ChevronRight } from 'lucide-solid'
import { For, Show } from 'solid-js'
import { Badge, DataTable, formatDate, manila } from '../../components/ui'
import { clockTime, cutoffText, dayStatus, duration, moveCutoff, nextDay, photoUrl } from '../../lib/hr'

export function CutoffPicker(props) {
  return (
    <div class="mb-3 flex items-center gap-2">
      <button class="btn px-3" aria-label="Previous cutoff" onClick={() => props.onChange(moveCutoff(props.cutoff, -1))}><ChevronLeft size={16} /></button>
      <span class="text-sm font-medium tabular-nums">{cutoffText(props.cutoff)}</span>
      <button class="btn px-3" aria-label="Next cutoff" disabled={props.cutoff.to >= manila()} onClick={() => props.onChange(moveCutoff(props.cutoff, 1))}><ChevronRight size={16} /></button>
    </div>
  )
}

export function Totals(props) {
  return (
    <dl class="panel mb-4 grid grid-cols-2 text-sm sm:grid-cols-4 xl:grid-cols-8 xl:divide-x xl:divide-line">
      <For
        each={[
          ['Present', props.totals.present],
          ['Absent', props.totals.absent],
          ['Paid leave', props.totals.leave],
          ['Unpaid leave', props.totals.unpaid_leave],
          ['No time out', props.totals.incomplete],
          ['Late', duration(props.totals.late) || 0],
          ['Undertime', duration(props.totals.undertime) || 0],
          ['Overtime', duration(props.totals.overtime) || 0],
        ]}
      >
        {([label, value]) => (
          <div class="px-4 py-3">
            <dt class="text-muted">{label}</dt>
            <dd class="font-semibold tabular-nums">{value}</dd>
          </div>
        )}
      </For>
    </dl>
  )
}

export function Photo(props) {
  const taken = () => (props.side === 'in' ? props.entry.has_in_photo : props.entry.has_out_photo)
  return (
    <Show when={taken()} fallback={props.large && <span class="text-xs text-muted">No photo</span>}>
      <img
        src={photoUrl(props.entry, props.side)}
        loading="lazy"
        alt={`Photo at time ${props.side}, ${formatDate(props.entry.day)}`}
        class="rounded-md border border-line bg-canvas object-cover"
        classList={{ 'size-10 shrink-0': !props.large, 'w-full max-w-48': props.large }}
      />
    </Show>
  )
}

/** How much of a day's overtime is paid. */
const approvedText = (d) => (d.overtime_approved == null ? 'Not approved yet' : d.overtime_approved >= d.overtime ? 'Approved' : d.overtime_approved ? `${duration(d.overtime_approved)} approved` : 'Not paid')

/** Every day of the cutoff up to today that has a schedule, a holiday or a time entry. */
export function Days(props) {
  const shown = () => props.days.filter((d) => d.day <= manila() && (d.starts_at || d.holiday || d.entries.length))
  const date = (d) => new Date(`${d.day}T00:00:00`).toLocaleDateString('en-PH', { weekday: 'short', month: 'short', day: 'numeric' })
  const counted = (d) => d.entries.filter((t) => !t.void)
  const status = (d) => <Show when={dayStatus(d)}>{(s) => (s()[1] ? <Badge tone={s()[1]}>{s()[0]}</Badge> : <span class="text-sm text-muted">{s()[0]}</span>)}</Show>
  const times = (d, side) => (
    <For each={counted(d)}>
      {(t) => {
        const time = side === 'in' ? t.time_in : t.time_out
        return (
          <span class="flex items-start gap-2" classList={{ 'min-h-11': t.has_in_photo || t.has_out_photo }}>
            <Photo entry={t} side={side} />
            <span class="whitespace-nowrap">{time ? clockTime(time) : ''}</span>
          </span>
        )
      }}
    </For>
  )
  return (
    <Show when={shown().length} fallback={<p class="panel p-4 text-muted">Nothing recorded in this cutoff yet.</p>}>
      <DataTable
        csv="time-record"
        rows={shown()}
        onSelect={props.onSelect}
        selectLabel={props.selectLabel}
        columns={[
          { label: 'Date', cell: (d) => <span class="whitespace-nowrap">{date(d)}</span> },
          { label: 'Time in', cell: (d) => times(d, 'in') },
          { label: 'Time out', cell: (d) => times(d, 'out') },
          { label: 'Late', cell: (d) => duration(d.late) },
          { label: 'Undertime', cell: (d) => duration(d.undertime) },
          { label: 'Overtime', cell: (d) => <>{duration(d.overtime)}<Show when={d.overtime}><span class="block text-xs text-muted">{approvedText(d)}</span></Show></> },
          { label: 'Status', cell: (d) => <span class="flex flex-wrap gap-1">{status(d)}<Show when={d.entries.some((t) => t.edited_by)}><Badge>Edited by HR</Badge></Show></span> },
        ]}
        mobile={(d) => (
          <>
            <span class="flex items-start justify-between gap-3">
              <span class="font-medium">{date(d)}</span>
              {status(d)}
            </span>
            <For each={counted(d)}>
              {(t) => <span class="block text-sm tabular-nums">{clockTime(t.time_in)} to {t.time_out ? `${clockTime(t.time_out)}${nextDay(t)}` : 'no time out yet'}</span>}
            </For>
            <Show when={d.late || d.undertime || d.overtime}>
              <span class="block text-sm text-muted">
                {[d.late && `Late ${duration(d.late)}`, d.undertime && `Undertime ${duration(d.undertime)}`, d.overtime && `Overtime ${duration(d.overtime)} (${approvedText(d).toLowerCase()})`].filter(Boolean).join(', ')}
              </span>
            </Show>
          </>
        )}
      />
    </Show>
  )
}

/** One entry with its photos and any change HR made. */
export function EntryDetail(props) {
  const t = props.entry
  return (
    <div class="text-sm">
      <p class="mb-2 font-medium tabular-nums" classList={{ 'text-muted line-through': t.void }}>
        {clockTime(t.time_in)} to {t.time_out ? `${clockTime(t.time_out)}${nextDay(t)}` : 'no time out'}
      </p>
      <div class="grid grid-cols-2 gap-3">
        <div><p class="mb-1 text-xs text-muted">Time in</p><Photo entry={t} side="in" large /></div>
        <div><p class="mb-1 text-xs text-muted">Time out</p><Photo entry={t} side="out" large /></div>
      </div>
      <Show when={t.edited_by}>
        <p class="mt-2 text-muted">{t.void ? 'Removed' : 'Edited'} by {t.edited_by}. {t.edit_reason}</p>
      </Show>
    </div>
  )
}

import { For, Show } from 'solid-js'
import { Badge, DataTable, when } from '../../components/ui'
import { creditsLeft, LEAVE_STATUSES, leaveDates, leaveLength, leaveTone } from '../../lib/hr'

export const LeaveStatus = (props) => <Badge tone={leaveTone(props.status)}>{LEAVE_STATUSES[props.status]}</Badge>

/** Days given, used and left per kind of leave. `action` adds a last column. */
export function Credits(props) {
  // The action needs the room on a phone.
  const extra = () => ({ 'max-sm:hidden': !!props.action })
  return (
    <div class="panel mb-6 overflow-x-auto">
      <table class="w-full text-left text-sm tabular-nums">
        <thead class="border-b border-line text-muted">
          <tr>
            <For each={['Leave', 'Days', 'Used', 'Pending', 'Left']}>{(l) => <th class="px-3 py-2 font-medium sm:px-4" classList={l === 'Used' || l === 'Pending' ? extra() : {}}>{l}</th>}</For>
            <Show when={props.action}><th class="px-3 py-2"><span class="sr-only">Actions</span></th></Show>
          </tr>
        </thead>
        <tbody class="divide-y divide-line">
          <For each={props.credits}>
            {(c) => (
              <tr>
                <td class="px-3 py-2 sm:px-4">{c.name}</td>
                <td class="px-3 py-2 sm:px-4">{c.days + c.carried}<Show when={c.carried}><span class="block text-xs text-muted">{c.carried} carried over</span></Show></td>
                <td class="px-3 py-2 sm:px-4" classList={extra()}>{c.used || ''}</td>
                <td class="px-3 py-2 sm:px-4" classList={extra()}>{c.pending || ''}</td>
                <td class="px-3 py-2 font-medium sm:px-4">{creditsLeft(c)}</td>
                <Show when={props.action}><td class="px-3 py-1 text-right">{props.action(c)}</td></Show>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  )
}

/** Requests of one employee. */
export function Requests(props) {
  return (
    <Show when={props.rows.length} fallback={<p class="panel p-4 text-muted">No leave filed yet.</p>}>
      <DataTable
        csv="leave"
        rows={props.rows}
        onSelect={props.onSelect}
        selectLabel="Details"
        columns={[
          { label: 'Leave', cell: (r) => <span class="font-medium">{r.type_name}</span> },
          { label: 'Dates', cell: leaveDates },
          { label: 'Length', cell: leaveLength },
          { label: 'Status', cell: (r) => <LeaveStatus status={r.status} /> },
        ]}
        mobile={(r) => (
          <>
            <span class="flex items-start justify-between gap-3"><span class="font-medium">{r.type_name}</span><LeaveStatus status={r.status} /></span>
            <span class="block text-sm">{leaveDates(r)}</span>
            <span class="block text-sm text-muted">{leaveLength(r)}</span>
          </>
        )}
      />
    </Show>
  )
}

export function LeaveDetail(props) {
  const r = () => props.request
  return (
    <dl class="divide-y divide-line text-sm">
      <For
        each={[
          ['Leave', r().type_name],
          ['Dates', leaveDates(r())],
          ['Length', leaveLength(r())],
          ['Reason', r().reason],
          ['Filed', when(r().filed_at)],
          ['Status', <LeaveStatus status={r().status} />],
          ['Decided', r().decided_by && `${r().decided_by}, ${when(r().decided_at)}`],
          ['Note', r().note],
          ['Proof', r().has_proof ? <a href={`/api/leave/${r().id}/proof`} target="_blank" rel="noopener" class="underline underline-offset-2">Open attached file</a> : r().leave_type === 'sick' && 'No medical certificate attached'],
        ].filter(([, value]) => value)}
      >
        {([label, value]) => (
          <div class="grid grid-cols-[5.5rem_1fr] gap-3 py-2">
            <dt class="text-muted">{label}</dt>
            <dd class="break-words">{value}</dd>
          </div>
        )}
      </For>
    </dl>
  )
}

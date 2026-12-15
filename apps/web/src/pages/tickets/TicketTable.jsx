import { useNavigate } from '@solidjs/router'
import { Badge, DataTable, formatDate, manila, when } from '../../components/ui'
import { DEPARTMENTS, PRIORITIES, priorityTone, TICKET_STATUSES, ticketRef, ticketTone } from '../../lib/tickets'

export const Status = (props) => <Badge tone={ticketTone(props.status)}>{TICKET_STATUSES[props.status]}</Badge>
export const Priority = (props) => <span classList={{ 'text-danger': priorityTone(props.priority) === 'danger', 'text-warn': priorityTone(props.priority) === 'warn' }}>{PRIORITIES[props.priority]}</span>

export default function TicketTable(props) {
  const navigate = useNavigate()
  return (
    <DataTable
      csv="tickets"
      load={props.load}
      sort={props.sort}
      onSort={props.onSort}
      rows={props.rows}
      onSelect={(t) => navigate(`/tickets/${t.id}`)}
      selectLabel="Open"
      columns={[
        { label: 'Ticket', sort: 'ticket', cell: (t) => <><span class="font-medium">{t.category}</span><span class="block font-mono text-xs text-muted">{ticketRef(t.id)}</span></> },
        { label: 'Location', sort: 'location', cell: (t) => t.location },
        ...(props.department ? [{ label: 'Department', sort: 'department', cell: (t) => DEPARTMENTS[t.department] }] : []),
        { label: 'Priority', sort: 'priority', cell: (t) => <Priority priority={t.priority} /> },
        ...(props.queue ? [{ label: 'Filed by', sort: 'filed_by', cell: (t) => t.filed_by }] : []),
        { label: 'Assigned to', sort: 'assigned_to', cell: (t) => t.assigned_to ?? 'Nobody yet' },
        { label: 'Filed', sort: 'filed', cell: (t) => <span class="whitespace-nowrap">{formatDate(manila(t.created_at))}</span> },
        { label: 'Status', sort: 'status', cell: (t) => <Status status={t.status} /> },
      ]}
      mobile={(t) => (
        <>
          <span class="flex items-start justify-between gap-3"><span class="font-medium">{t.category}, {t.location}</span><Status status={t.status} /></span>
          <span class="block truncate text-sm">{t.description}</span>
          <span class="block text-sm text-muted"><span class="font-mono">{ticketRef(t.id)}</span>, <Priority priority={t.priority} />, {when(t.created_at)}</span>
        </>
      )}
    />
  )
}

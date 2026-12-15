import { Plus } from 'lucide-solid'
import { createResource, createSignal, Show } from 'solid-js'
import { Async, createAction, DataTable, Drawer, Field, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { can } from '../../lib/session'

function RoomForm(props) {
  const room = props.room
  const { busy, error, run } = createAction()
  const done = (ok) => ok && props.onSaved()
  const submit = (e) => {
    e.preventDefault()
    const body = { name: new FormData(e.currentTarget).get('name') }
    run(() => (room ? api(`/setup/rooms/${room.id}`, { method: 'PUT', body }) : api('/setup/rooms', { method: 'POST', body }))).then(done)
  }
  const remove = () => confirm(`Delete ${room.name}?`) && run(() => api(`/setup/rooms/${room.id}`, { method: 'DELETE' })).then(done)
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Room name" hint="For example Room 204 or Science Laboratory.">
        <input class="input" name="name" value={room?.name ?? ''} required maxlength="60" />
      </Field>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{room ? 'Save changes' : 'Add room'}</button>
        <Show when={room}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button>
        </Show>
      </div>
    </form>
  )
}

export default function Rooms() {
  const [data, { refetch }] = createResource(() => api('/setup/lookups'))
  const [editing, setEditing] = createSignal(null)
  const manage = can('setup.manage') || can('setup.schedule')
  return (
    <>
      <PageHeader title="Rooms">
        <Show when={manage}>
          <button class="btn btn-primary" onClick={() => setEditing({})}><Plus size={16} /> New room</button>
        </Show>
      </PageHeader>
      <Async resource={data} refetch={refetch} rows={(d) => d.rooms} empty="No rooms yet. Rooms are optional, but adding them lets the schedule catch double-booked rooms.">
        {(rows) => (
          <DataTable
            csv="rooms"
            rows={rows()}
            onSelect={manage ? (room) => setEditing({ room }) : undefined}
            columns={[{ label: 'Room', cell: (r) => r.name }]}
            mobile={(r) => <span class="font-medium">{r.name}</span>}
          />
        )}
      </Async>
      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.room ? 'Edit room' : 'New room'}>
        <RoomForm room={editing().room} onSaved={() => { refetch(); setEditing(null) }} />
      </Drawer>
    </>
  )
}

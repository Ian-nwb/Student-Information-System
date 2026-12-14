import { useNavigate } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, createAction, Drawer, Field, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { DEPARTMENTS, PRIORITIES } from '../../lib/tickets'
import TicketTable from './TicketTable'
import Loading from '../../components/Loading'

function TicketForm() {
  const navigate = useNavigate()
  const [options] = createResource(() => api('/tickets/options'))
  const [department, setDepartment] = createSignal('')
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    if (!form.get('file').size) form.delete('file')
    let id
    run(async () => ({ id } = await api('/tickets', { method: 'POST', form }))).then((ok) => ok && navigate(`/tickets/${id}`))
  }
  return (
    <Show when={!options.error} fallback={<p class="text-danger" role="alert">{options.error.message}</p>}>
      <Show when={options.latest} fallback={<Loading />}>
        <form class="space-y-4" onSubmit={submit}>
          <Field label="Department" hint="Maintenance for rooms and facilities. IT for computers, internet and accounts.">
            <select class="input" name="department" required onChange={(e) => setDepartment(e.currentTarget.value)}>
              <option value="">Choose</option>
              <For each={Object.entries(DEPARTMENTS)}>{([v, l]) => <option value={v}>{l}</option>}</For>
            </select>
          </Field>
          <Field label="Category">
            <select class="input" name="category" required disabled={!department()}>
              <option value="">{department() ? 'Choose' : 'Choose a department first'}</option>
              <For each={options.latest.categories[department()]}>{(c) => <option>{c}</option>}</For>
            </select>
          </Field>
          <Field label="Location" hint="Building and room">
            <input class="input" name="location" required minlength="2" maxlength="120" list="rooms" autocomplete="off" />
          </Field>
          <datalist id="rooms"><For each={options.latest.rooms}>{(r) => <option value={r} />}</For></datalist>
          <Field label="Priority" hint="Urgent is for danger or a class that cannot go on.">
            <select class="input" name="priority"><For each={Object.entries(PRIORITIES)}>{([v, l]) => <option value={v} selected={v === 'normal'}>{l}</option>}</For></select>
          </Field>
          <Field label="What is wrong"><textarea class="input py-2" name="body" rows="4" required minlength="5" maxlength="2000" /></Field>
          <Field label="Photo (optional)" hint="JPG or PNG up to 10 MB."><input class="input py-2" type="file" name="file" accept="image/jpeg,image/png" /></Field>
          <Message tone="danger">{error()}</Message>
          <button class="btn btn-primary" disabled={busy()}>File ticket</button>
        </form>
      </Show>
    </Show>
  )
}

export default function MyTickets() {
  const [tickets, { refetch }] = createResource(() => api('/my/tickets'))
  const [adding, setAdding] = createSignal(false)
  return (
    <>
      <PageHeader title="My tickets"><button class="btn btn-primary" onClick={() => setAdding(true)}>File a ticket</button></PageHeader>
      <Async resource={tickets} refetch={refetch} empty="You have not filed a ticket. Use one to report something broken or ask IT for help.">
        {(rows) => <TicketTable rows={rows()} department />}
      </Async>
      <Drawer open={adding()} onClose={() => setAdding(false)} title="File a ticket"><TicketForm /></Drawer>
    </>
  )
}

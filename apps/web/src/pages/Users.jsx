import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, DataTable, Drawer, Field, Message, PageHeader, Pager } from '../components/ui'
import { api } from '../lib/api'
import { hasRole, me } from '../lib/session'

function InviteResult(props) {
  return (
    <div class="space-y-3">
      <Show
        when={!props.invite.email_sent}
        fallback={<Message tone="ok">A set-password link was emailed to {props.email}.</Message>}
      >
        <Message>The email could not be sent. Give this one-time link to {props.email}. It expires in 48 hours.</Message>
        <input class="input font-mono" readOnly value={props.invite.link} aria-label="Set-password link" onFocus={(e) => e.currentTarget.select()} />
        <button class="btn" onClick={() => navigator.clipboard.writeText(props.invite.link)}>Copy link</button>
      </Show>
    </div>
  )
}

function UserForm(props) {
  const user = props.user
  const self = user?.id === me().id
  const [error, setError] = createSignal('')
  const [busy, setBusy] = createSignal(false)
  const [invite, setInvite] = createSignal(null)
  const [email, setEmail] = createSignal(user?.email ?? user?.full_name ?? '')

  async function run(action) {
    setBusy(true)
    setError('')
    try {
      await action()
    } catch (e) {
      setError(e.message)
    } finally {
      setBusy(false)
    }
  }

  function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    const body = {
      full_name: form.get('full_name'),
      // Disabled checkboxes are not submitted, so keep your own roles as they are.
      roles: self ? user.roles : form.getAll('roles'),
    }
    run(async () => {
      if (user) {
        const email = form.get('email')
        const changed = email && email !== user.email
        if (changed && !confirm(`Change the email to ${email}? The current password stops working and a new link goes to that address.`)) return
        const link = await api(`/users/${user.id}`, { method: 'PUT', body: { ...body, active: self || form.has('active'), email: changed ? email : null } })
        if (link) {
          setEmail(email)
          setInvite(link)
        }
        props.onSaved(!link)
      } else {
        setEmail(form.get('email'))
        setInvite(await api('/users', { method: 'POST', body: { ...body, email: form.get('email') } }))
        props.onSaved(false)
      }
    })
  }

  const reset = () => {
    if (!confirm(`Reset the password of ${user.full_name}? Their current password stops working.`)) return
    run(async () => setInvite(await api(`/users/${user.id}/reset-password`, { method: 'POST' })))
  }

  return (
    <Show when={!invite()} fallback={<InviteResult invite={invite()} email={email()} />}>
      <form class="space-y-4" onSubmit={submit}>
        <Message tone="danger">{error()}</Message>
        <Field label="Full name">
          <input class="input" name="full_name" value={user?.full_name ?? ''} minlength="2" required />
        </Field>
        <Field label="Email">
          <input class="input" name="email" type="email" value={user?.email ?? ''} disabled={self} required={!user || !!user.email} />
        </Field>
        <fieldset disabled={self}>
          <legend class="mb-1 text-sm font-medium">Roles</legend>
          <For each={props.roles}>
            {(role) => (
              <label class="flex min-h-11 items-center gap-3 md:min-h-8">
                <input
                  type="checkbox"
                  name="roles"
                  value={role.key}
                  class="size-4 accent-accent"
                  checked={user?.roles.includes(role.key)}
                  disabled={role.key === 'superadmin' && !hasRole('superadmin')}
                />
                {role.name}
              </label>
            )}
          </For>
        </fieldset>
        <Show when={user}>
          <label class="flex min-h-11 items-center gap-3">
            <input type="checkbox" name="active" class="size-4 accent-accent" checked={user.active} disabled={self} />
            Account is active
          </label>
        </Show>
        <div class="flex flex-wrap gap-2">
          <button class="btn btn-primary" disabled={busy()}>{user ? 'Save changes' : 'Create user'}</button>
          <Show when={user && !self}>
            <button type="button" class="btn btn-danger" disabled={busy()} onClick={reset}>Reset password</button>
          </Show>
        </div>
      </form>
    </Show>
  )
}

export default function UsersPage() {
  const [query, setQuery] = createSignal({ q: '', role: '', sort: '', page: 1 })
  const load = (p) => api(`/users?${new URLSearchParams(p)}`)
  const [users, { refetch }] = createResource(query, load)
  const [roles] = createResource(() => api('/roles'))
  const [editing, setEditing] = createSignal(null) // null: closed, {user}: open

  const roleList = (u) => u.role_names.join(', ')
  const status = (u) => <Badge tone={u.active ? 'ok' : 'danger'}>{u.active ? 'Active' : 'Deactivated'}</Badge>

  let timer
  const search = (q) => {
    clearTimeout(timer)
    timer = setTimeout(() => setQuery({ ...query(), q, page: 1 }), 250)
  }

  return (
    <>
      <PageHeader title="Users">
        <button class="btn btn-primary" onClick={() => setEditing({})}>
          <Plus size={16} /> New user
        </button>
      </PageHeader>
      <div class="mb-3 grid gap-2 sm:grid-cols-[1fr_14rem]">
        <input class="input" type="search" placeholder="Search name or email" aria-label="Search users" onInput={(e) => search(e.currentTarget.value)} />
        <select class="input" aria-label="Filter by role" onChange={(e) => setQuery({ ...query(), role: e.currentTarget.value, page: 1 })}>
          <option value="">All roles</option>
          <For each={roles.latest}>{(r) => <option value={r.key}>{r.name}</option>}</For>
        </select>
      </div>

      <Async resource={users} refetch={refetch} rows={(d) => d.rows} empty="No users match these filters.">
        {(rows) => (
          <>
            <DataTable
              csv="users"
              load={(page) => load({ ...query(), page })}
              sort={query().sort}
              onSort={(sort) => setQuery({ ...query(), sort, page: 1 })}
              rows={rows()}
              onSelect={(user) => setEditing({ user })}
              columns={[
                { label: 'Name', sort: 'name', cell: (u) => u.full_name },
                { label: 'Email', sort: 'email', cell: (u) => u.email ?? <span class="text-muted">None</span> },
                { label: 'Roles', cell: roleList },
                { label: 'Status', sort: 'status', cell: status },
              ]}
              mobile={(u) => (
                <>
                  <span class="flex items-center justify-between gap-2">
                    <span class="font-medium">{u.full_name}</span> {status(u)}
                  </span>
                  <span class="block text-sm break-all text-muted">{u.email ?? 'No email'}</span>
                  <span class="block text-sm">{roleList(u)}</span>
                </>
              )}
            />
            <Pager page={query().page} total={users.latest.total} size={users.latest.page_size} onPage={(page) => setQuery({ ...query(), page })} />
          </>
        )}
      </Async>

      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.user ? 'Edit user' : 'New user'}>
        <UserForm
          user={editing().user}
          roles={roles.latest ?? []}
          onSaved={(close) => {
            refetch()
            if (close) setEditing(null)
          }}
        />
      </Drawer>
    </>
  )
}

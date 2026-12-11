import { createResource, For } from 'solid-js'
import { Async, Badge, PageHeader, when } from '../components/ui'
import { api } from '../lib/api'

export default function Notifications() {
  const [items, { refetch }] = createResource(() => api('/notifications'))
  async function markRead() {
    await api('/notifications/read', { method: 'POST' })
    refetch()
  }
  return (
    <>
      <PageHeader title="Notifications">
        <button class="btn" disabled={!items.latest?.some((n) => !n.read_at)} onClick={markRead}>
          Mark all as read
        </button>
      </PageHeader>
      <Async resource={items} refetch={refetch} empty="No notifications yet.">
        {(rows) => (
          <ul class="panel divide-y divide-line">
            <For each={rows()}>
              {(n) => (
                <li class="px-4 py-3">
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-medium">{n.title}</span>
                    {!n.read_at && <Badge tone="ok">New</Badge>}
                  </div>
                  <p class="text-sm">{n.body}</p>
                  <p class="text-xs text-muted">{when(n.created_at)}</p>
                </li>
              )}
            </For>
          </ul>
        )}
      </Async>
    </>
  )
}

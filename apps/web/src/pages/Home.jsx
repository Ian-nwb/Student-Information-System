import { A } from '@solidjs/router'
import { For, Show } from 'solid-js'
import { PageHeader } from '../components/ui'
import { can, hasRole, me, STAFF } from '../lib/session'
import Dashboard from './reports/Dashboard'
import { LatestAnnouncements } from './learning/Announcements'
import MyStudents from './MyStudents'

export default function Home() {
  const family = () => hasRole('student') || hasRole('parent')
  return (
    <>
      <PageHeader title={family() ? (hasRole('parent') ? 'My children' : 'My enrollment') : 'Home'}>
        <Show when={STAFF.some(hasRole)}><A href="/my/time-record" class="btn btn-primary">Time in or out</A></Show>
        <A href="/notifications" class="btn">View notifications</A>
      </PageHeader>
      <Show
        when={!family()}
        fallback={<MyStudents />}
      >
        <Show when={!can('dashboard.view')} fallback={<Dashboard />}>
        <dl class="panel divide-y divide-line text-sm">
          <For each={[['Name', me().full_name], ['Email', me().email], ['Roles', me().role_names.join(', ')]]}>
            {([label, value]) => (
              <div class="grid grid-cols-[6rem_1fr] gap-3 px-4 py-3">
                <dt class="text-muted">{label}</dt>
                <dd class="break-words">{value}</dd>
              </div>
            )}
          </For>
        </dl>
        </Show>
      </Show>
      <LatestAnnouncements />
    </>
  )
}

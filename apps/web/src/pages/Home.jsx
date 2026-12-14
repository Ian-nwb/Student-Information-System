import { A } from '@solidjs/router'
import { Show } from 'solid-js'
import { PageHeader } from '../components/ui'
import { can, hasRole, me } from '../lib/session'
import Dashboard from './reports/Dashboard'
import { LatestAnnouncements } from './learning/Announcements'
import MyStudents from './MyStudents'
import StaffHome from './StaffHome'

export default function Home() {
  const family = () => hasRole('student') || hasRole('parent')
  return (
    <>
      <PageHeader title={family() ? (hasRole('parent') ? 'My children' : 'My enrollment') : me().full_name}>
        <Show when={can('dashboard.view')}><A href="/my/time-record" class="btn btn-primary">Time in or out</A></Show>
        <A href="/notifications" class="btn">View notifications</A>
      </PageHeader>
      <Show
        when={!family()}
        fallback={<MyStudents />}
      >
        <Show when={!can('dashboard.view')} fallback={<Dashboard />}><StaffHome /></Show>
      </Show>
      <LatestAnnouncements />
    </>
  )
}

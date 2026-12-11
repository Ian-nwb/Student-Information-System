import { A } from '@solidjs/router'
import { For } from 'solid-js'
import { PageHeader } from '../components/ui'
import { me } from '../lib/session'

export default function Home() {
  return (
    <>
      <PageHeader title="Home">
        <A href="/notifications" class="btn">View notifications</A>
      </PageHeader>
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
    </>
  )
}

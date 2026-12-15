import { createResource, Show } from 'solid-js'
import { FormPage } from '../components/Front'
import Loading from '../components/Loading'
import PrivacyText from '../components/PrivacyText'
import { formatDate, Message } from '../components/ui'
import { api } from '../lib/api'
import { draftNotice } from '../lib/privacy'
import { school } from '../lib/session'

/** The full notice behind every consent box. */
export default function Privacy() {
  const [notice] = createResource(() => api('/public/privacy'))
  return (
    <FormPage title="Privacy notice">
      <Show when={notice.error}><Message tone="danger">{notice.error.message}</Message></Show>
      <Show when={!notice.error && !notice.latest}><Loading /></Show>
      <Show when={!notice.error && notice.latest}>
        <p class="mb-4 text-sm text-muted">
          {notice.latest.approved_on ? `In effect since ${formatDate(notice.latest.approved_on)}.` : 'Draft. The school has not approved this notice yet.'}
        </p>
        <PrivacyText text={notice.latest.notice || draftNotice(school())} />
      </Show>
    </FormPage>
  )
}

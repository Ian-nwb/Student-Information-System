import { For } from 'solid-js'
import { hasRole, loginAs } from '../lib/session'

const ROLES = ['student', 'parent', 'faculty', 'registrar', 'cashier', 'hr', 'maintenance', 'it', 'admin', 'owner', 'superadmin']

function Switcher() {
  return (
    <select
      class="input w-auto text-ink"
      aria-label="Development: view as role"
      onChange={async (e) => {
        await loginAs(e.currentTarget.value)
        location.assign('/')
      }}
    >
      <For each={ROLES}>
        {(role) => <option value={role} selected={hasRole(role)}>{role}</option>}
      </For>
    </select>
  )
}

/** Development builds only: view the app as any role. Other builds drop the switcher. */
export default import.meta.env.MODE === 'devbypass' ? Switcher : () => null

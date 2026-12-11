import { For, Show } from 'solid-js'
import { children, selectChild, selectedChild } from '../lib/children'

/** For parents of more than one child: picks whose records the pages show. */
export default function ChildSwitcher() {
  return (
    <Show when={(children.latest?.length ?? 0) > 1}>
      <div class="flex items-center gap-3 border-b border-line bg-surface px-3 py-2 lg:px-6 print:hidden">
        <label for="child-switcher" class="text-sm text-muted">Viewing</label>
        <select
          id="child-switcher"
          class="input max-w-xs flex-1 font-medium"
          onChange={(e) => selectChild(Number(e.currentTarget.value))}
        >
          <For each={children.latest}>
            {(c) => <option value={c.id} selected={c.id === selectedChild()?.id}>{c.name}</option>}
          </For>
        </select>
      </div>
    </Show>
  )
}

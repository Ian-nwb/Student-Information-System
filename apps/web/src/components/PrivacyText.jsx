import { For, Match, Switch } from 'solid-js'
import { noticeBlocks } from '../lib/privacy'

export default function PrivacyText(props) {
  return (
    <For each={noticeBlocks(props.text)}>
      {(b) => (
        <Switch>
          <Match when={b.heading}><h2 class="mt-6 mb-2 text-lg font-semibold">{b.heading}</h2></Match>
          <Match when={b.items}>
            <ul class="my-2 list-disc space-y-1 pl-5"><For each={b.items}>{(i) => <li>{i}</li>}</For></ul>
          </Match>
          <Match when={b.text}><p class="my-2">{b.text}</p></Match>
        </Switch>
      )}
    </For>
  )
}

/** Opens beside the form, so nothing typed is lost. */
export const PrivacyLink = () => (
  <a href="/privacy" target="_blank" rel="noopener" class="underline underline-offset-2">Read the privacy notice</a>
)

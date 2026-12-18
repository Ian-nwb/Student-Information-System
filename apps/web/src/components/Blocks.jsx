import { For, Match, Switch } from 'solid-js'

/**
 * Text as the school wrote it: a blank line starts a new paragraph, a line
 * starting with "## " is a heading and "- " a list item.
 */
export function parseText(text) {
  const parts = []
  for (const line of text.split('\n')) {
    const last = parts.at(-1)
    if (!line.trim()) {
      if (last) last.closed = true
    } else if (line.startsWith('## ')) {
      parts.push({ kind: 'heading', text: line.slice(3).trim(), closed: true })
    } else if (/^[-*] /.test(line)) {
      if (last?.kind === 'list' && !last.closed) last.items.push(line.slice(2).trim())
      else parts.push({ kind: 'list', items: [line.slice(2).trim()] })
    } else if (last?.kind === 'paragraph' && !last.closed) {
      last.text += `\n${line.trim()}`
    } else {
      parts.push({ kind: 'paragraph', text: line.trim() })
    }
  }
  return parts
}

/** Web addresses in the text become links. */
function Linked(props) {
  const pieces = () => props.text.split(/(https?:\/\/[^\s<>"]+[^\s<>".,;:!?)])/)
  return (
    <For each={pieces()}>
      {(piece, i) => (i() % 2 ? <a href={piece} class="break-all text-accent underline" rel="noopener noreferrer" target="_blank">{piece}</a> : piece)}
    </For>
  )
}

function Text(props) {
  return (
    <For each={parseText(props.text)}>
      {(part) => (
        <Switch>
          <Match when={part.kind === 'heading'}><h3 class="mt-6 text-lg font-semibold text-balance first:mt-0">{part.text}</h3></Match>
          <Match when={part.kind === 'list'}>
            <ul class="mt-3 list-disc space-y-1 pl-5 first:mt-0">
              <For each={part.items}>{(item) => <li><Linked text={item} /></li>}</For>
            </ul>
          </Match>
          <Match when={part.kind === 'paragraph'}><p class="mt-3 whitespace-pre-line first:mt-0"><Linked text={part.text} /></p></Match>
        </Switch>
      )}
    </For>
  )
}

/** The text and photos of a public page, in order. */
export default function Blocks(props) {
  return (
    <div class="max-w-prose leading-relaxed">
      <For each={props.blocks}>
        {(block) => (
          <div class="mt-5 first:mt-0">
            <Switch>
              <Match when={block.type === 'text'}><Text text={block.text} /></Match>
              <Match when={block.type === 'image' && block.url}>
                <figure>
                  <img src={block.url} alt={block.caption ?? ''} loading="lazy" class="w-full rounded-md border border-line bg-canvas object-cover" />
                  {block.caption && <figcaption class="mt-1.5 text-sm text-muted">{block.caption}</figcaption>}
                </figure>
              </Match>
            </Switch>
          </div>
        )}
      </For>
    </div>
  )
}

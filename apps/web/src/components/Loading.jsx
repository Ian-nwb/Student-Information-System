import Seal from './Seal'

/**
 * The school's logo, or its seal, with a ring turning around it. It waits a
 * moment before showing, so a page that loads at once does not flash it.
 */
export default function Loading(props) {
  return (
    <div role="status" class={`loading flex items-center justify-center ${props.small ? 'py-4' : 'py-14'}`}>
      <span class="relative inline-flex">
        <Seal class={props.small ? 'size-9' : 'size-16'} />
        <svg viewBox="0 0 100 100" class="loading-ring absolute -inset-[16%] size-[132%]" aria-hidden="true">
          <circle cx="50" cy="50" r="46" fill="none" stroke="var(--color-line)" stroke-width="4" />
          <path d="M50 4 A46 46 0 0 1 96 50" fill="none" stroke="var(--color-accent)" stroke-width="4" stroke-linecap="round" />
          <path d="M50 96 A46 46 0 0 1 4 50" fill="none" stroke="var(--color-second)" stroke-width="4" stroke-linecap="round" />
        </svg>
      </span>
      <span class="sr-only">Loading</span>
    </div>
  )
}

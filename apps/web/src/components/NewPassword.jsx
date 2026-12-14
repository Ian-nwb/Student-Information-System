import { Field } from './ui'

/** The new password, typed twice. */
export function NewPasswordFields() {
  return (
    <>
      <Field label="New password" hint="10 characters or more.">
        <input class="input" name="password" type="password" autocomplete="new-password" minlength="10" maxlength="72" required />
      </Field>
      <Field label="Repeat new password">
        <input class="input" name="confirm" type="password" autocomplete="new-password" required />
      </Field>
    </>
  )
}

/** The new password of a form, if it was typed the same twice. */
export function newPassword(form) {
  const f = new FormData(form)
  if (f.get('password') !== f.get('confirm')) throw new Error('The two passwords do not match')
  return f.get('password')
}

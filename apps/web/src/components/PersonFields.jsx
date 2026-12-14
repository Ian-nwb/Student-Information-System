import { Field } from './ui'

/** The student's own details, on the application and when the Registrar corrects them. `values` fills them in. */
export function StudentFields(props) {
  const v = (name) => props.values?.[name] ?? ''
  return (
    <>
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label="Last name"><input class="input" name="last_name" required maxlength="60" autocomplete="family-name" value={v('last_name')} /></Field>
        <Field label="First name"><input class="input" name="first_name" required maxlength="60" autocomplete="given-name" value={v('first_name')} /></Field>
        <Field label="Middle name"><input class="input" name="middle_name" maxlength="60" autocomplete="additional-name" value={v('middle_name')} /></Field>
        <Field label="Suffix" hint="Jr., III. Leave blank if none."><input class="input" name="suffix" maxlength="10" value={v('suffix')} /></Field>
        <Field label="Sex">
          <select class="input" name="sex" required>
            <option value="">Choose</option>
            <option value="female" selected={v('sex') === 'female'}>Female</option>
            <option value="male" selected={v('sex') === 'male'}>Male</option>
          </select>
        </Field>
        <Field label="Birthdate"><input class="input" name="birthdate" type="date" required value={v('birthdate')} /></Field>
        <Field label="LRN" hint="12-digit Learner Reference Number. Leave blank for Nursery and Kinder.">
          <input class="input font-mono" name="lrn" inputmode="numeric" pattern="[0-9]{12}" maxlength="12" value={v('lrn')} />
        </Field>
        <Field label="Student email" hint="Optional. Used for the student account.">
          <input class="input" name="student_email" type="email" maxlength="254" value={v('student_email')} />
        </Field>
      </div>
      <Field label="Home address"><input class="input" name="address" required minlength="5" maxlength="200" autocomplete="street-address" value={v('address')} /></Field>
    </>
  )
}

export function GuardianFields(props) {
  const v = (name) => props.values?.[name] ?? ''
  return (
    <div class="grid gap-4 sm:grid-cols-2">
      <Field label="Full name"><input class="input" name="guardian_name" required minlength="2" maxlength="120" autocomplete="name" value={v('guardian_name')} /></Field>
      <Field label="Relationship" hint="Mother, Father, Grandmother, Guardian">
        <input class="input" name="guardian_relationship" required minlength="2" maxlength="40" value={v('guardian_relationship')} />
      </Field>
      <Field label="Email"><input class="input" name="guardian_email" type="email" required maxlength="254" autocomplete="email" value={v('guardian_email')} /></Field>
      <Field label="Mobile number" hint="For example 0917 123 4567">
        <input class="input" name="guardian_phone" type="tel" required autocomplete="tel" value={v('guardian_phone')} />
      </Field>
    </div>
  )
}

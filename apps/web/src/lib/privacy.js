/**
 * A starting text for the school to correct and approve. It describes what the
 * system keeps; how long records stay and who answers requests is the school's call.
 * "## " starts a heading and "- " a list item.
 */
export const draftNotice = (school) => {
  const name = school.school_name
  const contact = [school.contact_email, school.contact_phone, school.address].filter(Boolean).join(', ')
  return `${name} collects and keeps personal information to enroll students, teach them and run the school. This notice says what we keep, why, who sees it, and what you can ask of us under the Data Privacy Act of 2012 (Republic Act No. 10173).

## What we collect

- Students: name, birthdate, sex, address, Learner Reference Number, previous school, enrollment documents such as the PSA birth certificate and report card, grades, attendance and requests for school records.
- Parents and guardians: name, relationship to the student, email address, mobile number and payments made.
- Employees: contact details, work schedule, time records with a photo, leave, government numbers and payroll.
- Graduates who request records: name, birthdate, student number, email address and mobile number.
- Everyone with an account: the date and network address of each sign-in.

## Why we use it

- To process enrollment, place students in classes and keep their academic records.
- To bill school fees, record payments and issue receipts.
- To report to the Department of Education and other government agencies as the law requires.
- To send notices about enrollment, grades, payments and school events.
- To pay employees and remit their contributions and taxes.
- To keep accounts secure.

## Who can see it

Parents see only their own children, and students only their own records. Teachers see the classes they handle. Other staff see only what their work needs. Changes to important records are logged.

We do not sell personal information. The companies that host the system, store its files and deliver its email process information for us. We share records with another school or a government agency when you ask for it or when the law requires it.

## How long we keep it

- Permanent academic records (Form 137) are kept for good, because graduates ask for them years later.
- Sign-in records are deleted after one year.
- Photos on employee time records are deleted after the period set by the school, at most one year.
- Other records are kept for as long as the school and the law need them.

## Your rights

You may ask to see the information we keep about you or your child, to correct it, and to get a copy of it. You may also object to how it is used, or ask us to delete or block information we no longer need. Some records cannot be deleted because the law requires us to keep them.

If you are not satisfied with our answer, you may file a complaint with the National Privacy Commission.

## Contact

Write to the Data Protection Officer of ${name}${contact ? `: ${contact}` : ''}.`
}

/** The text as blocks: { heading }, { items } or { text }. */
export function noticeBlocks(text) {
  const blocks = []
  for (const line of text.split('\n').map((l) => l.trim())) {
    if (!line) continue
    const last = blocks.at(-1)
    if (line.startsWith('## ')) blocks.push({ heading: line.slice(3) })
    else if (!line.startsWith('- ')) blocks.push({ text: line })
    else if (last?.items) last.items.push(line.slice(2))
    else blocks.push({ items: [line.slice(2)] })
  }
  return blocks
}

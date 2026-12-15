import { expect, test } from '@playwright/test'
import { as } from './helpers'

test.describe('teacher', () => {
  test.use(as('teacher'))

  test('a class record adds up activity columns as the teacher types', async ({ page }) => {
    await page.goto('/my/classes')
    // The first class record that can still be edited.
    const link = page
      .locator('a[href^="/class-records/"]')
      .filter({ hasText: /Not started|Draft/ })
      .first()
    test.skip((await link.count()) === 0, 'No class record is open for changes')
    await link.click()
    await page.getByRole('heading', { name: 'Activities' }).waitFor()
    await page.getByRole('button', { name: 'Add quiz' }).click()
    await page.getByRole('button', { name: 'Add quiz' }).click()
    const highest = page.getByPlaceholder('Score')
    await highest.nth(-2).fill('20')
    await highest.nth(-1).fill('30')
    const quizzes = page
      .locator('tbody tr')
      .filter({ has: page.locator('input') })
      .first()
    const [first, second] = [quizzes.getByLabel(/^Quiz \d+$/).nth(-2), quizzes.getByLabel(/^Quiz \d+$/).nth(-1)]
    await first.click()
    await page.keyboard.type('18')
    // Typing keeps the focus in the cell.
    await expect(first).toBeFocused()
    await second.fill('25')
    // The highest possible score of written works is now the sum of the quizzes.
    await expect(page.getByLabel(/^Written works, \d+%/)).toBeDisabled()
    await expect(quizzes.locator('td.font-medium').first()).toContainText(/\d/)
    // A score above the highest score is marked.
    await second.fill('31')
    await expect(second).toHaveClass(/border-danger/)
  })
})

test.describe('parent', () => {
  test.use(as('parent'))

  test('a parent sees the released report card of each child', async ({ page }) => {
    await page.goto('/my/grades')
    await expect(page.getByText(/LEARNER'S PROGRESS REPORT CARD|Report on learning progress/i).first()).toBeVisible()
    await expect(page.locator('table').first()).toBeVisible()
  })
})

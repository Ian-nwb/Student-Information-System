import { expect, test } from '@playwright/test'
import { as, column } from './helpers'

const sorted = (list, down) => {
  const copy = [...list].sort((a, b) => a.localeCompare(b, 'en-PH', { numeric: true, sensitivity: 'base' }))
  return down ? copy.reverse() : copy
}

test.describe('registrar', () => {
  test.use(as('registrar'))

  test('a list split into pages sorts by heading across pages', async ({ page }) => {
    await page.goto('/enrollment')
    await page.locator('table tbody tr').first().waitFor()
    const heading = page.getByRole('button', { name: 'Student', exact: true })
    await heading.click()
    await expect(page.locator('th[aria-sort="ascending"]')).toHaveCount(1)
    const up = await column(page, 1)
    expect(up).toEqual(sorted(up, false))
    await heading.click()
    await expect(page.locator('th[aria-sort="descending"]')).toHaveCount(1)
    const down = await column(page, 1)
    expect(down).toEqual(sorted(down, true))
    expect(down[0]).not.toEqual(up[0])
    // A third click goes back to the list's own order.
    await heading.click()
    await expect(page.locator('th[aria-sort]')).toHaveCount(0)
  })
})

test.describe('owner', () => {
  test.use(as('owner'))

  test('a school year picked on one page stays picked on the others', async ({ page }) => {
    await page.goto('/setup/sections')
    const year = page.locator('select[aria-label="School year"]')
    await year.waitFor()
    const other = await year.evaluate((s) => [...s.options].find((o) => !o.selected)?.value)
    test.skip(!other, 'The sample school has one school year')
    await year.selectOption(other)
    await expect(page.getByText('Showing school year')).toBeVisible()
    await page.goto('/setup/fees')
    await expect(page.locator('select[aria-label="School year"]')).toHaveValue(other)
    await page.getByRole('button', { name: 'Back to the current year' }).click()
    await expect(page.getByText('Showing school year')).toHaveCount(0)
  })
})

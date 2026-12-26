import { expect, it } from 'vitest'
import { pageList } from './documents'
import { moveStep } from './workflow'
import type { Step } from './types'
it('page ranges support reverse order and reject duplicates', () => {
  expect(pageList('3-1,4', 4)).toEqual([3, 2, 1, 4])
  expect(pageList('2,2', 5)).toEqual([])
  expect(pageList('3-400000', 4)).toEqual([])
})
it('drag or arrow ordering preserves all steps without mutating input', () => {
  const input: Step[] = ['convert', 'resize', 'compress'].map((tool) => ({
    enabled: true,
    action: { tool, options: {} },
  }))
  const out = moveStep(input, 0, 2)
  expect(out.map((x) => x.action.tool)).toEqual(['resize', 'compress', 'convert'])
  expect(input[0]?.action.tool).toBe('convert')
})

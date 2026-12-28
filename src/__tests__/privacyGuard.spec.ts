import { describe, expect, it } from 'vitest'
import {
  buildWatermarkText,
  filterPrivateRooms,
  parseVaultUnlockErrorCode,
  shouldHideNotification
} from '@/utils/privacyGuard'

describe('P1 隐私保险箱隐藏深度与水印', () => {
  const rooms = [
    { roomId: '1001', name: '普通群' },
    { roomId: '2002', name: '高敏会话' },
    { roomId: '3003', name: '另一个普通群' }
  ]
  const privateIds = new Set(['2002'])

  it('未解锁时隐私会话在会话列表中完全不可见', () => {
    expect(filterPrivateRooms(rooms, privateIds, false).map((r) => r.roomId)).toEqual(['1001', '3003'])
  })

  it('解锁后隐私会话可见', () => {
    expect(filterPrivateRooms(rooms, privateIds, true).map((r) => r.roomId)).toEqual(['1001', '2002', '3003'])
  })

  it('未解锁时通知栏必须隐藏隐私会话正文预览', () => {
    expect(shouldHideNotification('2002', privateIds, false)).toBe(true)
    expect(shouldHideNotification('1001', privateIds, false)).toBe(false)
    expect(shouldHideNotification('2002', privateIds, true)).toBe(false)
  })

  it('动态水印包含账号、设备短号与分钟级时间', () => {
    const text = buildWatermarkText('justwangweimin', 'A1B2C3', Date.UTC(2026, 11, 28, 3, 15, 42))
    expect(text).toContain('justw')
    expect(text).toContain('A1B2C3')
    expect(text).toContain('2026-12-28 03:15')
    expect(text).not.toContain('03:15:42')
  })

  it('解析锁定错误码并返回剩余锁定毫秒', () => {
    expect(parseVaultUnlockErrorCode('VAULT_LOCKED:58734')).toEqual({
      code: 'VAULT_LOCKED',
      lockRemainingMs: 58734
    })
    expect(parseVaultUnlockErrorCode(new Error('VAULT_WRONG_PASSWORD:0'))).toEqual({
      code: 'VAULT_WRONG_PASSWORD',
      lockRemainingMs: 0
    })
    expect(parseVaultUnlockErrorCode('other error')).toEqual({
      code: 'VAULT_UNLOCK_FAILED',
      lockRemainingMs: 0
    })
  })
})

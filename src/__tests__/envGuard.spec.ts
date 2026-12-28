import { describe, expect, it } from 'vitest'
import { canEnterSession, parseEnvPolicy, precheckSummaryLines, recorderWarningText } from '@/utils/envGuard'

describe('parseEnvPolicy', () => {
  it('解析策略快照中的 envGuard 与 clipboard 配置', () => {
    const policy = parseEnvPolicy(
      JSON.stringify({
        envGuard: { blockDebugger: false, blockProcesses: ['frida'], warnProcesses: ['obs'] },
        clipboard: { clearAfterSeconds: 15 }
      })
    )
    expect(policy.env).toEqual({
      blockDebugger: false,
      blockProcesses: ['frida'],
      warnProcesses: ['obs']
    })
    expect(policy.clipboard.clearAfterSeconds).toBe(15)
  })

  it('策略缺失或非法 JSON 时回退到安全默认值', () => {
    const fallback = parseEnvPolicy(null)
    expect(fallback.env.blockDebugger).toBe(true)
    expect(fallback.env.blockProcesses).toEqual([])
    expect(fallback.clipboard.clearAfterSeconds).toBe(30)
    expect(parseEnvPolicy('not-json{').clipboard.clearAfterSeconds).toBe(30)
  })

  it('clearAfterSeconds 非法时回退 30 秒', () => {
    const policy = parseEnvPolicy(JSON.stringify({ clipboard: { clearAfterSeconds: 'abc' } }))
    expect(policy.clipboard.clearAfterSeconds).toBe(30)
  })
})

describe('canEnterSession', () => {
  const base = {
    roomId: '200',
    vaultUnlocked: true,
    screenshotGuardSupported: true,
    clipboardClearSeconds: 30,
    checkedAt: 1
  }

  it('BLOCKED 一律禁入', () => {
    expect(canEnterSession({ ...base, level: 'BLOCKED', blockedBy: ['debugger:IsDebuggerPresent'], warns: [] })).toBe(
      false
    )
  })

  it('WARN 与 CLEAN 允许进入', () => {
    expect(canEnterSession({ ...base, level: 'WARN', blockedBy: [], warns: ['recorder:obs64.exe'] })).toBe(true)
    expect(canEnterSession({ ...base, level: 'CLEAN', blockedBy: [], warns: [] })).toBe(true)
  })
})

describe('precheckSummaryLines', () => {
  it('汇总风险与防护措施，不含「隐私」字样', () => {
    const lines = precheckSummaryLines({
      roomId: '200',
      level: 'WARN',
      blockedBy: [],
      warns: ['recorder:obs64.exe'],
      vaultUnlocked: false,
      screenshotGuardSupported: true,
      clipboardClearSeconds: 30,
      checkedAt: 1
    })
    expect(lines.some((l) => l.includes('obs64.exe'))).toBe(true)
    expect(lines.some((l) => l.includes('受保护会话尚未解锁'))).toBe(true)
    expect(lines.some((l) => l.includes('30 秒'))).toBe(true)
    for (const line of lines) {
      expect(line).not.toContain('隐私')
    }
  })

  it('无风险时给出中性提示', () => {
    const lines = precheckSummaryLines({
      roomId: '200',
      level: 'CLEAN',
      blockedBy: [],
      warns: [],
      vaultUnlocked: true,
      screenshotGuardSupported: true,
      clipboardClearSeconds: 30,
      checkedAt: 1
    })
    expect(lines[0]).toContain('未发现已知风险环境')
  })
})

describe('recorderWarningText', () => {
  it('有命中时返回警示文案，无命中返回 null', () => {
    expect(recorderWarningText(['obs64.exe'])).toContain('obs64.exe')
    expect(recorderWarningText([])).toBeNull()
  })
})

/** P2 环境对抗纯函数：策略解析、预检裁决与展示汇总。 */

export type EnvGuardPolicy = {
  blockDebugger: boolean
  blockProcesses: string[]
  warnProcesses: string[]
}

export type ClipboardPolicy = {
  clearAfterSeconds: number
}

export type ScreenshotPolicy = {
  /** 防截屏开关（Windows WDA / Android FLAG_SECURE 由策略驱动）。 */
  prevent: boolean
}

export type EnvVerdictReport = {
  level: 'CLEAN' | 'WARN' | 'BLOCKED'
  blockedBy: string[]
  warns: string[]
}

export type PrelightReport = EnvVerdictReport & {
  roomId: string
  vaultUnlocked: boolean
  screenshotGuardSupported: boolean
  clipboardClearSeconds: number
  checkedAt: number
}

/** 从策略快照 policyJson 中解析 P2 环境防护配置（缺省为安全默认值）。 */
export function parseEnvPolicy(policyJson: string | null | undefined): {
  env: EnvGuardPolicy
  clipboard: ClipboardPolicy
  screenshot: ScreenshotPolicy
} {
  const fallback: { env: EnvGuardPolicy; clipboard: ClipboardPolicy; screenshot: ScreenshotPolicy } = {
    env: { blockDebugger: true, blockProcesses: [], warnProcesses: [] },
    clipboard: { clearAfterSeconds: 30 },
    // 策略缺失时保持与桌面端启动默认一致：防截屏开启
    screenshot: { prevent: true }
  }
  if (!policyJson) return fallback
  try {
    const root = JSON.parse(policyJson)
    const envNode = root?.envGuard ?? {}
    const clipNode = root?.clipboard ?? {}
    const shotNode = root?.screenshot ?? {}
    return {
      env: {
        blockDebugger: envNode.blockDebugger ?? true,
        blockProcesses: Array.isArray(envNode.blockProcesses) ? envNode.blockProcesses.map(String) : [],
        warnProcesses: Array.isArray(envNode.warnProcesses) ? envNode.warnProcesses.map(String) : []
      },
      clipboard: {
        clearAfterSeconds: Number.isFinite(Number(clipNode.clearAfterSeconds))
          ? Math.max(1, Number(clipNode.clearAfterSeconds))
          : 30
      },
      screenshot: {
        prevent: shotNode.prevent ?? true
      }
    }
  } catch {
    return fallback
  }
}

/** BLOCKED 一律禁入；WARN 允许用户确认后进入。 */
export function canEnterSession(report: PrelightReport): boolean {
  return report.level !== 'BLOCKED'
}

/** 预检报告展示行（中性措辞，不出现「隐私」字样）。 */
export function precheckSummaryLines(report: PrelightReport): string[] {
  const lines: string[] = []
  if (report.blockedBy.length > 0) {
    lines.push(`高风险项：${report.blockedBy.join('、')}`)
  }
  if (report.warns.length > 0) {
    lines.push(`注意项：${report.warns.join('、')}`)
  }
  if (report.warns.length === 0 && report.blockedBy.length === 0) {
    lines.push('未发现已知风险环境')
  }
  if (!report.vaultUnlocked) {
    lines.push('受保护会话尚未解锁')
  }
  if (report.screenshotGuardSupported) {
    lines.push('屏幕捕获防护已启用')
  }
  lines.push(`复制内容将在 ${report.clipboardClearSeconds} 秒后自动清除`)
  return lines
}

/** 录音警示条文案（不自动焚毁，仅提示 + SUSPECTED 上报）。 */
export function recorderWarningText(hits: string[]): string | null {
  if (hits.length === 0) return null
  return `检测到可能正在录制音频的软件（${hits.join('、')}），请注意会话合规要求`
}

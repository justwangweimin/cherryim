/** P1 隐私保险箱纯函数：隐藏深度、动态水印与错误码解析。 */

export type RoomWithId = { roomId?: string | number; id?: string | number }

const roomKey = (room: RoomWithId): string => String(room.roomId ?? room.id ?? '')

/** 未解锁时从列表/搜索结果中彻底剔除隐私会话（不占位、不泄露存在性）。 */
export function filterPrivateRooms<T extends RoomWithId>(
  rooms: T[],
  privateRoomIds: Set<string>,
  unlocked: boolean
): T[] {
  if (unlocked) return [...rooms]
  return rooms.filter((r) => !privateRoomIds.has(String(roomKey(r))))
}

/** 通知栏正文预览策略：未解锁的隐私会话不得出现在通知中心。 */
export function shouldHideNotification(roomId: string, privateRoomIds: Set<string>, unlocked: boolean): boolean {
  return !unlocked && privateRoomIds.has(String(roomId))
}

const pad2 = (n: number) => String(n).padStart(2, '0')

/** 动态明水印：账号短号 + 设备短号 + 分钟级时间（不含秒，防频繁重排）。 */
export function buildWatermarkText(account: string, deviceShort: string, epochMs: number): string {
  const d = new Date(epochMs)
  const stamp = `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())} ${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`
  const shortAccount = account.length > 5 ? account.slice(0, 5) : account
  return `${shortAccount} · ${deviceShort} · ${stamp}`
}

export type VaultUnlockFailure = { code: string; lockRemainingMs: number }

/** Rust 侧 unlock 返回 "VAULT_LOCKED:<ms>" 或 "VAULT_WRONG_PASSWORD:0"。 */
export function parseVaultUnlockErrorCode(err: unknown): VaultUnlockFailure {
  const raw = typeof err === 'string' ? err : err instanceof Error ? err.message : String(err ?? '')
  const match = /^(VAULT_[A-Z_]+):(\d+)/.exec(raw)
  if (match) {
    return { code: match[1], lockRemainingMs: Number(match[2]) || 0 }
  }
  return { code: 'VAULT_UNLOCK_FAILED', lockRemainingMs: 0 }
}

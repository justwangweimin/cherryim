import { defineStore } from 'pinia'
import { StoresEnum } from '@/enums'
import { useUserStore } from '@/stores/user'

/**
 * 朋友圈封面与个性签名。
 * 后端用户表暂无封面字段，签名复用用户资料的 resume（个人简介），
 * 封面按用户维度保存在本机，保证同机重开仍可见。
 */
const STORAGE_KEY = 'CHERRYIM_MOMENT_PROFILE'

type MomentProfileMap = Record<string, { cover?: string }>

const readAll = (): MomentProfileMap => {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    return raw ? (JSON.parse(raw) as MomentProfileMap) : {}
  } catch {
    return {}
  }
}

const writeAll = (all: MomentProfileMap) => {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(all))
  } catch {
    // 本地存储不可用时仅当前会话生效
  }
}

export const useMomentStore = defineStore(StoresEnum.MOMENT, () => {
  const userStore = useUserStore()
  const cover = ref('')

  const currentKey = computed(() => String(userStore.userInfo?.uid ?? ''))

  const loadCover = () => {
    const key = currentKey.value
    cover.value = key ? readAll()[key]?.cover || '' : ''
  }

  const setCover = (url: string) => {
    const key = currentKey.value
    cover.value = url
    if (!key) return
    const all = readAll()
    all[key] = { ...(all[key] || {}), cover: url }
    writeAll(all)
  }

  /** 个性签名：复用个人简介字段 */
  const signature = computed(() => userStore.userInfo?.resume || '')

  watch(currentKey, loadCover, { immediate: true })

  return { cover, signature, loadCover, setCover }
})

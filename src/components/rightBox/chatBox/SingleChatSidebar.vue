<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { NotificationTypeEnum, RoomActEnum, TauriCommand } from '@/enums'
import type { SessionItem } from '@/services/types'
import { invokeSilently, invokeWithErrorHandler } from '@/utils/TauriInvokeHandler'

const { t } = useI18n()

const props = defineProps<{
  activeItem: Omit<SessionItem, 'roomId'> | null
  isBotUser: boolean
}>()

const emit = defineEmits<{
  top: [value: boolean]
  notification: [value: boolean]
  shield: [value: boolean]
  delete: [type: RoomActEnum]
}>()

const safetyCode = ref<string | null>(null)
const safetyVerified = ref(false)
const formattedCode = computed(() =>
  safetyCode.value ? `${safetyCode.value.slice(0, 3)} ${safetyCode.value.slice(3)}` : ''
)

const loadSafetyCode = async () => {
  const peerUid = props.activeItem?.detailId
  safetyCode.value = null
  safetyVerified.value = false
  if (!peerUid || props.isBotUser) return
  const info = await invokeSilently<{ code: string | null; verified: boolean }>(TauriCommand.E2EE_SAFETY_CODE, {
    peerUid
  })
  if (info) {
    safetyCode.value = info.code
    safetyVerified.value = info.verified
  }
}

watch(() => [props.activeItem?.detailId, props.isBotUser], loadSafetyCode, { immediate: true })

const toggleVerified = async () => {
  const peerUid = props.activeItem?.detailId
  if (!peerUid || !safetyCode.value) return
  const next = !safetyVerified.value
  try {
    await invokeWithErrorHandler(
      TauriCommand.E2EE_SET_SAFETY_VERIFIED,
      { peerUid, code: safetyCode.value, verified: next },
      { showError: false }
    )
    safetyVerified.value = next
    window.$message?.success(
      next
        ? t('home.chat_header.sidebar.single.e2ee_verified')
        : t('home.chat_header.sidebar.single.e2ee_cancel_verified')
    )
  } catch {
    window.$message?.warning(t('home.chat_header.sidebar.single.e2ee_mismatch'))
  }
}

/* ========== 消息生命周期设置 ========== */
const LIFECYCLE_STORE_KEY = 'cherryim_lifecycle_setting'

type LifecycleMode = 0 | 1 | 2 | 3
const lifecycleMode = ref<LifecycleMode>(0)
const burnTtlMs = ref<number>(5000)

const BURN_TTL_OPTIONS = [
  { label: 3, value: 3000 },
  { label: 5, value: 5000 },
  { label: 10, value: 10000 },
  { label: 30, value: 30000 },
  { label: 60, value: 60000 }
]

const loadLifecycleSetting = () => {
  try {
    const raw = localStorage.getItem(LIFECYCLE_STORE_KEY)
    if (raw) {
      const parsed = JSON.parse(raw)
      lifecycleMode.value = parsed.mode ?? 0
      burnTtlMs.value = parsed.ttl ?? 5000
    }
  } catch {
    /* ignore */
  }
}

const persistLifecycleSetting = () => {
  localStorage.setItem(LIFECYCLE_STORE_KEY, JSON.stringify({ mode: lifecycleMode.value, ttl: burnTtlMs.value }))
}

const setLifecycleMode = (mode: LifecycleMode) => {
  lifecycleMode.value = mode
  persistLifecycleSetting()
  const key = `home.chat_header.sidebar.single.lifecycle_mode_${mode}`
  window.$message?.success(t(key))
}

watch(() => props.activeItem?.detailId, loadLifecycleSetting, { immediate: true })

const deleteAllHistory = async () => {
  const roomId = (props.activeItem as unknown as { roomId?: string })?.roomId
  if (!roomId) return
  try {
    await invokeWithErrorHandler(
      TauriCommand.LIFECYCLE_DELETE_ROOM,
      { roomId: String(roomId), deleteScope: 1 },
      { showError: true }
    )
    window.$message?.success(t('home.chat_header.sidebar.single.lifecycle_bidirectional_deleted'))
  } catch {
    /* 错误已由 invokeWithErrorHandler 提示 */
  }
}
</script>

<template>
  <!-- 置顶 & 免打扰 -->
  <div class="box-item flex-col-y-center">
    <div class="flex-between-center">
      <p>{{ t('home.chat_header.sidebar.single.pin') }}</p>
      <n-switch size="small" :value="activeItem?.top" @update:value="emit('top', $event)" />
    </div>
    <div class="h-1px bg-[--setting-item-line] m-[10px_0]"></div>
    <div class="flex-between-center">
      <p>{{ t('home.chat_header.sidebar.single.mute') }}</p>
      <n-switch
        size="small"
        :value="activeItem?.muteNotification === NotificationTypeEnum.NOT_DISTURB"
        @update:value="emit('notification', $event)" />
    </div>
  </div>

  <!-- 端到端加密安全码核验 -->
  <div v-if="!isBotUser" class="box-item">
    <div class="flex-between-center">
      <p>{{ t('home.chat_header.sidebar.single.e2ee_title') }}</p>
      <span v-if="safetyVerified" class="text-(11px #13987f)">
        {{ t('home.chat_header.sidebar.single.e2ee_verified') }}
      </span>
    </div>
    <div v-if="safetyCode" class="text-(22px bold [--text-color]) tracking-4px mt-8px select-all">
      {{ formattedCode }}
    </div>
    <p v-else class="text-(12px #808080) mt-8px">
      {{ t('home.chat_header.sidebar.single.e2ee_no_session') }}
    </p>
    <p class="text-(11px #808080) mt-6px leading-16px">
      {{ t('home.chat_header.sidebar.single.e2ee_hint') }}
    </p>
    <n-button v-if="safetyCode" size="tiny" secondary class="mt-10px" @click="toggleVerified">
      {{
        safetyVerified
          ? t('home.chat_header.sidebar.single.e2ee_cancel_verified')
          : t('home.chat_header.sidebar.single.e2ee_mark_verified')
      }}
    </n-button>
  </div>

  <!-- 消息生命周期四模式 -->
  <div class="box-item">
    <p class="mb-8px">{{ t('home.chat_header.sidebar.single.lifecycle_title') }}</p>
    <div class="flex flex-col gap-6px">
      <div
        v-for="mode in [0, 1, 2, 3] as const"
        :key="mode"
        class="flex-between-center cursor-pointer px-8px py-6px rounded-8px"
        :class="lifecycleMode === mode ? 'bg-[#13987f1a]' : 'hover:bg-[--bg-setting-hover]'"
        @click="setLifecycleMode(mode)">
        <p>{{ t(`home.chat_header.sidebar.single.lifecycle_mode_${mode}`) }}</p>
        <n-radio :value="mode" :checked="lifecycleMode === mode" @click.stop="setLifecycleMode(mode)" />
      </div>
    </div>
    <div v-if="lifecycleMode === 2" class="mt-8px">
      <p class="text-(12px #808080) mb-4px">
        {{ t('home.chat_header.sidebar.single.lifecycle_ttl_label') }}
      </p>
      <n-select
        size="tiny"
        :value="burnTtlMs"
        :options="BURN_TTL_OPTIONS.map((o) => ({ label: `${o.label}s`, value: o.value }))"
        @update:value="
          (v: number) => {
            burnTtlMs = v
            persistLifecycleSetting()
          }
        " />
    </div>
  </div>

  <!-- 双向删除整会话历史 -->
  <div class="box-item cursor-pointer" @click="deleteAllHistory">
    <p>{{ t('home.chat_header.sidebar.single.lifecycle_delete_both') }}</p>
  </div>

  <!-- 屏蔽消息 -->
  <div class="box-item">
    <div class="flex-between-center">
      <p>{{ t('home.chat_header.sidebar.single.shield') }}</p>
      <n-switch size="small" :value="activeItem?.shield" @update:value="emit('shield', $event)" />
    </div>
  </div>

  <!-- 删除聊天记录 -->
  <div class="box-item cursor-pointer" @click="emit('delete', RoomActEnum.DELETE_RECORD)">
    <p>{{ t('home.chat_header.sidebar.single.delete_history') }}</p>
  </div>

  <!-- 删除好友（非 bot 用户可见） -->
  <div
    v-if="!isBotUser"
    class="box-item flex-x-center cursor-pointer"
    @click="emit('delete', RoomActEnum.DELETE_FRIEND)">
    <p class="color-#d03553">{{ t('home.chat_header.sidebar.single.delete_friend') }}</p>
  </div>

  <!-- 举报 -->
  <p v-if="!isBotUser" class="m-[0_auto] text-(12px #13987f center) mt-20px cursor-pointer">
    {{ t('home.chat_header.sidebar.single.report') }}
  </p>
</template>

<style scoped>
.box-item {
  @apply border-(solid 1px [--line-color]) custom-shadow mt-20px bg-[--bg-setting-item] w-full p-12px rounded-12px box-border text-14px first:mt-0;
}
</style>

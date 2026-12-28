<template>
  <div v-if="visible" class="precheck-mask" @click.self="cancel">
    <div class="precheck-card">
      <div class="precheck-title">环境检测</div>
      <div class="precheck-subtitle">进入受保护会话前需要确认终端环境</div>
      <div class="precheck-body" :class="{ blocked: level === 'BLOCKED' }">
        <div v-for="line in lines" :key="line" class="precheck-line">{{ line }}</div>
      </div>
      <div class="precheck-actions">
        <button type="button" class="precheck-btn" @click="cancel">取消</button>
        <button
          type="button"
          class="precheck-btn primary"
          :disabled="level === 'BLOCKED' || !canConfirm"
          @click="confirm">
          {{ level === 'BLOCKED' ? '无法进入' : '仍要进入' }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, watch } from 'vue'
import { usePrivacyStore } from '@/stores/privacy'
import { precheckSummaryLines } from '@/utils/envGuard'

const props = defineProps<{ visible: boolean; onEnter?: (roomId: string) => void }>()
const emit = defineEmits<(e: 'cancel') => void>()

const privacy = usePrivacyStore()

const level = computed(() => privacy.precheckReport?.level ?? 'CLEAN')
const lines = computed(() => {
  if (!privacy.precheckReport) return ['环境检测未完成，请重试']
  return precheckSummaryLines(privacy.precheckReport)
})
const canConfirm = computed(() => Boolean(privacy.precheckPendingRoomId))

watch(
  () => props.visible,
  () => {}
)

const cancel = () => {
  privacy.closePrecheck()
  emit('cancel')
}

const confirm = () => {
  const roomId = privacy.precheckPendingRoomId
  privacy.closePrecheck()
  if (roomId && props.onEnter) props.onEnter(roomId)
}
</script>

<style scoped>
.precheck-mask {
  position: fixed;
  inset: 0;
  z-index: 9998;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.45);
}
.precheck-card {
  width: 360px;
  padding: 24px;
  border-radius: 10px;
  background: var(--bg-color, #fff);
  color: var(--text-color, #1f2329);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.18);
}
.precheck-title {
  font-size: 17px;
  font-weight: 600;
  margin-bottom: 6px;
}
.precheck-subtitle {
  font-size: 12px;
  opacity: 0.68;
  margin-bottom: 14px;
}
.precheck-body {
  font-size: 13px;
  line-height: 1.9;
  margin-bottom: 16px;
  padding: 12px;
  border-radius: 8px;
  background: rgba(127, 127, 127, 0.08);
}
.precheck-body.blocked {
  background: rgba(208, 48, 80, 0.1);
}
.precheck-line {
  word-break: break-all;
}
.precheck-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.precheck-btn {
  padding: 7px 16px;
  border: 1px solid rgba(127, 127, 127, 0.35);
  border-radius: 6px;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.precheck-btn.primary {
  border-color: #4098fc;
  background: #4098fc;
  color: #fff;
}
.precheck-btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
</style>

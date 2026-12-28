<template>
  <div class="dynamic-watermark" aria-hidden="true">
    <div v-for="n in 9" :key="n" class="dynamic-watermark-cell">{{ text }}</div>
  </div>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { buildWatermarkText } from '@/utils/privacyGuard'

const props = withDefaults(
  defineProps<{
    account: string
    deviceShort: string
    opacity?: number
  }>(),
  { opacity: 0.1 }
)

const minuteEpoch = ref(Math.floor(Date.now() / 60000) * 60000)
const timer = setInterval(() => {
  minuteEpoch.value = Math.floor(Date.now() / 60000) * 60000
}, 30000)
onUnmounted(() => clearInterval(timer))

const text = computed(() => buildWatermarkText(props.account, props.deviceShort, minuteEpoch.value))
</script>

<style scoped>
.dynamic-watermark {
  position: absolute;
  inset: 0;
  z-index: 20;
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  grid-template-rows: repeat(3, 1fr);
  pointer-events: none;
  overflow: hidden;
  user-select: none;
}
.dynamic-watermark-cell {
  display: flex;
  align-items: center;
  justify-content: center;
  transform: rotate(-28deg);
  white-space: nowrap;
  font-size: 13px;
  font-weight: 500;
  color: rgba(120, 120, 120, v-bind(opacity));
  letter-spacing: 0.5px;
}
</style>

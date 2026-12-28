<template>
  <div v-if="visible" class="neutral-auth-mask" @click.self="emit('cancel')">
    <div class="neutral-auth-card">
      <div class="neutral-auth-title">{{ title }}</div>
      <div class="neutral-auth-subtitle">{{ subtitle }}</div>
      <input
        v-model="password"
        type="password"
        class="neutral-auth-input"
        placeholder="请输入口令"
        autocomplete="off"
        @keyup.enter="submit" />
      <input
        v-if="mode === 'setup'"
        v-model="confirm"
        type="password"
        class="neutral-auth-input"
        placeholder="请再次输入以确认"
        autocomplete="off"
        @keyup.enter="submit" />
      <div v-if="error" class="neutral-auth-error">{{ error }}</div>
      <div class="neutral-auth-actions">
        <button type="button" class="neutral-auth-btn" @click="emit('cancel')">取消</button>
        <button type="button" class="neutral-auth-btn primary" :disabled="submitting" @click="submit">
          {{ submitting ? '请稍候' : '确认' }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { usePrivacyStore } from '@/stores/privacy'
import { useUserStore } from '@/stores/user'

const props = defineProps<{ visible: boolean; mode: 'unlock' | 'setup' }>()
const emit = defineEmits<{ (e: 'cancel'): void; (e: 'done'): void }>()

const privacy = usePrivacyStore()
const userStore = useUserStore()
const password = ref('')
const confirm = ref('')
const error = ref('')
const submitting = ref(false)

const title = computed(() => '身份验证')
const subtitle = computed(() =>
  props.mode === 'setup' ? '首次使用需设置独立访问口令（与登录密码无关）' : '请输入访问口令以继续'
)

watch(
  () => props.visible,
  (v) => {
    if (v) {
      password.value = ''
      confirm.value = ''
      error.value = ''
    }
  }
)

const formatRemaining = (ms: number) => {
  if (ms >= 60 * 60 * 1000) return `${Math.ceil(ms / 3600000)} 小时`
  return `${Math.max(1, Math.ceil(ms / 1000))} 秒`
}

const submit = async () => {
  if (submitting.value) return
  if (!password.value || password.value.length < 8) {
    error.value = '口令长度至少 8 位'
    return
  }
  const uid = String(userStore.userInfo?.uid ?? '')
  if (!uid) {
    error.value = '请先登录'
    return
  }
  submitting.value = true
  error.value = ''
  try {
    if (props.mode === 'setup') {
      if (password.value !== confirm.value) {
        error.value = '两次输入不一致'
        return
      }
      await privacy.setupVault(uid, password.value, confirm.value)
    } else {
      const result = await privacy.unlockVault(uid, password.value)
      if (!result.ok) {
        error.value =
          result.code === 'VAULT_LOCKED'
            ? `口令校验过于频繁，请在 ${formatRemaining(result.lockRemainingMs)} 后重试`
            : '口令不正确，请重试'
        return
      }
    }
    emit('done')
  } catch {
    error.value = '验证未通过，请重试'
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.neutral-auth-mask {
  position: fixed;
  inset: 0;
  z-index: 9999;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.45);
}
.neutral-auth-card {
  width: 340px;
  padding: 24px;
  border-radius: 10px;
  background: var(--bg-color, #fff);
  color: var(--text-color, #1f2329);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.18);
}
.neutral-auth-title {
  font-size: 17px;
  font-weight: 600;
  margin-bottom: 6px;
}
.neutral-auth-subtitle {
  font-size: 12px;
  opacity: 0.68;
  margin-bottom: 18px;
}
.neutral-auth-input {
  width: 100%;
  box-sizing: border-box;
  padding: 9px 12px;
  margin-bottom: 12px;
  border: 1px solid rgba(127, 127, 127, 0.35);
  border-radius: 6px;
  background: transparent;
  color: inherit;
  outline: none;
}
.neutral-auth-error {
  color: #d03050;
  font-size: 12px;
  margin-bottom: 10px;
}
.neutral-auth-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.neutral-auth-btn {
  padding: 7px 16px;
  border: 1px solid rgba(127, 127, 127, 0.35);
  border-radius: 6px;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.neutral-auth-btn.primary {
  border-color: #4098fc;
  background: #4098fc;
  color: #fff;
}
.neutral-auth-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>

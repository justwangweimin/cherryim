<script setup lang="ts">
/**
 * 开播准备页
 * 主播在正式开播前设置标题、封面、分类，并预览摄像头画面
 */
import { onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'

const emit = defineEmits<{
  (e: 'submit', payload: { title: string; cover: string; category: string }): void
  (e: 'cancel'): void
}>()

const { t } = useI18n()

const title = ref('')
const cover = ref('')
const category = ref('default')
/** 摄像头预览 */
const previewRef = ref<HTMLVideoElement | null>(null)
const previewStream = shallowRef<MediaStream | null>(null)
const previewError = ref('')

const categories = [
  { value: 'default', label: '综合' },
  { value: 'chat', label: '聊天' },
  { value: 'game', label: '游戏' },
  { value: 'music', label: '音乐' },
  { value: 'study', label: '学习' }
]

/** 启动摄像头预览 */
const startPreview = async () => {
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { width: { ideal: 1280 }, height: { ideal: 720 }, facingMode: 'user' },
      audio: false
    })
    previewStream.value = stream
    if (previewRef.value) previewRef.value.srcObject = stream
  } catch {
    // 区分“本机无摄像头”与“权限被拒绝”，避免用户误以为无法开播
    try {
      const devices = await navigator.mediaDevices.enumerateDevices()
      const hasCamera = devices.some((d) => d.kind === 'videoinput' && d.deviceId !== '')
      previewError.value = hasCamera ? t('live.deviceDeniedTip') : t('live.noCameraTip')
    } catch {
      previewError.value = t('live.deviceDeniedTip')
    }
  }
}

const stopPreview = () => {
  previewStream.value?.getTracks().forEach((t) => t.stop())
  previewStream.value = null
}

/** 选择封面 */
const onPickCover = () => {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = 'image/*'
  input.onchange = () => {
    const file = input.files?.[0]
    if (!file) return
    const reader = new FileReader()
    reader.onload = () => {
      cover.value = String(reader.result || '')
    }
    reader.readAsDataURL(file)
  }
  input.click()
}

const onSubmit = () => {
  stopPreview()
  emit('submit', {
    title: title.value.trim() || `${t('live.title')}`,
    cover: cover.value,
    category: category.value
  })
}

const onCancel = () => {
  stopPreview()
  emit('cancel')
}

onMounted(startPreview)
onUnmounted(stopPreview)
</script>

<template>
  <div class="live-prepare">
    <div class="live-prepare__inner">
      <div class="live-prepare__title">{{ t('live.createRoom') }}</div>

      <!-- 预览 -->
      <div class="live-prepare__preview">
        <video ref="previewRef" autoplay playsinline muted class="live-prepare__video" />
        <div v-if="previewError" class="live-prepare__preview-err">
          <div>{{ previewError }}</div>
          <div class="live-prepare__preview-hint">{{ t('live.canStillStart') }}</div>
        </div>
        <button class="live-prepare__cover-btn" @click="onPickCover">
          {{ cover ? t('live.cover') + ' ✓' : t('live.cover') }}
        </button>
      </div>

      <!-- 表单 -->
      <div class="live-prepare__form">
        <label class="live-field">
          <span class="live-field__label">{{ t('live.liveTitle') }}</span>
          <input
            v-model="title"
            class="live-field__input"
            :placeholder="t('live.liveTitlePlaceholder')"
            maxlength="30" />
        </label>

        <label class="live-field">
          <span class="live-field__label">{{ t('live.category') }}</span>
          <div class="live-cat-row">
            <button
              v-for="c in categories"
              :key="c.value"
              class="live-cat"
              :class="{ 'is-active': category === c.value }"
              @click="category = c.value">
              {{ c.label }}
            </button>
          </div>
        </label>
      </div>

      <div class="live-prepare__actions">
        <button class="live-btn live-btn--ghost" @click="onCancel">{{ t('live.cancel') }}</button>
        <button class="live-btn live-btn--primary" @click="onSubmit">{{ t('live.startLive') }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.live-prepare {
  /* 项目未全局重置 box-sizing（默认 content-box），
     宽度 100% 叠加 padding 会横向溢出视口，移动端右侧被裁切 */
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  background: radial-gradient(circle at 50% 30%, #1a2130 0%, #0b0e13 72%);
  overflow-y: auto;
  padding: 24px;

  &__inner {
    box-sizing: border-box;
    width: 100%;
    max-width: 520px;
  }

  &__title {
    font-size: 17px;
    font-weight: 600;
    color: #fff;
    margin-bottom: 18px;
    text-align: center;
  }

  &__preview {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 12px;
    overflow: hidden;
    background: #05070a;
    margin-bottom: 16px;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  &__video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transform: scaleX(-1);
  }

  &__preview-err {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: 12px;
    color: #ff8a9b;
    background: rgba(0, 0, 0, 0.55);
    text-align: center;
    padding: 20px;
  }

  &__preview-hint {
    font-size: 11px;
    color: #ffffffa8;
  }

  &__cover-btn {
    position: absolute;
    right: 10px;
    bottom: 10px;
    padding: 5px 12px;
    border-radius: 14px;
    border: none;
    background: rgba(0, 0, 0, 0.58);
    color: #fff;
    font-size: 11.5px;
    cursor: pointer;

    &:hover {
      background: rgba(0, 0, 0, 0.75);
    }
  }

  &__form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-bottom: 20px;
  }

  &__actions {
    display: flex;
    gap: 10px;
  }
}

.live-field {
  display: flex;
  flex-direction: column;
  gap: 7px;

  &__label {
    font-size: 12px;
    color: #ffffff9e;
  }

  &__input {
    height: 38px;
    padding: 0 14px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.06);
    color: #fff;
    font-size: 13px;
    outline: none;

    &::placeholder {
      color: #ffffff59;
    }

    &:focus {
      border-color: rgba(115, 141, 171, 0.7);
      background: rgba(255, 255, 255, 0.09);
    }
  }
}

.live-cat-row {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.live-cat {
  padding: 6px 15px;
  border-radius: 15px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  background: rgba(255, 255, 255, 0.05);
  color: #ffffffb3;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.16s;

  &.is-active {
    background: linear-gradient(135deg, #4d6485, #738dab);
    border-color: transparent;
    color: #fff;
  }
}

.live-btn {
  flex: 1 1 0;
  height: 40px;
  border-radius: 10px;
  border: none;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.16s;

  &--ghost {
    background: rgba(255, 255, 255, 0.07);
    color: #ffffffcc;
    border: 1px solid rgba(255, 255, 255, 0.12);

    &:hover {
      background: rgba(255, 255, 255, 0.13);
    }
  }

  &--primary {
    background: linear-gradient(135deg, #ff4d6d, #ff8a5c);
    color: #fff;

    &:hover {
      filter: brightness(1.08);
    }
  }
}
</style>

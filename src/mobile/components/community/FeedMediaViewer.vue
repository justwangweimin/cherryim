<template>
  <!-- 图片预览浮层 -->
  <Teleport to="body">
    <Transition name="feed-media-fade">
      <div
        v-if="imageVisible"
        class="fixed top-0 left-0 z-3000 w-100vw h-100vh bg-black flex items-center justify-center"
        @click="closeImage">
        <!-- 计数器 -->
        <div
          v-if="imageList.length > 1"
          class="absolute top-0 left-0 right-0 pt-20px text-center text-white text-13px opacity-80">
          {{ imageIndex + 1 }} / {{ imageList.length }}
        </div>

        <!-- 图片 -->
        <img
          v-if="currentImage"
          :src="currentImage"
          class="max-w-full max-h-full object-contain"
          alt="preview"
          @click.stop />

        <!-- 左右切换 -->
        <template v-if="imageList.length > 1">
          <div
            class="absolute left-0 top-1/2 -translate-y-1/2 px-12px py-20px text-white text-26px opacity-70 active:opacity-100"
            @click.stop="prevImage">
            ‹
          </div>
          <div
            class="absolute right-0 top-1/2 -translate-y-1/2 px-12px py-20px text-white text-26px opacity-70 active:opacity-100"
            @click.stop="nextImage">
            ›
          </div>
        </template>
      </div>
    </Transition>
  </Teleport>

  <!-- 视频播放浮层 -->
  <Teleport to="body">
    <Transition name="feed-media-fade">
      <div
        v-if="videoVisible"
        class="fixed top-0 left-0 z-3000 w-100vw h-100vh bg-black flex items-center justify-center"
        @click="closeVideo">
        <video
          v-if="videoSrc"
          :src="videoSrc"
          class="w-full max-h-80vh object-contain"
          controls
          autoplay
          playsinline
          @click.stop />
        <div
          class="absolute top-20px right-20px w-36px h-36px rounded-full bg-white/20 text-white flex items-center justify-center text-18px"
          @click.stop="closeVideo">
          ✕
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
/**
 * 移动端朋友圈图片预览 / 视频播放浮层
 * 桌面端的 window 级查看器在移动端不可用，这里用覆盖层实现
 */
const imageVisible = ref(false)
const imageList = ref<string[]>([])
const imageIndex = ref(0)

const videoVisible = ref(false)
const videoSrc = ref('')

const currentImage = computed(() => imageList.value[imageIndex.value] || '')

const openImage = (images: string[], index = 0) => {
  const list = (images || []).filter((item) => !!item)
  if (list.length === 0) return
  imageList.value = list
  imageIndex.value = Math.min(Math.max(index, 0), list.length - 1)
  imageVisible.value = true
}

const closeImage = () => {
  imageVisible.value = false
}

const prevImage = () => {
  if (imageList.value.length <= 1) return
  imageIndex.value = (imageIndex.value - 1 + imageList.value.length) % imageList.value.length
}

const nextImage = () => {
  if (imageList.value.length <= 1) return
  imageIndex.value = (imageIndex.value + 1) % imageList.value.length
}

const openVideo = (url: string) => {
  if (!url) return
  videoSrc.value = url
  videoVisible.value = true
}

const closeVideo = () => {
  videoVisible.value = false
  videoSrc.value = ''
}

defineExpose({
  openImage,
  closeImage,
  openVideo,
  closeVideo
})
</script>

<style scoped>
.feed-media-fade-enter-active,
.feed-media-fade-leave-active {
  transition: opacity 0.2s ease;
}

.feed-media-fade-enter-from,
.feed-media-fade-leave-to {
  opacity: 0;
}
</style>

<template>
  <MobileLayout>
    <MobileScaffold>
      <template #header>
        <HeaderBar :isOfficial="false" :enable-shadow="false" :hidden-right="true" room-name="动态详情" />
      </template>

      <template #container>
        <DynamicDetail :feed-id="feedId" mode="mobile" @preview-image="previewImage" @video-play="handleVideoPlay" />
      </template>
    </MobileScaffold>

    <FeedMediaViewer ref="mediaViewerRef" />
  </MobileLayout>
</template>

<script setup lang="ts">
import { useRoute } from 'vue-router'
import DynamicDetail from '@/components/common/DynamicDetail.vue'
import FeedMediaViewer from '@/mobile/components/community/FeedMediaViewer.vue'

const route = useRoute()

// 获取动态ID（使用 computed 使其响应式）
const feedId = computed(() => route.params.id as string)

const mediaViewerRef = ref<InstanceType<typeof FeedMediaViewer> | null>(null)

// 图片预览
const previewImage = (images: string[], index: number) => {
  mediaViewerRef.value?.openImage(images, index)
}

// 视频播放
const handleVideoPlay = (url: string) => {
  mediaViewerRef.value?.openVideo(url)
}
</script>

<style scoped>
/* 空样式，全部使用 UnoCSS */
</style>

<template>
  <div class="flex flex-col h-full flex-1 bg-#fff dark:bg-#1c1c1c">
    <!-- 顶部封面区 -->
    <div class="relative w-full shrink-0" :style="{ height: coverHeight }">
      <!-- 封面 -->
      <div class="absolute inset-0 overflow-hidden">
        <img v-if="momentStore.cover" :src="momentStore.cover" alt="" class="size-full object-cover" />
        <div v-else class="size-full moment-cover-default"></div>
        <div class="absolute inset-0 moment-cover-mask"></div>
      </div>

      <!-- 返回 + 发表 -->
      <div
        class="absolute left-0 right-0 flex items-center justify-between px-16px"
        :style="{ top: 'calc(env(safe-area-inset-top, 0px) + 8px)' }">
        <div class="size-32px rounded-full bg-#00000033 flex-center cursor-pointer" @click="handleBack">
          <svg class="size-18px color-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M15 18l-6-6 6-6"></path>
          </svg>
        </div>
        <div class="flex items-center gap-8px">
          <div
            class="h-28px px-12px rounded-full bg-#00000033 color-white text-13px flex-center cursor-pointer"
            @click="triggerCoverPick">
            {{ t('moments.page.cover_change') }}
          </div>
          <div class="size-32px rounded-full bg-#00000033 flex-center cursor-pointer" @click="handlePublishOpen">
            <svg class="size-19px color-white"><use href="#plus"></use></svg>
          </div>
        </div>
      </div>

      <!-- 昵称 + 签名 + 头像 -->
      <div class="absolute right-16px bottom-0 flex items-end gap-12px">
        <div class="flex flex-col items-end pb-24px">
          <span class="text-15px font-600 color-white moment-text-shadow">{{ userStore.userInfo?.name }}</span>
          <span
            class="mt-4px text-12px color-#ffffffcc moment-text-shadow truncate max-w-180px"
            @click="openSignatureModal">
            {{ momentStore.signature || t('moments.page.signature_empty') }}
          </span>
        </div>
        <div class="translate-y-6px">
          <n-avatar :size="62" round bordered :src="AvatarUtils.getAvatarUrl(userStore.userInfo?.avatar || '')" />
        </div>
      </div>

      <input ref="coverInputRef" type="file" accept="image/*" class="hidden" @change="handleCoverChange" />
    </div>

    <!-- 新动态提示 -->
    <div class="flex justify-center shrink-0">
      <div
        v-if="newCount > 0"
        class="mt-8px px-14px py-5px rounded-full bg-#576b95 color-white text-12px"
        @click="handleNewTipClick">
        {{ t('moments.page.new_moments', { count: newCount }) }}
      </div>
    </div>

    <!-- 时间线 -->
    <van-pull-refresh
      class="flex-1 overflow-hidden"
      :pull-distance="100"
      :disabled="!isEnablePullRefresh"
      v-model="refreshing"
      @refresh="onRefresh">
      <n-scrollbar class="h-full" @scroll="handleScroll">
        <div class="pb-16px">
          <template v-for="group in groupedFeeds" :key="group.label">
            <div class="flex items-center gap-8px px-14px pt-12px pb-4px">
              <span class="text-12px font-600 color-#8c8c8c">{{ group.label }}</span>
              <div class="flex-1 h-1px bg-#f0f0f0 dark:bg-#2c2c2c"></div>
            </div>
            <MomentCard
              v-for="item in group.list"
              :key="item.id"
              mode="mobile"
              :feed="item"
              @preview-image="previewImage"
              @video-play="handleVideoPlay"
              @open-detail="handleItemClick" />
          </template>

          <div v-if="feedList.length === 0 && !feedOptions.isLoading" class="py-50px text-center">
            <div class="text-14px color-#9a9a9a">{{ t('moments.page.empty') }}</div>
            <div class="mt-6px text-12px color-#bfbfbf">{{ t('moments.page.empty_mine') }}</div>
          </div>

          <div v-if="feedOptions.isLoading" class="flex justify-center py-14px text-12px color-#9a9a9a">
            {{ t('moments.page.loading') }}
          </div>
          <div
            v-else-if="feedList.length > 0 && feedOptions.isLast"
            class="flex justify-center py-14px text-12px color-#c0c0c0">
            {{ t('moments.page.loaded_all') }}
          </div>
        </div>
      </n-scrollbar>
    </van-pull-refresh>

    <!-- 发表弹层 -->
    <van-popup v-model:show="showPublish" position="bottom" round :style="{ maxHeight: '88vh' }">
      <div class="p-16px pb-24px overflow-y-auto">
        <div class="flex items-center justify-between mb-12px">
          <n-button text @click="showPublish = false">{{ t('moments.actions.cancel') }}</n-button>
          <span class="text-15px font-600">{{ t('moments.page.publish') }}</span>
          <n-button text type="primary" :loading="isPublishing" :disabled="!isPublishValid" @click="handlePublish">
            {{ t('moments.page.publish') }}
          </n-button>
        </div>

        <n-input
          v-model:value="publishContent"
          type="textarea"
          :placeholder="t('dynamic.list.modal.content_placeholder')"
          :rows="3"
          :maxlength="500"
          show-count
          class="mb-10px" />

        <!-- 素材：图片与视频同尺寸格子 -->
        <div v-if="mediaItems.length > 0" class="grid grid-cols-3 gap-5px mb-10px">
          <div v-for="(m, index) in mediaItems" :key="m.url + index" class="relative aspect-square">
            <img :src="m.url" class="size-full object-cover rounded-4px" alt="" />
            <div
              class="absolute top-2px right-2px size-18px rounded-full bg-#000000a0 color-white flex-center text-12px"
              @click.stop="removeMedia(index)">
              ×
            </div>
          </div>
        </div>

        <div class="flex items-center gap-8px mb-12px">
          <n-button size="small" :disabled="isUploading" @click="imageInputRef?.click()">
            <template #icon>
              <n-icon>
                <svg class="size-16px"><use href="#xiangce"></use></svg>
              </n-icon>
            </template>
            {{ t('dynamic.list.modal.pick_image') }}
          </n-button>
          <n-button size="small" :disabled="isUploading" @click="videoInputRef?.click()">
            <template #icon>
              <n-icon>
                <svg class="size-16px"><use href="#play"></use></svg>
              </n-icon>
            </template>
            {{ t('dynamic.list.modal.pick_video') }}
          </n-button>
          <span v-if="isUploading" class="text-12px color-#999">
            {{ t('dynamic.list.modal.uploading', { progress }) }}
          </span>
        </div>

        <!-- 所在位置 -->
        <div class="mb-12px">
          <div class="flex items-center gap-8px">
            <div class="flex items-center gap-4px shrink-0 text-13px color-#666">
              <svg class="size-14px"><use href="#local"></use></svg>
              <span>{{ t('dynamic.list.modal.location_placeholder') }}</span>
            </div>
            <n-input
              v-model:value="publishLocation"
              :placeholder="t('dynamic.list.modal.location_placeholder')"
              :maxlength="100"
              :disabled="isLocating"
              size="small"
              clearable
              class="flex-1" />
            <n-button size="small" :loading="isLocating" @click="handleLocate">
              {{ t('dynamic.list.modal.locate_me') }}
            </n-button>
          </div>
          <p v-if="locateError" class="mt-4px text-12px color-#d03050">{{ locateError }}</p>
        </div>

        <!-- 可见时间范围 -->
        <div class="mb-12px">
          <p class="text-13px color-#666 mb-6px">{{ t('moments.page.visible_scope') }}</p>
          <n-radio-group v-model:value="visibleScope" size="small">
            <n-radio-button value="all">{{ t('dynamic.list.scope.all') }}</n-radio-button>
            <n-radio-button value="halfYear">{{ t('dynamic.list.scope.half_year') }}</n-radio-button>
            <n-radio-button value="threeDays">{{ t('dynamic.list.scope.three_days') }}</n-radio-button>
          </n-radio-group>
        </div>

        <!-- 谁可以看 -->
        <div class="mb-12px">
          <p class="text-13px color-#666 mb-6px">{{ t('moments.page.permission') }}</p>
          <n-select v-model:value="permission" :options="permissionOptions" size="small" />
        </div>

        <input ref="imageInputRef" type="file" accept="image/*" multiple class="hidden" @change="handleImageChange" />
        <input ref="videoInputRef" type="file" accept="video/*" multiple class="hidden" @change="handleVideoChange" />
      </div>
    </van-popup>

    <!-- 签名编辑 -->
    <van-popup v-model:show="showSignature" position="bottom" round>
      <div class="p-16px pb-24px">
        <div class="flex items-center justify-between mb-10px">
          <n-button text @click="showSignature = false">{{ t('moments.actions.cancel') }}</n-button>
          <span class="text-15px font-600">{{ t('moments.page.signature_placeholder') }}</span>
          <n-button text type="primary" :loading="signatureSaving" @click="saveSignature">
            {{ t('moments.page.signature_save') }}
          </n-button>
        </div>
        <n-input
          v-model:value="signatureDraft"
          type="textarea"
          :rows="3"
          :maxlength="200"
          show-count
          :placeholder="t('moments.page.signature_placeholder')" />
      </div>
    </van-popup>

    <!-- 媒体查看 -->
    <FeedMediaViewer ref="mediaViewerRef" />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useDebounceFn, useThrottleFn } from '@vueuse/core'
import { useFeedStore, type FeedItem } from '@/stores/feed'
import { useMomentStore } from '@/stores/moment'
import { useUserStore } from '@/stores/user'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { formatDateGroupLabel } from '@/utils/ComputedTime'
import { useUpload } from '@/hooks/useUpload'
import { reverseGeocode, transformCoordinates } from '@/services/mapApi'
import { UploadSceneEnum } from '@/enums'
import MomentCard from '@/components/common/MomentCard.vue'
import FeedMediaViewer from '@/mobile/components/community/FeedMediaViewer.vue'

const { t } = useI18n()
const router = useRouter()
const feedStore = useFeedStore()
const momentStore = useMomentStore()
const userStore = useUserStore()
const { uploadFile, isUploading, progress } = useUpload()

const { feedList, feedOptions } = storeToRefs(feedStore)

const mediaViewerRef = ref<InstanceType<typeof FeedMediaViewer> | null>(null)

const coverHeight = computed(() => '38vh')

const previewImage = (images: string[], index: number) => {
  mediaViewerRef.value?.openImage(images, index)
}

const handleVideoPlay = (url: string) => {
  mediaViewerRef.value?.openVideo(url)
}

const handleItemClick = (feedId: string) => {
  if (!feedId) return
  router.push({ name: 'mobileDynamicDetail', params: { id: feedId } })
}

const handleBack = () => {
  router.back()
}

// ==================== 分组 ====================
const groupedFeeds = computed(() => {
  const groups: { label: string; list: FeedItem[] }[] = []
  let current: { label: string; list: FeedItem[] } | null = null
  feedList.value.forEach((item) => {
    const ts = Number(item.createTime || 0)
    let label = ''
    try {
      label = ts ? formatDateGroupLabel(ts) : ''
    } catch {
      label = ''
    }
    if (!current || current.label !== label) {
      current = { label, list: [] }
      groups.push(current)
    }
    current.list.push(item)
  })
  return groups
})

// ==================== 刷新 / 加载 ====================
const refreshing = ref(false)
const isEnablePullRefresh = ref(true)

const enablePullRefresh = useDebounceFn((top: number) => {
  isEnablePullRefresh.value = top === 0
}, 100)
const disablePullRefresh = useThrottleFn(() => {
  isEnablePullRefresh.value = false
}, 80)

const handleScroll = (event: any) => {
  const target = event.target
  if (!target) return
  const top = target.scrollTop
  if (top < 200) enablePullRefresh(top)
  else disablePullRefresh()
  if (target.scrollHeight - top - target.clientHeight < 120) loadMore()
}

const loadMore = async () => {
  if (feedOptions.value.isLoading || feedOptions.value.isLast) return
  try {
    await feedStore.loadMore()
  } catch {
    /* 忽略 */
  }
}

const onRefresh = async () => {
  refreshing.value = true
  try {
    await Promise.all([feedStore.refresh(), new Promise((r) => setTimeout(r, 400))])
    newCount.value = 0
    feedStore.clearUnreadCount()
    feedStore.clearFeedUnreadStatus()
  } catch {
    window.$message?.error(t('dynamic.messages.refresh_fail'))
  } finally {
    refreshing.value = false
  }
}

const newCount = ref(0)

const handleNewTipClick = async () => {
  newCount.value = 0
  await onRefresh()
}

// ==================== 封面 / 签名 ====================
const coverInputRef = ref<HTMLInputElement | null>(null)

const triggerCoverPick = () => {
  coverInputRef.value?.click()
}

const handleCoverChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  try {
    const res: any = await uploadFile(file, { scene: UploadSceneEnum.CHAT })
    const url = res?.downloadUrl || res?.url || ''
    if (!url) {
      window.$message?.error(t('moments.page.cover_fail'))
      return
    }
    momentStore.setCover(url)
    window.$message?.success(t('moments.page.cover_success'))
  } catch {
    window.$message?.error(t('moments.page.cover_fail'))
  }
}

const showSignature = ref(false)
const signatureDraft = ref('')
const signatureSaving = ref(false)

const openSignatureModal = () => {
  signatureDraft.value = momentStore.signature || ''
  showSignature.value = true
}

const saveSignature = () => {
  signatureSaving.value = true
  try {
    const value = signatureDraft.value.trim()
    if (userStore.userInfo) userStore.userInfo.resume = value
    momentStore.loadCover()
    window.$message?.success(t('moments.page.signature_success'))
    showSignature.value = false
  } catch {
    window.$message?.error(t('moments.page.signature_fail'))
  } finally {
    signatureSaving.value = false
  }
}

// ==================== 发表 ====================
const showPublish = ref(false)
const publishContent = ref('')
const publishImages = ref<string[]>([])
const publishVideos = ref<string[]>([])
const publishLocation = ref('')
const permission = ref<'privacy' | 'open' | 'partVisible' | 'notAnyone'>('open')
const visibleScope = ref<'all' | 'halfYear' | 'threeDays'>('all')
const isPublishing = ref(false)
const isLocating = ref(false)
const locateError = ref('')

const imageInputRef = ref<HTMLInputElement | null>(null)
const videoInputRef = ref<HTMLInputElement | null>(null)

const permissionOptions = computed(() => [
  { label: t('dynamic.list.permission.open'), value: 'open' },
  { label: t('dynamic.list.permission.privacy'), value: 'privacy' }
])

const mediaItems = computed(() => [
  ...publishImages.value.map((url) => ({ type: 'image' as const, url })),
  ...publishVideos.value.map((url) => ({ type: 'video' as const, url }))
])

const isPublishValid = computed(() => {
  if (isUploading.value) return false
  return publishContent.value.trim().length > 0 || mediaItems.value.length > 0
})

const handlePublishOpen = () => {
  resetPublishForm()
  showPublish.value = true
}

const resetPublishForm = () => {
  publishContent.value = ''
  publishImages.value = []
  publishVideos.value = []
  publishLocation.value = ''
  permission.value = 'open'
  visibleScope.value = 'all'
  locateError.value = ''
}

const removeMedia = (index: number) => {
  const item = mediaItems.value[index]
  if (!item) return
  if (item.type === 'image') publishImages.value = publishImages.value.filter((u) => u !== item.url)
  else publishVideos.value = publishVideos.value.filter((u) => u !== item.url)
}

const MAX_IMAGES = 9
const MAX_VIDEOS = 9

const doUploadOne = async (file: File): Promise<string> => {
  try {
    const res: any = await uploadFile(file, { scene: UploadSceneEnum.CHAT })
    return res?.downloadUrl || res?.url || ''
  } catch {
    return ''
  }
}

const handleImageChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (!files.length) return
  const remain = MAX_IMAGES - publishImages.value.length
  if (remain <= 0) {
    window.$message?.warning(t('dynamic.messages.image_limit', { count: MAX_IMAGES }))
    return
  }
  for (const file of files.slice(0, remain)) {
    if (!file.type.startsWith('image/')) continue
    const url = await doUploadOne(file)
    if (url) publishImages.value.push(url)
  }
}

const handleVideoChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (!files.length) return
  const remain = MAX_VIDEOS - publishVideos.value.length
  if (remain <= 0) {
    window.$message?.warning(t('dynamic.messages.video_limit', { count: MAX_VIDEOS }))
    return
  }
  for (const file of files.slice(0, remain)) {
    if (!file.type.startsWith('video/')) continue
    const url = await doUploadOne(file)
    if (url) publishVideos.value.push(url)
  }
}

const handleLocate = async () => {
  if (isLocating.value) return
  locateError.value = ''
  if (typeof navigator === 'undefined' || !navigator.geolocation) {
    locateError.value = t('dynamic.list.modal.locate_unsupported')
    return
  }
  isLocating.value = true
  try {
    const position = await Promise.race<GeolocationPosition>([
      new Promise<GeolocationPosition>((resolve, reject) => {
        navigator.geolocation.getCurrentPosition(resolve, reject, {
          enableHighAccuracy: true,
          timeout: 10000,
          maximumAge: 60000
        })
      }),
      new Promise<GeolocationPosition>((_, reject) => setTimeout(() => reject({ code: 3 }), 12000))
    ])
    const { latitude, longitude } = position.coords
    const transformed = await transformCoordinates(latitude, longitude)
    const geo = await reverseGeocode(transformed.lat, transformed.lng)
    const address = geo?.formatted_addresses?.recommend || geo?.formatted_addresses?.rough || geo?.address || ''
    publishLocation.value = address || `${transformed.lat.toFixed(5)},${transformed.lng.toFixed(5)}`
  } catch (error: any) {
    const code = error?.code
    if (code === 1) locateError.value = t('dynamic.list.modal.locate_denied')
    else if (code === 3) locateError.value = t('dynamic.list.modal.locate_timeout')
    else locateError.value = t('dynamic.list.modal.locate_failed')
  } finally {
    isLocating.value = false
  }
}

const handlePublish = async () => {
  if (!isPublishValid.value) {
    window.$message?.warning(t('dynamic.messages.publish_empty'))
    return
  }
  isPublishing.value = true
  try {
    const payload: any = {
      content: publishContent.value,
      mediaType: publishVideos.value.length > 0 ? 2 : publishImages.value.length > 0 ? 1 : 0,
      permission: permission.value,
      visibleScope: visibleScope.value
    }
    if (publishLocation.value.trim()) payload.location = publishLocation.value.trim()
    const urls = [...publishImages.value, ...publishVideos.value]
    if (urls.length) {
      payload.urls = urls
      payload.images = urls
      if (publishVideos.value.length) payload.videoUrl = publishVideos.value[0]
    }
    await feedStore.publishFeed(payload)
    window.$message?.success(t('dynamic.messages.publish_success'))
    showPublish.value = false
    resetPublishForm()
  } catch {
    window.$message?.error(t('dynamic.messages.publish_fail'))
  } finally {
    isPublishing.value = false
  }
}

// ==================== 初始化 ====================
onMounted(async () => {
  momentStore.loadCover()
  await feedStore.getFeedList(true)
  feedStore.clearUnreadCount()
  feedStore.clearFeedUnreadStatus()
})
</script>

<style scoped lang="scss">
.moment-cover-default {
  background: linear-gradient(135deg, #4d6485 0%, #738dab 45%, #a3b8d0 100%);
}

.moment-cover-mask {
  background: linear-gradient(180deg, rgba(0, 0, 0, 0.24) 0%, rgba(0, 0, 0, 0) 46%, rgba(0, 0, 0, 0.26) 100%);
}

.moment-text-shadow {
  text-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);
}
</style>

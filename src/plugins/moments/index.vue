<template>
  <main class="size-full rounded-8px bg-#fff dark:bg-#303030 overflow-hidden" data-tauri-drag-region>
    <!-- ============ 封面区 ============ -->
    <div class="relative h-38vh min-h-220px w-full" data-tauri-drag-region>
      <!-- 封面背景 -->
      <div class="absolute inset-0 overflow-hidden" data-tauri-drag-region>
        <img
          v-if="momentStore.cover"
          :src="momentStore.cover"
          alt=""
          class="size-full object-cover"
          data-tauri-drag-region />
        <div v-else class="size-full moment-cover-default" data-tauri-drag-region></div>
        <div class="absolute inset-0 moment-cover-mask" data-tauri-drag-region></div>
      </div>

      <!-- 顶部操作条 -->
      <ActionBar
        :style="actionBarStyle"
        :shrink="false"
        :max-w="true"
        :icon-color="'white'"
        :top-win-label="WebviewWindow.getCurrent().label"
        :current-label="WebviewWindow.getCurrent().label">
        <div class="w-fit flex-center gap-16px" :style="actionButtonsStyle">
          <div class="cursor-pointer px-4px flex-center" @click="handlePublishOpen">
            <n-popover trigger="hover">
              <template #trigger>
                <svg class="size-22px color-white"><use href="#plus"></use></svg>
              </template>
              <span>{{ t('moments.page.publish') }}</span>
            </n-popover>
          </div>
          <div class="cursor-pointer px-4px flex-center" @click="handleRefresh">
            <n-popover trigger="hover">
              <template #trigger>
                <svg class="size-17px color-white"><use href="#refresh"></use></svg>
              </template>
              <span>{{ t('moments.page.refresh') }}</span>
            </n-popover>
          </div>
        </div>
      </ActionBar>

      <!-- 头像 + 昵称 + 签名 -->
      <div class="absolute right-24px bottom-0 flex items-end gap-14px" data-tauri-drag-region>
        <div class="flex flex-col items-end pb-26px">
          <span class="text-15px font-600 color-white moment-text-shadow">
            {{ userStore.userInfo?.name }}
          </span>
          <div
            class="mt-6px flex items-center gap-4px cursor-pointer text-12px color-#ffffffcc moment-text-shadow"
            @click.stop="openSignatureModal">
            <span class="truncate max-w-260px">
              {{ momentStore.signature || t('moments.page.signature_empty') }}
            </span>
            <svg class="size-13px"><use href="#edit"></use></svg>
          </div>
        </div>
        <div class="relative translate-y-6px">
          <n-avatar :size="68" round bordered :src="AvatarUtils.getAvatarUrl(userStore.userInfo?.avatar || '')" />
          <!-- 更换封面 -->
          <div
            class="absolute -left-6px bottom-2px size-22px rounded-full bg-#000000a6 color-white flex-center cursor-pointer hover:bg-#000000cc"
            :title="t('moments.page.cover_change')"
            @click.stop="triggerCoverPick">
            <svg v-if="!coverUploading" class="size-13px"><use href="#xiangce"></use></svg>
            <n-spin v-else :size="12" />
          </div>
        </div>
      </div>

      <input ref="coverInputRef" type="file" accept="image/*" class="hidden" @change="handleCoverChange" />
    </div>

    <!-- ============ 新动态提示条 ============ -->
    <div class="flex justify-center">
      <div
        v-if="showNewTip"
        class="moment-new-tip mt-10px px-16px py-6px rounded-full bg-#576b95 color-white text-13px cursor-pointer shadow-md"
        @click="handleNewTipClick">
        {{ t('moments.page.new_moments', { count: newCount }) }}
      </div>
    </div>

    <!-- ============ 时间线 ============ -->
    <n-scrollbar
      ref="scrollRef"
      class="moment-scrollbar"
      style="height: calc(100vh / var(--page-scale, 1) - 38vh - 24px)">
      <div class="pb-20px">
        <template v-for="group in groupedFeeds" :key="group.label">
          <!-- 日期分组 -->
          <div class="flex items-center gap-10px px-24px pt-14px pb-6px">
            <span class="text-13px font-600 color-#8c8c8c">{{ group.label }}</span>
            <div class="flex-1 h-1px bg-#f0f0f0"></div>
          </div>
          <MomentCard
            v-for="item in group.list"
            :key="item.id"
            mode="pc"
            :feed="item"
            @preview-image="previewImage"
            @video-play="handleVideoPlay"
            @avatar-click="handleAvatarClick"
            @open-detail="handleDetail" />
        </template>

        <!-- 空态 -->
        <div v-if="feedList.length === 0 && !feedOptions.isLoading" class="py-60px text-center">
          <div class="text-15px color-#9a9a9a">{{ t('moments.page.empty') }}</div>
          <div class="mt-8px text-13px color-#bfbfbf">{{ t('moments.page.empty_mine') }}</div>
        </div>

        <!-- 加载更多 -->
        <div v-if="!feedOptions.isLast && feedList.length > 0" class="flex justify-center py-16px">
          <n-button text type="primary" :loading="feedOptions.isLoading" @click="loadMore">
            {{ feedOptions.isLoading ? t('moments.page.loading') : t('moments.page.load_more') }}
          </n-button>
        </div>
        <div v-else-if="feedList.length > 0" class="flex justify-center py-16px text-12px color-#c0c0c0">
          {{ t('moments.page.loaded_all') }}
        </div>
      </div>
    </n-scrollbar>

    <!-- ============ 发表弹窗 ============ -->
    <n-modal v-model:show="showPublishModal" class="w-72vw max-w-760px border-rd-8px">
      <div class="bg-[--bg-popover] p-20px box-border flex flex-col">
        <div class="flex justify-between items-center mb-16px">
          <h3 class="text-17px font-600 text-[--text-color]">{{ t('moments.page.publish') }}</h3>
          <n-button text @click="handlePublishClose">
            <template #icon>
              <n-icon>
                <svg class="size-16px"><use href="#close"></use></svg>
              </n-icon>
            </template>
          </n-button>
        </div>

        <n-input
          v-model:value="publishContent"
          type="textarea"
          :placeholder="t('dynamic.list.modal.content_placeholder')"
          :rows="4"
          :maxlength="500"
          show-count
          class="mb-12px" />

        <!-- 素材选择 -->
        <div class="flex items-center gap-10px mb-12px">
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

        <!-- 已选素材：图片与视频使用同一格子尺寸 -->
        <div v-if="mediaItems.length > 0" class="grid grid-cols-3 gap-6px max-w-330px mb-12px">
          <div v-for="(m, index) in mediaItems" :key="m.url + index" class="relative aspect-square">
            <img :src="m.url" class="size-full object-cover rounded-4px" alt="" />
            <div
              class="absolute top-2px right-2px size-18px rounded-full bg-#000000a0 color-white flex-center cursor-pointer text-12px"
              @click.stop="removeMedia(index)">
              ×
            </div>
          </div>
        </div>

        <!-- 谁可以看 -->
        <div class="mb-12px">
          <p class="text-13px color-#666 mb-8px">{{ t('dynamic.list.modal.visibility_label') }}</p>
          <n-select v-model:value="permission" :options="permissionOptions" size="small" />
        </div>

        <!-- 所在位置 -->
        <div class="mb-12px">
          <p class="text-13px color-#666 mb-8px">{{ t('dynamic.list.modal.location_placeholder') }}</p>
          <div class="flex items-center gap-8px">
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
          <p v-if="locateError" class="mt-6px text-12px color-#d03050">{{ locateError }}</p>
        </div>

        <!-- 可见时间范围 -->
        <div class="mb-16px">
          <p class="text-13px color-#666 mb-8px">{{ t('moments.page.visible_scope') }}</p>
          <n-radio-group v-model:value="visibleScope" size="small">
            <n-radio-button value="all">{{ t('dynamic.list.scope.all') }}</n-radio-button>
            <n-radio-button value="halfYear">{{ t('dynamic.list.scope.half_year') }}</n-radio-button>
            <n-radio-button value="threeDays">{{ t('dynamic.list.scope.three_days') }}</n-radio-button>
          </n-radio-group>
        </div>

        <n-flex justify="end" :size="10">
          <n-button @click="handlePublishClose">{{ t('moments.actions.cancel') }}</n-button>
          <n-button type="primary" :loading="isPublishing" :disabled="!isPublishValid" @click="handlePublish">
            {{ t('moments.page.publish') }}
          </n-button>
        </n-flex>

        <input ref="imageInputRef" type="file" accept="image/*" multiple class="hidden" @change="handleImageChange" />
        <input ref="videoInputRef" type="file" accept="video/*" multiple class="hidden" @change="handleVideoChange" />
      </div>
    </n-modal>

    <!-- ============ 签名编辑弹窗 ============ -->
    <n-modal
      v-model:show="showSignatureModal"
      preset="card"
      class="w-420px"
      :title="t('moments.page.signature_placeholder')">
      <n-input
        v-model:value="signatureDraft"
        type="textarea"
        :rows="3"
        :maxlength="200"
        show-count
        :placeholder="t('moments.page.signature_placeholder')" />
      <template #footer>
        <div class="flex justify-end gap-10px">
          <n-button size="small" @click="showSignatureModal = false">{{ t('moments.actions.cancel') }}</n-button>
          <n-button size="small" type="primary" :loading="signatureSaving" @click="saveSignature">
            {{ t('moments.page.signature_save') }}
          </n-button>
        </div>
      </template>
    </n-modal>
  </main>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import { NScrollbar } from 'naive-ui'
import { useUserStore } from '@/stores/user'
import { useFeedStore, type FeedItem } from '@/stores/feed'
import { useMomentStore } from '@/stores/moment'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { formatDateGroupLabel } from '@/utils/ComputedTime'
import { isWindows } from '@/utils/PlatformConstants'
import { useImageViewer } from '@/hooks/useImageViewer'
import { useVideoViewer } from '@/hooks/useVideoViewer'
import { useUpload } from '@/hooks/useUpload'
import { reverseGeocode, transformCoordinates } from '@/services/mapApi'
import { UploadSceneEnum, MsgEnum } from '@/enums'
import MomentCard from '@/components/common/MomentCard.vue'

const { t } = useI18n()
const router = useRouter()
const userStore = useUserStore()
const feedStore = useFeedStore()
const momentStore = useMomentStore()
const { openImageViewer } = useImageViewer()
const { openVideoViewer } = useVideoViewer()
const { uploadFile, isUploading, progress } = useUpload()

import { storeToRefs } from 'pinia'
const { feedList, feedOptions } = storeToRefs(feedStore)

// ==================== 布局 ====================
const actionBarStyle = computed(() =>
  isWindows()
    ? { position: 'absolute', top: '0', left: '0', right: '0' }
    : { position: 'absolute', top: '8px', right: '16px' }
)
const actionButtonsStyle = computed(() => (isWindows() ? { marginTop: '12px' } : {}))

// ==================== 时间线分组 ====================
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

// ==================== 新动态提示条 ====================
const newCount = ref(0)
const showNewTip = computed(() => newCount.value > 0)

const handleNewTipClick = async () => {
  newCount.value = 0
  await handleRefresh()
  const el = (scrollRef.value as any)?.scrollTo
  if (typeof el === 'function') (scrollRef.value as any).scrollTo({ top: 0, behavior: 'smooth' })
}

const scrollRef = ref<InstanceType<typeof NScrollbar> | null>(null)

// ==================== 列表操作 ====================
const loadMore = async () => {
  try {
    await feedStore.loadMore()
  } catch {
    window.$message?.error(t('dynamic.messages.refresh_fail'))
  }
}

const handleRefresh = async () => {
  try {
    await feedStore.getFeedList(true)
    feedStore.clearUnreadCount()
    feedStore.clearFeedUnreadStatus()
  } catch {
    window.$message?.error(t('dynamic.messages.refresh_fail'))
  }
}

const previewImage = async (images: string[], index: number) => {
  if (!images?.length) return
  await openImageViewer(images[index], [MsgEnum.IMAGE], images)
}

const handleVideoPlay = async (url: string) => {
  if (!url) return
  await openVideoViewer(url, [MsgEnum.VIDEO], [url])
}

const handleAvatarClick = (_uid: string) => {
  // 头像点击暂不跳转，避免进入空详情页
}

const handleDetail = async (feedId: string) => {
  if (!feedId) return
  await router.push({ name: 'dynamicDetailWithId', params: { id: feedId } })
}

// ==================== 封面 / 签名 ====================
const coverInputRef = ref<HTMLInputElement | null>(null)
const coverUploading = ref(false)

const triggerCoverPick = () => {
  if (coverUploading.value) return
  coverInputRef.value?.click()
}

const handleCoverChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  coverUploading.value = true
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
  } finally {
    coverUploading.value = false
  }
}

const showSignatureModal = ref(false)
const signatureDraft = ref('')
const signatureSaving = ref(false)

const openSignatureModal = () => {
  signatureDraft.value = momentStore.signature || ''
  showSignatureModal.value = true
}

const saveSignature = async () => {
  signatureSaving.value = true
  try {
    // 与个人签名（EditBio）保持一致：写入用户信息即可
    if (userStore.userInfo) userStore.userInfo.resume = signatureDraft.value.trim()
    momentStore.loadCover()
    window.$message?.success(t('moments.page.signature_success'))
    showSignatureModal.value = false
  } catch {
    window.$message?.error(t('moments.page.signature_fail'))
  } finally {
    signatureSaving.value = false
  }
}

// ==================== 发表 ====================
const showPublishModal = ref(false)
const publishContent = ref('')
const publishImages = ref<string[]>([])
const publishVideos = ref<string[]>([])
const publishLocation = ref('')
const permission = ref<'privacy' | 'open' | 'partVisible' | 'notAnyone'>('open')
const visibleScope = ref<'all' | 'halfYear' | 'threeDays'>('all')
const isPublishing = ref(false)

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
  showPublishModal.value = true
}

const handlePublishClose = () => {
  showPublishModal.value = false
  resetPublishForm()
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
    while (isUploading.value) await new Promise((r) => setTimeout(r, 150))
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
    while (isUploading.value) await new Promise((r) => setTimeout(r, 150))
    const url = await doUploadOne(file)
    if (url) publishVideos.value.push(url)
  }
}

// 定位
const isLocating = ref(false)
const locateError = ref('')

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
    showPublishModal.value = false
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

  const currentWindow = WebviewWindow.getCurrent()
  if (currentWindow) await currentWindow.show()
})
</script>

<style scoped lang="scss">
.moment-cover-default {
  background: linear-gradient(135deg, #4d6485 0%, #738dab 45%, #a3b8d0 100%);
}

.moment-cover-mask {
  background: linear-gradient(180deg, rgba(0, 0, 0, 0.34) 0%, rgba(0, 0, 0, 0) 42%, rgba(0, 0, 0, 0.3) 100%);
}

.moment-text-shadow {
  text-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);
}

.moment-new-tip {
  animation: momentTipIn 0.2s ease-out;
}

@keyframes momentTipIn {
  from {
    opacity: 0;
    transform: translateY(-6px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

.moment-scrollbar {
  overflow-x: hidden;
}
</style>

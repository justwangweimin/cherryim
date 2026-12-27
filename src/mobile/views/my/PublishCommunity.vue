<template>
  <MobileScaffold :show-footer="false">
    <template #header>
      <HeaderBar :isOfficial="false" border :hidden-right="true" :room-name="t('mobile_post.title')" />
    </template>

    <template #container>
      <div class="flex flex-col gap-1 overflow-auto h-full">
        <div class="flex flex-col p-16px gap-12px">
          <n-card
            class="rounded-12px p-0!"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="t('mobile_post.content.label')">
            <!-- 动态内容输入 -->
            <van-field
              v-model="feedContent"
              type="textarea"
              :placeholder="t('mobile_post.content.placeholder')"
              :maxlength="500"
              show-word-limit
              :rows="8"
              class="bg-transparent!"
              :autosize="feedAutosize" />
          </n-card>

          <!-- 媒体选择：图片 / 视频 -->
          <n-card
            class="p-0! rounded-12px"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="t('mobile_post.media_type.label')">
            <div class="flex items-center gap-12px mb-12px">
              <n-button
                size="small"
                secondary
                type="primary"
                :disabled="isUploading"
                :style="{ borderColor: '#13987f', color: '#13987f' }"
                @click="triggerImagePick">
                <template #icon>
                  <svg class="size-16px"><use href="#xiangce"></use></svg>
                </template>
                {{ t('dynamic.list.modal.pick_image') }}
              </n-button>
              <n-button
                size="small"
                secondary
                type="primary"
                :disabled="isUploading"
                :style="{ borderColor: '#13987f', color: '#13987f' }"
                @click="triggerVideoPick">
                <template #icon>
                  <svg class="size-16px"><use href="#video-one"></use></svg>
                </template>
                {{ t('dynamic.list.modal.pick_video') }}
              </n-button>
              <span v-if="isUploading" class="text-12px text-#999">
                {{ t('dynamic.list.modal.uploading', { progress }) }}
              </span>
            </div>

            <!-- 图片九宫格 -->
            <div v-if="imageUrls.length > 0" class="grid grid-cols-3 gap-6px max-w-320px">
              <div v-for="(img, idx) in imageUrls" :key="idx" class="relative aspect-square">
                <img :src="img" class="w-full h-full object-cover rounded-6px" />
                <div
                  class="absolute top-2px right-2px size-18px rounded-full bg-black/60 flex items-center justify-center cursor-pointer"
                  @click="removeImage(idx)">
                  <svg class="size-10px color-white"><use href="#close"></use></svg>
                </div>
              </div>
            </div>

            <!-- 视频九宫格（支持多个） -->
            <div v-if="videoUrls.length > 0" class="grid grid-cols-3 gap-6px max-w-320px">
              <div v-for="(vid, vidx) in videoUrls" :key="`v-${vidx}`" class="relative aspect-square">
                <video
                  :src="vid"
                  preload="metadata"
                  muted
                  playsinline
                  class="w-full h-full object-cover rounded-6px bg-black" />
                <div
                  class="absolute top-2px right-2px size-18px rounded-full bg-black/60 flex items-center justify-center cursor-pointer"
                  @click="removeVideo(vidx)">
                  <svg class="size-10px color-white"><use href="#close"></use></svg>
                </div>
              </div>
            </div>

            <input
              ref="imageInputRef"
              type="file"
              accept="image/*"
              multiple
              class="hidden"
              @change="handleImageChange" />
            <input
              ref="videoInputRef"
              type="file"
              accept="video/*"
              multiple
              class="hidden"
              @change="handleVideoChange" />
          </n-card>

          <!-- 所在位置 -->
          <n-card
            class="p-0! rounded-12px"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="t('dynamic.list.modal.location_placeholder')">
            <n-input
              v-model:value="feedLocation"
              :placeholder="t('dynamic.list.modal.location_placeholder')"
              :maxlength="100"
              :disabled="isLocating"
              clearable>
              <template #prefix>
                <svg class="size-16px color-#999"><use href="#local"></use></svg>
              </template>
              <template #suffix>
                <span
                  class="text-12px whitespace-nowrap pl-6px cursor-pointer"
                  :class="isLocating ? 'color-#999' : 'color-#13987f'"
                  @click="handleLocate">
                  {{ isLocating ? t('dynamic.list.modal.locating') : t('dynamic.list.modal.locate_me') }}
                </span>
              </template>
            </n-input>
            <div v-if="locateError" class="mt-6px text-12px color-#d03050">{{ locateError }}</div>
          </n-card>

          <!-- @提醒谁看 -->
          <n-card
            class="p-0! rounded-12px"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="t('dynamic.list.modal.mention_label')">
            <n-button
              size="small"
              strong
              secondary
              plain
              type="primary"
              class="w-full"
              :style="{ borderColor: '#13987f', color: '#13987f' }"
              @click="openMentionPicker">
              <template #icon>
                <svg class="size-16px"><use href="#aite"></use></svg>
              </template>
              {{ t('dynamic.list.modal.mention_select', { count: mentionUsers.length }) }}
            </n-button>
            <div v-if="mentionUsers.length > 0" class="mt-12px flex flex-wrap gap-8px">
              <n-tag
                v-for="user in mentionUsers"
                :key="user.uid"
                closeable
                type="success"
                size="small"
                round
                text-color="#13987f"
                @close="removeMentionUser(user.uid)">
                {{ getUserName(user) }}
              </n-tag>
            </div>
          </n-card>

          <!-- 可见时间 -->
          <n-card
            class="p-0! rounded-12px"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="t('dynamic.list.modal.scope_label')">
            <n-radio-group v-model:value="visibleScope">
              <n-space vertical :size="8">
                <n-radio value="all">{{ t('dynamic.list.scope.all') }}</n-radio>
                <n-radio value="halfYear">{{ t('dynamic.list.scope.half_year') }}</n-radio>
                <n-radio value="threeDays">{{ t('dynamic.list.scope.three_days') }}</n-radio>
              </n-space>
            </n-radio-group>
          </n-card>

          <!-- 权限选择 -->
          <n-card
            class="p-0! rounded-12px"
            content-class="p-16px"
            header-class="text-14px! pb-0!"
            :title="t('mobile_post.visibility.label')">
            <n-radio-group
              :value="permission"
              @update:value="
                (e) => {
                  permission = e
                  handlePermissionChange(e)
                }
              ">
              <n-radio class="w-full" value="open">{{ t('mobile_post.visibility.public') }}</n-radio>
              <n-radio class="w-full" value="partVisible">{{ t('mobile_post.visibility.selected') }}</n-radio>
              <n-radio class="w-full" value="notAnyone">{{ t('mobile_post.visibility.exclude') }}</n-radio>
              <n-radio class="w-full" value="privacy">{{ t('dynamic.list.permission.privacy') }}</n-radio>
            </n-radio-group>
          </n-card>

          <!-- 选择用户 -->
          <n-card
            v-if="permission === 'partVisible' || permission === 'notAnyone'"
            class="rounded-12px p-0!"
            content-class="p-16px!"
            header-class="text-14px! pb-0!"
            :title="
              permission === 'partVisible'
                ? t('mobile_post.visibility_selected_btn_label')
                : t('mobile_post.visibility_exclude_btn_label')
            ">
            <n-button
              size="small"
              strong
              secondary
              type="primary"
              plain
              @click="showUserSelectPopup = true"
              class="w-full"
              :style="{ borderColor: '#13987f', color: '#13987f' }">
              {{ t('mobile_post.visibility_select_btn', { count: selectedUsers.length }) }}
            </n-button>
            <div v-if="selectedUsers.length > 0" class="mt-12px flex flex-wrap gap-8px">
              <n-tag
                v-for="user in selectedUsers"
                :key="user.uid"
                closeable
                type="success"
                size="small"
                round
                closable
                text-color="#13987f"
                @close="removeSelectedUser(user.uid)">
                {{ getUserName(user) }}
              </n-tag>
            </div>
          </n-card>

          <!--  strong secondary round  -->
          <!-- 发布按钮 -->
          <n-grid :cols="2" x-gap="12">
            <n-gi>
              <n-button
                block
                secondary
                round
                size="large"
                @click="goBack"
                :style="{ borderColor: '#c8c9cc', color: '#666' }">
                {{ t('mobile_post.btn.cancel') }}
              </n-button>
            </n-gi>
            <n-gi>
              <n-button
                strong
                secondary
                round
                block
                size="large"
                :loading="isPublishing"
                :disabled="!isPublishValid"
                @click="handlePublish"
                :style="{ background: '#13987f', borderColor: '#13987f' }">
                {{ t('mobile_post.btn.publish') }}
              </n-button>
            </n-gi>
          </n-grid>
        </div>
      </div>
    </template>
  </MobileScaffold>

  <!-- 用户选择弹窗 -->
  <n-drawer
    v-model:show="showUserSelectPopup"
    class="rounded-t-20px!"
    :style="{ background: themeVars.cardColor }"
    position="bottom"
    round
    placement="bottom"
    default-height="80%">
    <n-drawer-content>
      <template #header>
        <n-flex justify="space-between">
          <n-h3>
            {{
              selectMode === 'mention'
                ? t('dynamic.list.modal.mention_modal_title')
                : t('mobile_post.select_users.title')
            }}
          </n-h3>
          <n-button strong secondary type="primary" size="small" @click="confirmUserSelection">
            {{ t('mobile_post.select_users.btn.done') }}
          </n-button>
        </n-flex>
      </template>
      <n-space vertical :size="16">
        <!-- 搜索框 -->
        <n-input
          size="large"
          v-model:value="activeSearchKeyword"
          :placeholder="t('mobile_post.select_users.search_placeholder')" />

        <!-- 用户列表 -->
        <div class="flex-1 overflow-y-auto">
          <n-checkbox-group :value="activeSelectedIds" @update:value="(v) => (activeSelectedIds = v as string[])">
            <n-list hoverable clickable class="bg-transparent" :bordered="false">
              <n-list-item v-for="user in filteredContactsList" :key="user.uid" @click="toggleUser(user.uid)">
                <n-flex class="flex items-center justify-between w-full" :gap="10">
                  <n-avatar size="medium" class="shrink-0" :src="getUserAvatar(user)" round />

                  <div class="grow overflow-hidden">
                    <n-text class="truncate block">
                      {{ getUserName(user) }}
                    </n-text>
                    <n-text depth="3" v-if="user.remark" class="text-12px">{{ user.remark }}</n-text>
                  </div>

                  <n-checkbox :value="user.uid" class="shrink-0" @click.stop />
                </n-flex>
              </n-list-item>
            </n-list>
          </n-checkbox-group>
          <!-- 空状态 -->
          <van-empty v-if="filteredContactsList.length === 0" :description="t('mobile_post.empty')" />
        </div>
      </n-space>
    </n-drawer-content>
  </n-drawer>
</template>

<script setup lang="ts">
import { useRouter } from 'vue-router'
import { showToast } from 'vant'
import { useFeedStore } from '@/stores/feed'
import { useContactStore } from '@/stores/contacts'
import { useGroupStore } from '@/stores/group'
import { useUpload } from '@/hooks/useUpload'
import { reverseGeocode, transformCoordinates } from '@/services/mapApi'
import { UploadSceneEnum } from '@/enums'
import { AvatarUtils } from '@/utils/AvatarUtils'
import type { FriendItem } from '@/services/types'
import 'vant/lib/index.css' // Vant UI 样式
import { useI18n } from 'vue-i18n'
import { useThemeVars } from 'naive-ui'

const themeVars = useThemeVars()

const { t } = useI18n()

const router = useRouter()
const feedAutosize = { minHeight: 150, maxHeight: 300 }
const feedStore = useFeedStore()
const contactStore = useContactStore()
const groupStore = useGroupStore()
const { uploadFile, isUploading, progress } = useUpload()

// 响应式数据
const feedContent = ref('')
const isPublishing = ref(false)

// 媒体
const MAX_IMAGES = 9
const MAX_VIDEOS = 9
const feedMediaType = ref<0 | 1 | 2>(0)
const imageUrls = ref<string[]>([])
const videoUrls = ref<string[]>([])
const imageInputRef = ref<HTMLInputElement | null>(null)
const videoInputRef = ref<HTMLInputElement | null>(null)

// 位置与可见时间
const feedLocation = ref('')
const visibleScope = ref<'all' | 'halfYear' | 'threeDays'>('all')

// 定位：一键取当前坐标并反查地址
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
    // 取坐标（外面再套一层硬超时：部分 WebView 的定位回调可能永不返回）
    const position = await Promise.race<GeolocationPosition>([
      new Promise<GeolocationPosition>((resolve, reject) => {
        navigator.geolocation.getCurrentPosition(resolve, reject, {
          enableHighAccuracy: true,
          timeout: 10000,
          maximumAge: 60000
        })
      }),
      new Promise<GeolocationPosition>((_, reject) => {
        setTimeout(() => reject({ code: 3 }), 12000)
      })
    ])
    const { latitude, longitude } = position.coords
    // WGS84 -> GCJ02，再反查地址
    const transformed = await transformCoordinates(latitude, longitude)
    const geo = await reverseGeocode(transformed.lat, transformed.lng)
    const address = geo?.formatted_addresses?.recommend || geo?.formatted_addresses?.rough || geo?.address || ''
    if (!address) {
      // 没拿到地址时退回坐标，用户仍可手动改写
      feedLocation.value = `${transformed.lat.toFixed(5)},${transformed.lng.toFixed(5)}`
      showToast(t('dynamic.list.modal.locate_fallback'))
    } else {
      feedLocation.value = address
    }
  } catch (error: any) {
    const code = error?.code
    if (code === 1) locateError.value = t('dynamic.list.modal.locate_denied')
    else if (code === 3) locateError.value = t('dynamic.list.modal.locate_timeout')
    else locateError.value = t('dynamic.list.modal.locate_failed')
  } finally {
    isLocating.value = false
  }
}

// 权限相关
const permission = ref<'privacy' | 'open' | 'partVisible' | 'notAnyone'>('open')
const showUserSelectPopup = ref(false)
const selectedUserIds = ref<string[]>([])
const selectedUsers = ref<FriendItem[]>([])
const userSearchKeyword = ref('')

// @提醒
const mentionUids = ref<string[]>([])
const mentionUsers = ref<FriendItem[]>([])
const mentionSearchKeyword = ref('')
const selectMode = ref<'permission' | 'mention'>('permission')

// 选人抽屉：当前模式下的搜索关键字
const activeSearchKeyword = computed({
  get: () => (selectMode.value === 'mention' ? mentionSearchKeyword.value : userSearchKeyword.value),
  set: (val: string) => {
    if (selectMode.value === 'mention') mentionSearchKeyword.value = val
    else userSearchKeyword.value = val
  }
})

// 选人抽屉：当前模式下的已选ID
const activeSelectedIds = computed<string[]>({
  get: () => (selectMode.value === 'mention' ? mentionUids.value : selectedUserIds.value),
  set: (val: string[]) => {
    if (selectMode.value === 'mention') mentionUids.value = val
    else selectedUserIds.value = val
  }
})

// 过滤后的联系人列表
const filteredContactsList = computed(() => {
  // 过滤掉 uid 为 1 的好友
  const validContacts = contactStore.contactsList.filter((user) => user.uid !== '1')

  const keyword = activeSearchKeyword.value.trim().toLowerCase()
  if (!keyword) return validContacts

  return validContacts.filter((user) => {
    const userInfo = groupStore.getUserInfo(user.uid)
    const name = userInfo?.name || user.remark || user.uid || ''
    return name.toLowerCase().includes(keyword) || user.uid.toLowerCase().includes(keyword)
  })
})

// 获取用户头像
const getUserAvatar = (user: FriendItem) => {
  const userInfo = groupStore.getUserInfo(user.uid)
  return AvatarUtils.getAvatarUrl(userInfo?.avatar || '')
}

// 获取用户名称
const getUserName = (user: FriendItem) => {
  const userInfo = groupStore.getUserInfo(user.uid)
  return userInfo?.name || user.remark || user.uid || t('mobile_post.unknown_user')
}

// 验证发布内容是否有效（文字或素材至少一项）
const isPublishValid = computed(() => {
  if (isUploading.value) return false
  return feedContent.value.trim().length > 0 || imageUrls.value.length > 0 || videoUrls.value.length > 0
})

// 处理权限变化
const handlePermissionChange = (value: string) => {
  // 如果切换到公开，清空已选用户
  if (value === 'open') {
    selectedUserIds.value = []
    selectedUsers.value = []
  }
}

// 切换用户选择
const toggleUser = (uid: string) => {
  const list = selectMode.value === 'mention' ? mentionUids.value : selectedUserIds.value
  const index = list.indexOf(uid)
  if (index > -1) list.splice(index, 1)
  else list.push(uid)
}

// 确认用户选择
const confirmUserSelection = () => {
  if (selectMode.value === 'mention') {
    mentionUsers.value = contactStore.contactsList.filter((user) => mentionUids.value.includes(user.uid))
  } else {
    selectedUsers.value = contactStore.contactsList.filter((user) => selectedUserIds.value.includes(user.uid))
  }
  showUserSelectPopup.value = false
}

// 移除已选用户
const removeSelectedUser = (uid: string) => {
  const index = selectedUserIds.value.indexOf(uid)
  if (index > -1) selectedUserIds.value.splice(index, 1)
  selectedUsers.value = selectedUsers.value.filter((user) => user.uid !== uid)
}

// 移除@提醒用户
const removeMentionUser = (uid: string) => {
  const index = mentionUids.value.indexOf(uid)
  if (index > -1) mentionUids.value.splice(index, 1)
  mentionUsers.value = mentionUsers.value.filter((user) => user.uid !== uid)
}

// 打开@提醒选人
const openMentionPicker = () => {
  selectMode.value = 'mention'
  showUserSelectPopup.value = true
}

// ==================== 媒体上传 ====================
const syncMediaType = () => {
  // 图片与视频可共存，有视频即视为视频动态，仅有图片视为图片动态
  if (videoUrls.value.length > 0) feedMediaType.value = 2
  else if (imageUrls.value.length > 0) feedMediaType.value = 1
  else feedMediaType.value = 0
}

const triggerImagePick = () => {
  if (isUploading.value) {
    showToast(t('dynamic.messages.uploading_wait'))
    return
  }
  imageInputRef.value?.click()
}

const triggerVideoPick = () => {
  if (isUploading.value) {
    showToast(t('dynamic.messages.uploading_wait'))
    return
  }
  videoInputRef.value?.click()
}

const doUploadOne = async (file: File): Promise<string> => {
  const res: any = await uploadFile(file, { scene: UploadSceneEnum.CHAT })
  return res?.downloadUrl || res?.url || ''
}

const handleImageChange = async (e: Event) => {
  const input = e.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (files.length === 0) return

  const remain = MAX_IMAGES - imageUrls.value.length
  if (remain <= 0) {
    showToast(t('dynamic.messages.image_limit', { count: MAX_IMAGES }))
    return
  }
  const picked = files.slice(0, remain)

  for (const file of picked) {
    if (!file.type.startsWith('image/')) {
      showToast(t('dynamic.messages.only_image'))
      continue
    }
    try {
      const url = await doUploadOne(file)
      if (url) imageUrls.value.push(url)
    } catch (err) {
      console.error('上传图片失败:', err)
      showToast(t('dynamic.messages.upload_fail'))
    }
    // 等待上传状态释放，避免并发上传被拒绝
    let guard = 0
    while (isUploading.value && guard < 100) {
      await new Promise((r) => setTimeout(r, 100))
      guard++
    }
  }
  syncMediaType()
}

const handleVideoChange = async (e: Event) => {
  const input = e.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (files.length === 0) return

  const remain = MAX_VIDEOS - videoUrls.value.length
  if (remain <= 0) {
    showToast(t('dynamic.messages.video_limit', { count: MAX_VIDEOS }))
    return
  }
  const picked = files.slice(0, remain)

  for (const file of picked) {
    if (!file.type.startsWith('video/')) {
      showToast(t('dynamic.messages.only_video'))
      continue
    }
    try {
      const url = await doUploadOne(file)
      if (url) videoUrls.value.push(url)
    } catch (err) {
      console.error('上传视频失败:', err)
      showToast(t('dynamic.messages.upload_fail'))
    }
    // 等待上传状态释放，避免并发上传被拒绝
    let guard = 0
    while (isUploading.value && guard < 200) {
      await new Promise((r) => setTimeout(r, 100))
      guard++
    }
  }
  syncMediaType()
}

const removeImage = (idx: number) => {
  imageUrls.value.splice(idx, 1)
  syncMediaType()
}

const removeVideo = (idx: number) => {
  videoUrls.value.splice(idx, 1)
  syncMediaType()
}

// 返回上一页
const goBack = () => {
  router.back()
}

// 发布动态
const handlePublish = async () => {
  // 验证内容：文字与素材不能同时为空
  if (!feedContent.value.trim() && imageUrls.value.length === 0 && videoUrls.value.length === 0) {
    showToast(t('mobile_post.error.required'))
    return
  }

  // 验证权限设置
  if ((permission.value === 'partVisible' || permission.value === 'notAnyone') && selectedUsers.value.length === 0) {
    showToast(
      permission.value === 'partVisible'
        ? t('mobile_post.error.select_visible_users')
        : t('mobile_post.error.select_exclude_users')
    )
    return
  }

  isPublishing.value = true

  try {
    const feedData: any = {
      content: feedContent.value.trim(),
      mediaType: feedMediaType.value,
      permission: permission.value,
      visibleScope: visibleScope.value
    }

    if (feedLocation.value.trim()) feedData.location = feedLocation.value.trim()
    if (mentionUids.value.length > 0) feedData.mentionUids = mentionUids.value.map((id) => Number(id))

    // 素材：图片与视频可同时存在，统一提交（图片在前、视频在后）
    const mediaList = [...imageUrls.value, ...videoUrls.value]
    if (mediaList.length > 0) {
      feedData.urls = mediaList
      feedData.images = mediaList
      if (videoUrls.value.length > 0) {
        feedData.videoUrl = videoUrls.value[0]
      }
    }

    // 添加权限限制的用户ID列表
    if (permission.value === 'partVisible' || permission.value === 'notAnyone') {
      feedData.uidList = selectedUsers.value.map((user) => Number(user.uid))
    }

    // 调用 store 的发布方法，会自动刷新列表
    await feedStore.publishFeed(feedData)

    showToast(t('mobile_post.success.publish_success'))

    // 返回上一页
    router.back()
  } catch (error) {
    console.error('发布动态失败:', error)
    showToast(t('mobile_post.error.publish_failed'))
  } finally {
    isPublishing.value = false
  }
}

// 初始化
onMounted(async () => {
  // 加载联系人列表
  try {
    await contactStore.getContactList(true)
  } catch (error) {
    console.error('加载联系人列表失败:', error)
  }
})
</script>

<style scoped>
.user-item {
  transition: background-color 0.2s;
}

.user-item:active {
  background-color: #f5f5f5;
}

.custom-rounded {
  border-top-left-radius: 20px !important; /* 左上角 */
  border-top-right-radius: 20px !important;
  overflow: hidden;
}
</style>

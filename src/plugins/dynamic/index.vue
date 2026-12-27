<template>
  <main class="size-full rounded-8px bg-#fff dark:bg-#303030" data-tauri-drag-region>
    <!-- 头像栏 -->
    <div class="flex flex-col h-32vh relative" data-tauri-drag-region>
      <div class="flex h-95% w-full relative" data-tauri-drag-region>
        <ActionBar
          :style="actionBarStyle"
          :shrink="false"
          :max-w="true"
          :icon-color="'white'"
          :top-win-label="WebviewWindow.getCurrent().label"
          :current-label="WebviewWindow.getCurrent().label">
          <div class="w-fit flex-center gap-16px" :style="actionButtonsStyle">
            <div class="cursor-pointer ms-15px px-4px flex-center" @click="handleInfoTip">
              <n-popover trigger="hover">
                <template #trigger>
                  <n-badge :value="unreadCount" :max="100" :show="unreadCount > 0">
                    <svg class="size-17px color-white">
                      <use href="#remind"></use>
                    </svg>
                  </n-badge>
                </template>
                <span>{{ t('dynamic.list.actions.comment_notice') }}</span>
              </n-popover>
            </div>

            <div class="cursor-pointer px-4px flex-center" @click="handleAddFeedClick">
              <n-popover trigger="hover">
                <template #trigger>
                  <svg class="size-23px color-white text-white">
                    <use href="#plus"></use>
                  </svg>
                </template>
                <span>{{ t('dynamic.list.actions.publish') }}</span>
              </n-popover>
            </div>

            <div class="cursor-pointer px-4px flex-center" @click="handleRefresh">
              <n-popover trigger="hover">
                <template #trigger>
                  <svg class="size-17px color-white"><use href="#refresh"></use></svg>
                </template>
                <span>{{ t('dynamic.list.actions.refresh') }}</span>
              </n-popover>
            </div>
          </div>
        </ActionBar>
        <div data-tauri-drag-region class="size-full flex-center bg-#90909048 dark:bg-[#202020]">
          <!-- TODO: 默认的图片是这个格式，如果动态替换需要更改对应其他的格式 -->
          <img data-tauri-drag-region class="size-76% object-contain" src="/cherryim.png" alt="" />
        </div>
      </div>
      <div data-tauri-drag-region class="flex absolute right-20px bottom-0 gap-15px">
        <div class="text-#fff items-center flex">
          {{ userStore.userInfo?.name }}
        </div>
        <div>
          <n-avatar :size="65" round bordered :src="AvatarUtils.getAvatarUrl(userStore.userInfo!.avatar)" />
        </div>
      </div>
    </div>

    <!-- 动态列表 -->
    <div class="flex flex-col items-center h-full mt-15px">
      <n-scrollbar style="max-height: calc(100vh / var(--page-scale, 1) - 272px)" class="w-full">
        <DynamicList
          mode="pc"
          :avatar-size="42"
          item-class="w-full mb-10px px-32px py-10px box-border cursor-pointer"
          :empty-text="t('dynamic.list.empty')"
          :show-loaded-all="false"
          :single-image-size="{ width: '200px', height: '200px' }"
          :grid-image-size="{ width: '136px', height: '136px' }"
          :video-size="{ width: '200px', height: '200px' }"
          grid-max-width="max-width: 420px"
          single-image-class="rounded-4px"
          grid-image-class="rounded-4px"
          video-class="rounded-4px"
          play-icon-size="w-48px h-48px"
          play-icon-inner-size="size-24px"
          @preview-image="previewImage"
          @video-play="handleVideoPlay"
          @load-more="loadMore"
          @item-click="handleItemClick" />
      </n-scrollbar>
    </div>

    <!-- 添加动态弹窗 -->
    <n-modal v-model:show="showAddFeedModal" class="w-80vw border-rd-8px">
      <div class="bg-[--bg-popover] p-20px box-border flex flex-col">
        <div class="flex justify-between items-center mb-20px">
          <h3 class="text-18px font-bold text-[--text-color]">{{ t('dynamic.list.modal.add_title') }}</h3>
          <n-button text @click="handleCloseModal">
            <template #icon>
              <n-icon>
                <svg class="size-16px">
                  <use href="#close"></use>
                </svg>
              </n-icon>
            </template>
          </n-button>
        </div>

        <!-- 动态内容输入 -->
        <n-input
          v-model:value="newFeedContent"
          type="textarea"
          :placeholder="t('dynamic.list.modal.content_placeholder')"
          :rows="4"
          :maxlength="500"
          show-count
          class="mb-15px" />

        <!-- 媒体素材区域 -->
        <div class="mb-15px">
          <div class="flex items-center gap-10px mb-10px">
            <n-button size="small" :disabled="isUploading" @click="triggerImagePick">
              <template #icon>
                <n-icon>
                  <svg class="size-16px"><use href="#xiangce"></use></svg>
                </n-icon>
              </template>
              {{ t('dynamic.list.modal.pick_image') }}
            </n-button>
            <n-button size="small" :disabled="isUploading" @click="triggerVideoPick">
              <template #icon>
                <n-icon>
                  <svg class="size-16px"><use href="#video-one"></use></svg>
                </n-icon>
              </template>
              {{ t('dynamic.list.modal.pick_video') }}
            </n-button>
            <span v-if="isUploading" class="text-12px text-[--text-color-3]">
              {{ t('dynamic.list.modal.uploading', { progress }) }}
            </span>
          </div>

          <!-- 图片九宫格 -->
          <div v-if="imageUrls.length > 0" class="grid grid-cols-3 gap-6px max-w-360px">
            <div v-for="(url, index) in imageUrls" :key="url + index" class="relative aspect-square">
              <img :src="url" class="size-full object-cover rounded-4px" />
              <div
                class="absolute top-2px right-2px size-18px rounded-full bg-#000000a0 color-white flex-center cursor-pointer text-12px"
                @click.stop="removeImage(index)">
                ×
              </div>
            </div>
          </div>

          <!-- 视频预览（支持多个） -->
          <div v-if="videoUrls.length > 0" class="grid grid-cols-3 gap-6px max-w-360px">
            <div v-for="(url, index) in videoUrls" :key="url + index" class="relative aspect-square">
              <video :src="url" class="size-full object-cover rounded-4px bg-#1f1f1f" controls preload="metadata" />
              <div
                class="absolute top-2px right-2px size-18px rounded-full bg-#000000a0 color-white flex-center cursor-pointer text-12px"
                @click.stop="removeVideo(index)">
                ×
              </div>
            </div>
          </div>
        </div>

        <!-- 权限选择 -->
        <div class="mb-15px">
          <p class="text-14px text-[--text-color] mb-10px">{{ t('dynamic.list.modal.visibility_label') }}</p>
          <n-select
            v-model:value="permission"
            :options="permissionOptions"
            :placeholder="t('dynamic.list.modal.visibility_placeholder')"
            @update:value="handlePermissionChange" />
        </div>

        <!-- 所在位置 -->
        <div class="mb-15px">
          <p class="text-14px text-[--text-color] mb-10px">{{ t('dynamic.list.modal.location_placeholder') }}</p>
          <div class="flex items-center gap-10px">
            <n-input
              v-model:value="feedLocation"
              :placeholder="t('dynamic.list.modal.location_placeholder')"
              :maxlength="100"
              :disabled="isLocating"
              clearable
              class="flex-1" />
            <n-button size="small" :loading="isLocating" @click="handleLocate">
              {{ t('dynamic.list.modal.locate_me') }}
            </n-button>
          </div>
          <p v-if="locateError" class="mt-6px text-12px color-#d03050">{{ locateError }}</p>
        </div>

        <!-- 可见时间窗 -->
        <div class="mb-15px">
          <p class="text-14px text-[--text-color] mb-10px">{{ t('dynamic.list.modal.scope_label') }}</p>
          <n-radio-group v-model:value="visibleScope" size="small">
            <n-radio-button value="all">{{ t('dynamic.list.scope.all') }}</n-radio-button>
            <n-radio-button value="halfYear">{{ t('dynamic.list.scope.half_year') }}</n-radio-button>
            <n-radio-button value="threeDays">{{ t('dynamic.list.scope.three_days') }}</n-radio-button>
          </n-radio-group>
        </div>

        <!-- 选择用户列表 -->
        <div v-if="permission === 'partVisible' || permission === 'notAnyone'" class="mb-15px">
          <p class="text-14px text-[--text-color] mb-10px">
            {{
              permission === 'partVisible'
                ? t('dynamic.list.modal.select_visible')
                : t('dynamic.list.modal.select_hidden')
            }}
          </p>
          <n-button @click="openPermissionPicker" size="small">
            {{ t('dynamic.list.modal.selected_count', { count: selectedUsers.length }) }}
          </n-button>
          <div v-if="enrichedSelectedUsers.length > 0" class="mt-10px">
            <n-tag
              v-for="user in enrichedSelectedUsers"
              :key="user.uid"
              closable
              @close="removeSelectedUser(user.uid)"
              class="mr-5px mb-5px">
              {{ user.name }}
            </n-tag>
          </div>
        </div>

        <!-- @提醒 -->
        <div class="mb-15px">
          <p class="text-14px text-[--text-color] mb-10px">{{ t('dynamic.list.modal.mention_label') }}</p>
          <n-button size="small" @click="openMentionPicker">
            {{ t('dynamic.list.modal.mention_select', { count: mentionUsers.length }) }}
          </n-button>
          <div v-if="mentionUsers.length > 0" class="mt-10px">
            <n-tag
              v-for="user in mentionUsers"
              :key="user.uid"
              closable
              @close="removeMentionUser(user.uid)"
              class="mr-5px mb-5px">
              {{ groupStore.getUserInfo(user.uid)?.name || user.remark || user.uid }}
            </n-tag>
          </div>
        </div>

        <!-- 操作按钮 -->
        <n-flex justify="end" :size="10">
          <n-button @click="handleCloseModal">{{ t('dynamic.list.buttons.cancel') }}</n-button>
          <n-button type="primary" :loading="isPublishing" :disabled="!isPublishValid" @click="handlePublishFeed">
            {{ t('dynamic.list.buttons.publish') }}
          </n-button>
        </n-flex>
        <!-- 隐藏的文件选择控件 -->
        <input ref="imageInputRef" type="file" accept="image/*" multiple class="hidden" @change="handleImageChange" />
        <input ref="videoInputRef" type="file" accept="video/*" multiple class="hidden" @change="handleVideoChange" />
      </div>
    </n-modal>

    <!-- 用户选择弹窗（权限范围 / @提醒 共用） -->
    <n-modal v-model:show="showUserSelectModal" class="w-75vw border-rd-8px">
      <div class="bg-[--bg-popover] p-20px box-border flex flex-col">
        <div class="flex justify-between items-center mb-20px">
          <h3 class="text-16px font-bold text-[--text-color]">
            {{
              mentionMode === 'mention'
                ? t('dynamic.list.modal.mention_modal_title')
                : t('dynamic.list.modal.user_modal_title')
            }}
          </h3>
          <n-button text @click="showUserSelectModal = false">
            <template #icon>
              <n-icon>
                <svg class="size-16px">
                  <use href="#close"></use>
                </svg>
              </n-icon>
            </template>
          </n-button>
        </div>

        <!-- 搜索框 -->
        <n-input
          v-model:value="activeSearchKeyword"
          :placeholder="t('dynamic.list.modal.user_search_placeholder')"
          class="mb-15px"
          clearable>
          <template #prefix>
            <n-icon>
              <svg>
                <use href="#search"></use>
              </svg>
            </n-icon>
          </template>
        </n-input>

        <!-- 用户列表 -->
        <n-scrollbar style="max-height: 400px">
          <n-checkbox-group v-model:value="activeSelectedIds">
            <n-flex vertical :size="8">
              <div
                v-for="user in activeFilteredContacts"
                :key="user.uid"
                class="user-item p-10px rounded-6px hover:bg-[--hover-color]">
                <n-checkbox :value="user.uid" class="w-full">
                  <n-flex align="center" :size="10">
                    <n-avatar
                      :size="36"
                      round
                      :src="AvatarUtils.getAvatarUrl(groupStore.getUserInfo(user.uid)?.avatar || '')" />
                    <div>
                      <p class="text-14px font-medium text-[--text-color]">
                        {{ groupStore.getUserInfo(user.uid)?.name || user.remark || user.uid }}
                      </p>
                      <p class="text-12px text-gray-500">{{ user.uid }}</p>
                    </div>
                  </n-flex>
                </n-checkbox>
              </div>
            </n-flex>
          </n-checkbox-group>
        </n-scrollbar>

        <!-- 确认按钮 -->
        <n-flex justify="end" :size="10" class="mt-15px">
          <n-button @click="showUserSelectModal = false">{{ t('dynamic.list.buttons.cancel') }}</n-button>
          <n-button type="primary" @click="confirmUserSelection">
            {{ t('dynamic.list.buttons.confirm_with_count', { count: activeSelectedIds.length }) }}
          </n-button>
        </n-flex>
      </div>
    </n-modal>

    <!-- 评论通知弹出框 - 只显示远程推送过来的评论记录 -->
    <n-modal v-model:show="showCommentModal" class="w-75vw border-rd-8px">
      <div class="bg-[--bg-popover] h-full p-6px box-border flex flex-col">
        <div class="flex justify-between items-center mb-15px">
          <h3 class="text-16px font-bold">{{ t('dynamic.list.modal.comment_notice_title') }}</h3>
          <n-button text @click="showCommentModal = false">
            <template #icon>
              <n-icon>
                <use href="#close"></use>
              </n-icon>
            </template>
          </n-button>
        </div>

        <!-- 通知列表 -->
        <n-scrollbar style="max-height: 500px">
          <div v-if="notifications.length === 0" class="text-center text-gray-500 py-40px">
            <div class="text-16px mb-10px">{{ t('dynamic.list.modal.comment_notice_empty_title') }}</div>
            <div class="text-12px">{{ t('dynamic.list.modal.comment_notice_empty_desc') }}</div>
          </div>
          <div v-else>
            <n-flex
              vertical
              v-for="item in notifications"
              :key="item.id"
              class="p-12px border-b border-[--line-color] hover:bg-[--hover-color] transition-colors cursor-pointer"
              @click="handleNotificationClick(item)">
              <n-flex align="center">
                <n-avatar :size="36" round :src="AvatarUtils.getAvatarUrl(item.operatorAvatar)" />
                <div class="ml-10px flex-1">
                  <p class="text-14px font-medium">
                    {{ item.operatorName }}
                    <span class="text-12px text-gray-500 ml-6px">
                      {{ item.type === 'like' ? t('dynamic.list.notice.liked') : t('dynamic.list.notice.commented') }}
                    </span>
                  </p>
                  <p class="text-12px text-gray-500">{{ formatTime(item.createTime) }}</p>
                </div>
                <n-tag v-if="!item.isRead" size="small" type="error" round>{{ t('dynamic.list.notice.unread') }}</n-tag>
              </n-flex>
              <p v-if="item.commentContent" class="text-14px mt-8px text-[--text-color] break-words">
                {{ item.commentContent }}
              </p>
              <p v-else class="text-12px mt-8px text-[--text-color-3] break-words">
                {{ t('dynamic.list.notice.feed_prefix') }}{{ item.feedContent }}
              </p>
            </n-flex>
          </div>
        </n-scrollbar>
      </div>
    </n-modal>
  </main>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import { useRouter } from 'vue-router'
import { useUserStore } from '@/stores/user.ts'
import { useContactStore } from '@/stores/contacts.ts'
import { useFeedStore } from '@/stores/feed.ts'
import { useFeedNotificationStore } from '@/stores/feedNotification'
import { useGroupStore } from '@/stores/group.ts'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { formatTimestamp } from '@/utils/ComputedTime'
import { isWindows } from '@/utils/PlatformConstants'
import { useImageViewer } from '@/hooks/useImageViewer'
import { useVideoViewer } from '@/hooks/useVideoViewer'
import { useUpload } from '@/hooks/useUpload'
import { reverseGeocode, transformCoordinates } from '@/services/mapApi'
import { UploadSceneEnum, MsgEnum } from '@/enums'
import type { FriendItem } from '@/services/types'
import { storeToRefs } from 'pinia'
import DynamicList from '@/components/common/DynamicList.vue'

const { t } = useI18n()
const router = useRouter()
const userStore = useUserStore()
const contactStore = useContactStore()
const feedStore = useFeedStore()
const groupStore = useGroupStore()

const { unreadCount } = storeToRefs(feedStore)
const feedNotificationStore = useFeedNotificationStore()
const { notifications } = storeToRefs(feedNotificationStore)
const { openImageViewer } = useImageViewer()
const { openVideoViewer } = useVideoViewer()
const { uploadFile, isUploading, progress } = useUpload()
const actionBarStyle = computed(() => {
  if (isWindows()) {
    return {
      position: 'absolute',
      top: '0',
      left: '0',
      right: '0'
    }
  }
  return {
    position: 'absolute',
    top: '8px',
    right: '16px'
  }
})

const actionButtonsStyle = computed(() => {
  if (isWindows()) {
    return {
      marginTop: '12px'
    }
  }
  return {}
})

const showCommentModal = ref(false)

// 添加动态相关状态
const showAddFeedModal = ref(false)
const newFeedContent = ref('')
const isPublishing = ref(false)

// 媒体类型: 0-纯文本, 1-图片, 2-视频
const feedMediaType = ref<0 | 1 | 2>(0)
const imageUrls = ref<string[]>([])
const videoUrls = ref<string[]>([])
const visibleScope = ref<'all' | 'halfYear' | 'threeDays'>('all')

// 所在位置：支持手动填写与一键定位
const feedLocation = ref('')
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
    // 外层硬超时兜底：避免拿不到回调时按钮一直停在加载态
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
    const transformed = await transformCoordinates(latitude, longitude)
    const geo = await reverseGeocode(transformed.lat, transformed.lng)
    const address = geo?.formatted_addresses?.recommend || geo?.formatted_addresses?.rough || geo?.address || ''
    if (!address) {
      feedLocation.value = `${transformed.lat.toFixed(5)},${transformed.lng.toFixed(5)}`
      window.$message?.info(t('dynamic.list.modal.locate_fallback'))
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

// 文件选择控件
const imageInputRef = ref<HTMLInputElement | null>(null)
const videoInputRef = ref<HTMLInputElement | null>(null)

// 权限设置
const permission = ref<'privacy' | 'open' | 'partVisible' | 'notAnyone'>('open')
const permissionOptions = computed(() => [
  { label: t('dynamic.list.permission.privacy'), value: 'privacy' },
  { label: t('dynamic.list.permission.open'), value: 'open' },
  { label: t('dynamic.list.permission.part_visible'), value: 'partVisible' },
  { label: t('dynamic.list.permission.not_anyone'), value: 'notAnyone' }
])

// 用户选择相关
const showUserSelectModal = ref(false)
const selectedUserIds = ref<string[]>([])
const selectedUsers = ref<FriendItem[]>([])
const userSearchKeyword = ref('')

// @提醒相关
const mentionUids = ref<string[]>([])
const mentionUsers = ref<FriendItem[]>([])
const mentionSearchKeyword = ref('')
const mentionMode = ref<'mention' | 'permission'>('permission')

// const titleList = computed(() => [
//   {
//     label: '动态',
//     total: feedStats.value.total
//   },
//   {
//     label: '关注',
//     total: feedStats.value.followCount
//   },
//   {
//     label: '粉丝',
//     total: feedStats.value.fansCount
//   }
// ])

// 验证发布内容是否有效（文字或素材至少有一项，且上传不在进行中）
const isPublishValid = computed(() => {
  if (isUploading.value) return false
  const hasText = newFeedContent.value.trim().length > 0
  const hasMedia = imageUrls.value.length > 0 || videoUrls.value.length > 0
  return hasText || hasMedia
})

// 选人弹窗：当前模式下的搜索关键字
const activeSearchKeyword = computed({
  get: () => (mentionMode.value === 'mention' ? mentionSearchKeyword.value : userSearchKeyword.value),
  set: (val: string) => {
    if (mentionMode.value === 'mention') mentionSearchKeyword.value = val
    else userSearchKeyword.value = val
  }
})

// 选人弹窗：当前模式下的已选ID
const activeSelectedIds = computed({
  get: () => (mentionMode.value === 'mention' ? mentionUids.value : selectedUserIds.value),
  set: (val: string[]) => {
    if (mentionMode.value === 'mention') mentionUids.value = val
    else selectedUserIds.value = val
  }
})

// 选人弹窗：当前模式下的联系人列表
const activeFilteredContacts = computed(() => {
  const keyword = activeSearchKeyword.value.trim().toLowerCase()
  const validContacts = contactStore.contactsList.filter((user) => user.uid !== '1')
  if (!keyword) return validContacts
  return validContacts.filter((user) => {
    const name = groupStore.getUserInfo(user.uid)?.name || user.remark || user.uid || ''
    return name.toLowerCase().includes(keyword) || user.uid.toLowerCase().includes(keyword)
  })
})

// 丰富selectedUsers数据，添加name属性
const enrichedSelectedUsers = computed(() => {
  return selectedUsers.value.map((user) => {
    const userInfo = groupStore.getUserInfo(user.uid)
    return {
      ...user,
      name: userInfo?.name || user.remark || user.uid || t('dynamic.common.unknown_user')
    }
  })
})

// 格式化时间显示（评论弹窗使用） - 使用项目统一的时间格式化函数
const formatTime = (timestamp: number) => {
  return formatTimestamp(timestamp)
}

/**
 * 加载更多朋友圈
 */
const loadMore = async () => {
  await feedStore.loadMore()
}

// 图片预览
const previewImage = async (images: string[], index: number) => {
  if (!images || images.length === 0) return
  await openImageViewer(images[index], [MsgEnum.IMAGE], images)
}

// 视频播放
const handleVideoPlay = async (url: string) => {
  if (!url) return
  await openVideoViewer(url, [MsgEnum.VIDEO], [url])
}

// 处理信息提示
const handleInfoTip = () => {
  showCommentModal.value = true
}

// 处理发布动态入口
const handleAddFeedClick = () => {
  showAddFeedModal.value = true
}

// 处理刷新
const handleRefresh = async () => {
  try {
    await feedStore.refresh()
    // 刷新后清空未读数量
    feedStore.clearUnreadCount()
    window.$message.success(t('dynamic.messages.refresh_success'))
  } catch (error) {
    console.error('刷新动态失败:', error)
    window.$message.error(t('dynamic.messages.refresh_fail'))
  }
}

// 处理动态项点击 - 当前窗口跳转详情
const handleItemClick = async (feedId: string) => {
  if (!feedId) return
  await router.push({ name: 'dynamicDetailWithId', params: { id: feedId } })
}

// 权限选择相关方法
const handlePermissionChange = (value: string) => {
  // 如果切换到公开，清空已选用户
  if (value === 'open') {
    selectedUserIds.value = []
    selectedUsers.value = []
  }
}

// 打开权限范围选人
const openPermissionPicker = () => {
  mentionMode.value = 'permission'
  showUserSelectModal.value = true
}

// 打开@提醒选人
const openMentionPicker = () => {
  mentionMode.value = 'mention'
  showUserSelectModal.value = true
}

// 用户选择确认（权限范围 / @提醒 共用）
const confirmUserSelection = () => {
  if (mentionMode.value === 'mention') {
    mentionUsers.value = contactStore.contactsList.filter((user) => mentionUids.value.includes(user.uid))
  } else {
    selectedUsers.value = contactStore.contactsList.filter((user) => selectedUserIds.value.includes(user.uid))
  }
  showUserSelectModal.value = false
}

// 移除@提醒的用户
const removeMentionUser = (uid: string) => {
  mentionUids.value = mentionUids.value.filter((item) => item !== uid)
  mentionUsers.value = mentionUsers.value.filter((user) => user.uid !== uid)
}

const removeSelectedUser = (uid: string) => {
  const index = selectedUserIds.value.indexOf(uid)
  if (index > -1) {
    selectedUserIds.value.splice(index, 1)
  }
  selectedUsers.value = selectedUsers.value.filter((user) => user.uid !== uid)
}

// 关闭弹窗
const handleCloseModal = () => {
  showAddFeedModal.value = false
  resetAddFeedForm()
}

// ==================== 媒体素材上传 ====================
const MAX_IMAGES = 9
const MAX_VIDEOS = 9

// 触发图片选择
const triggerImagePick = () => {
  imageInputRef.value?.click()
}

// 触发视频选择
const triggerVideoPick = () => {
  videoInputRef.value?.click()
}

// 上传单个文件并返回下载地址
const doUploadOne = async (file: File): Promise<string | null> => {
  try {
    const res: any = await uploadFile(file, { scene: UploadSceneEnum.CHAT })
    const url = res?.downloadUrl || ''
    if (!url) {
      window.$message.error(t('dynamic.messages.upload_fail'))
      return null
    }
    return url
  } catch (error) {
    console.error('上传文件失败:', error)
    window.$message.error(t('dynamic.messages.upload_fail'))
    return null
  }
}

// 图片选择后处理
const handleImageChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (files.length === 0) return

  const remain = MAX_IMAGES - imageUrls.value.length
  if (remain <= 0) {
    window.$message.warning(t('dynamic.messages.image_limit', { count: MAX_IMAGES }))
    return
  }

  const targets = files.slice(0, remain)
  for (const file of targets) {
    if (!file.type.startsWith('image/')) {
      window.$message.warning(t('dynamic.messages.only_image'))
      continue
    }
    // 上传中禁止并发，逐个上传
    while (isUploading.value) {
      await new Promise((resolve) => setTimeout(resolve, 200))
    }
    const url = await doUploadOne(file)
    if (url) imageUrls.value.push(url)
  }
  syncMediaType()
}

// 视频选择后处理（支持一次选择多个）
const handleVideoChange = async (event: Event) => {
  const input = event.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  if (files.length === 0) return

  const remain = MAX_VIDEOS - videoUrls.value.length
  if (remain <= 0) {
    window.$message.warning(t('dynamic.messages.video_limit', { count: MAX_VIDEOS }))
    return
  }

  const targets = files.slice(0, remain)
  for (const file of targets) {
    if (!file.type.startsWith('video/')) {
      window.$message.warning(t('dynamic.messages.only_video'))
      continue
    }
    while (isUploading.value) {
      await new Promise((resolve) => setTimeout(resolve, 200))
    }
    const url = await doUploadOne(file)
    if (url) videoUrls.value.push(url)
  }
  syncMediaType()
}

// 删除某张图片
const removeImage = (index: number) => {
  imageUrls.value.splice(index, 1)
  syncMediaType()
}

// 删除某个视频
const removeVideo = (index: number) => {
  videoUrls.value.splice(index, 1)
  syncMediaType()
}

// 根据已有素材同步媒体类型
const syncMediaType = () => {
  if (videoUrls.value.length > 0) {
    feedMediaType.value = 2
  } else if (imageUrls.value.length > 0) {
    feedMediaType.value = 1
  } else {
    feedMediaType.value = 0
  }
}

// 重置添加动态表单
const resetAddFeedForm = () => {
  newFeedContent.value = ''
  feedMediaType.value = 0
  imageUrls.value = []
  videoUrls.value = []
  visibleScope.value = 'all'
  feedLocation.value = ''
  locateError.value = ''
  permission.value = 'open'
  selectedUserIds.value = []
  selectedUsers.value = []
  userSearchKeyword.value = ''
}

// 发布动态
const handlePublishFeed = async () => {
  // 验证内容：文字与素材至少一项
  const hasText = newFeedContent.value.trim().length > 0
  const hasMedia = imageUrls.value.length > 0 || videoUrls.value.length > 0
  if (!hasText && !hasMedia) {
    window.$message.warning(t('dynamic.messages.publish_empty'))
    return
  }

  if (isUploading.value) {
    window.$message.warning(t('dynamic.messages.uploading_wait'))
    return
  }

  // 验证权限设置
  if ((permission.value === 'partVisible' || permission.value === 'notAnyone') && selectedUsers.value.length === 0) {
    window.$message.warning(
      permission.value === 'partVisible'
        ? t('dynamic.messages.publish_select_visible')
        : t('dynamic.messages.publish_select_hidden')
    )
    return
  }

  isPublishing.value = true

  try {
    const feedData: any = {
      content: newFeedContent.value,
      mediaType: feedMediaType.value,
      permission: permission.value,
      visibleScope: visibleScope.value
    }

    // 所在位置（选填）
    if (feedLocation.value.trim()) {
      feedData.location = feedLocation.value.trim()
    }

    // 素材：图片与视频可同时存在，统一提交（图片在前、视频在后）
    const mediaList = [...imageUrls.value, ...videoUrls.value]
    if (mediaList.length > 0) {
      // urls 为完整素材列表；images 为兼容别名
      feedData.urls = mediaList
      feedData.images = mediaList
      // 后端 videoUrl 为单值字段，有视频时取首条兼容
      if (videoUrls.value.length > 0) {
        feedData.videoUrl = videoUrls.value[0]
      }
    }

    // @提醒
    if (mentionUids.value.length > 0) {
      feedData.mentionUids = mentionUids.value.map((uid) => Number(uid))
    }

    // 权限限制的用户ID列表
    if (permission.value === 'partVisible' || permission.value === 'notAnyone') {
      feedData.uidList = selectedUsers.value.map((user) => Number(user.uid))
    }

    await feedStore.publishFeed(feedData)

    window.$message.success(t('dynamic.messages.publish_success'))

    showAddFeedModal.value = false
    resetAddFeedForm()
  } catch (error) {
    console.error('发布动态失败:', error)
    window.$message.error(t('dynamic.messages.publish_fail'))
  } finally {
    isPublishing.value = false
  }
}

// 通知项点击：跳转对应动态详情并标记已读
const handleNotificationClick = async (item: any) => {
  feedNotificationStore.markAsRead(item.id)
  showCommentModal.value = false
  if (item.feedId) {
    await router.push({ name: 'dynamicDetailWithId', params: { id: String(item.feedId) } })
  }
}

// 初始化数据
onMounted(async () => {
  // 初始加载朋友圈列表
  await feedStore.getFeedList(true)

  // 打开朋友圈时清空未读数量
  feedStore.clearUnreadCount()

  // 加载联系人列表
  try {
    await contactStore.getContactList(true)
  } catch (error) {
    console.error('加载联系人列表失败:', error)
  }

  // 显示窗口
  const currentWindow = WebviewWindow.getCurrent()
  if (currentWindow) {
    await currentWindow.show()
  }
})
</script>

<style scoped lang="scss">
@use '@/styles/scss/global/login-bg';

.mac-close:hover {
  svg {
    display: block;
  }
}

.custom-shadow {
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

// 用户选择项样式
.user-item {
  transition: all 0.3s;

  &:hover {
    background: var(--hover-color);
  }
}

// 响应式设计
@media (max-width: 768px) {
  .login-box {
    height: 120px;

    .n-avatar {
      width: 80px;
      height: 80px;
    }
  }
}
</style>

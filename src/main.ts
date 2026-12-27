import 'uno.css'
import '@unocss/reset/eric-meyer.css' // unocss提供的浏览器默认样式重置
import TlbsMap from 'tlbs-map-vue'
import { i18n, setupI18n } from '@/services/i18n'
import { AppException } from '@/common/exception.ts'
import vResize from '@/directives/v-resize'
import vSlide from '@/directives/v-slide.ts'
import router from '@/router'
import { pinia } from '@/stores'
import { initializePlatform, isIOS, isMobile } from '@/utils/PlatformConstants'
import { startWebVitalObserver } from '@/utils/WebVitalsObserver'
import { invoke } from '@tauri-apps/api/core'
import { info as infoLog } from '@tauri-apps/plugin-log'
import App from '@/App.vue'

initializePlatform()
startWebVitalObserver()

if (isIOS()) {
  invoke('request_ios_badge_authorization').catch((error) => {
    console.warn('[CherryIMBadge] 请求 iOS 角标权限失败', error)
  })
}

import('@/services/webSocketAdapter')

if (process.env.NODE_ENV === 'development') {
  import('@/utils/Console.ts').then((module) => {
    /**! 控制台打印项目版本信息(不需要可手动关闭)*/
    module.consolePrint()
  })

  if (isMobile()) {
    import('eruda').then((module) => {
      const eruda = 'default' in module ? module.default : module
      eruda.init()
    })
  }
}

export const forceUpdateMessageTop = (topValue: number) => {
  // 获取所有符合条件的元素
  const messages = document.querySelectorAll('.n-message-container.n-message-container--top')

  messages.forEach((el) => {
    const dom = el as HTMLElement
    dom.style.top = `${topValue}px`
  })
}

if (isMobile()) {
  if (document.readyState === 'loading') {
    window.addEventListener('DOMContentLoaded', setup)
  } else {
    setup()
  }
}

async function setup() {
  await invoke('set_complete', { task: 'frontend' })
}

const app = createApp(App)
app.use(router).use(pinia).use(TlbsMap).directive('resize', vResize).directive('slide', vSlide)

// 等语言包加载完成后再挂载，避免 setup() 中的 ref(t(...)) 固化原始 key。
// 兜底：语言包加载失败或超时也必须挂载界面，否则启动永远白屏。
async function bootstrap() {
  const I18N_TIMEOUT_MS = 8000
  try {
    await Promise.race([
      setupI18n(app),
      new Promise((_, reject) => setTimeout(() => reject(new Error('i18n load timeout')), I18N_TIMEOUT_MS))
    ])
  } catch (error) {
    console.error('[bootstrap] i18n 初始化失败或超时，按兜底流程继续挂载:', error)
    // setupI18n 中途失败时 i18n 插件可能尚未安装；重复安装会被 Vue 自动忽略
    app.use(i18n)
  }
  app.mount('#app')
}
void bootstrap().catch((error) => {
  console.error('[bootstrap] failed:', error)
})

app.config.errorHandler = (err, _instance, info) => {
  if (err instanceof AppException) {
    window.$message.error(err.message)
    return
  }
  const detail = err instanceof Error ? err.message : String(err)
  const stack = err instanceof Error && err.stack ? err.stack : 'no-stack'
  console.error('[vue-error]', detail, info, stack)
  try {
    infoLog('[vue-error] ' + detail + ' | ' + info + ' | ' + stack)
  } catch {
    /* ignore */
  }
}

import { type Config, type Driver, type DriveStep, driver } from 'driver.js'
import { useGuideStore } from '@/stores/guide'
import 'driver.js/dist/driver.css'
import '@/styles/scss/global/driver.scss'

/**
 * Driver.js 步骤配置接口
 */
export interface DriverStepConfig extends Omit<DriveStep, 'popover'> {
  element: string
  /** 是否禁用被聚焦元素的交互（步骤级别配置，会覆盖全局配置） */
  disableActiveInteraction?: boolean
  popover?: {
    title?: string
    description?: string
    side?: 'top' | 'right' | 'bottom' | 'left'
    align?: 'start' | 'center' | 'end'
    onNextClick?: () => void
    onPrevClick?: () => void
    onCloseClick?: () => void
    onDestroyed?: () => void
  }
}

/**
 * Driver.js 配置选项接口
 */
export interface DriverConfig extends Omit<Config, 'steps'> {
  nextBtnText?: string
  prevBtnText?: string
  doneBtnText?: string
  showButtons?: Array<'next' | 'previous' | 'close'>
  showProgress?: boolean
  allowClose?: boolean
  popoverClass?: string
  progressText?: string
  /** 是否禁用被聚焦元素的交互（点击事件等） */
  disableActiveInteraction?: boolean
}

/**
 * useDriver hooks 返回值接口
 */
export interface UseDriverReturn {
  /** Driver 实例 */
  driverInstance: Driver | null
  /** 开始引导 */
  startTour: () => void
  /** 停止引导 */
  stopTour: () => void
  /** 移动到下一步 */
  moveNext: () => void
  /** 移动到上一步 */
  movePrevious: () => void
  /** 移动到指定步骤 */
  moveTo: (stepIndex: number) => void
  /** 重新初始化引导 */
  reinitialize: (newSteps: DriverStepConfig[], newConfig?: Partial<DriverConfig>) => void
}

/**
 * Driver.js 引导功能 hooks
 * @param steps 引导步骤配置数组
 * @param config 可选的 Driver 配置
 * @returns useDriver 返回值对象
 */
export const useDriver = (steps: DriverStepConfig[], config: DriverConfig = {}): UseDriverReturn => {
  let driverInstance: Driver | null = null
  const guideStore = useGuideStore()

  // 默认配置
  const defaultConfig: DriverConfig = {
    progressText: '{{current}}/{{total}}',
    nextBtnText: '下一步',
    prevBtnText: '上一步',
    doneBtnText: '完成',
    showButtons: ['next', 'previous'],
    showProgress: true,
    allowClose: false,
    popoverClass: 'driverjs-theme',
    disableActiveInteraction: true // 默认禁用被聚焦元素的点击事件
  }

  // 合并配置
  const mergedConfig = {
    ...defaultConfig,
    ...config,
    onDestroyed: () => {
      guideStore.markGuideCompleted()
    }
  }

  /**
   * 处理步骤中的自定义点击事件
   * @param step 步骤配置
   * @returns 处理后的步骤配置
   */
  const processStep = (step: DriverStepConfig): DriveStep => {
    const processedStep: DriveStep = {
      element: step.element,
      disableActiveInteraction: step.disableActiveInteraction,
      popover: step.popover
        ? {
            title: step.popover.title,
            description: step.popover.description,
            side: step.popover.side,
            align: step.popover.align
          }
        : undefined
    }

    // 处理自定义点击事件
    if (step.popover?.onNextClick) {
      processedStep.popover = {
        ...processedStep.popover,
        onNextClick: () => {
          step.popover!.onNextClick!()
          // 如果有自定义的 onNextClick，需要在 nextTick 后手动移动到下一步
          nextTick(() => {
            if (driverInstance) {
              driverInstance.moveNext()
            }
          })
        }
      }
    }

    if (step.popover?.onPrevClick) {
      processedStep.popover = {
        ...processedStep.popover,
        onPrevClick: step.popover.onPrevClick
      }
    }

    if (step.popover?.onCloseClick) {
      processedStep.popover = {
        ...processedStep.popover,
        onCloseClick: step.popover.onCloseClick
      }
    }

    return processedStep
  }

  /**
   * 过滤掉当前 DOM 中不存在的锚点。
   * driver.js 在定位不到 element 时会直接抛错，若不拦截会连带中断
   * 组件 onMounted 的后续逻辑（例如登录窗口的 show()），导致窗口永远不可见。
   * 例如 .network 锚点在 Windows/Linux 下受 v-if="!isCompatibility()" 控制并不渲染。
   */
  const pickAvailableSteps = (): DriverStepConfig[] => {
    if (typeof document === 'undefined') return steps
    return steps.filter((step) => {
      if (!step.element) return false
      try {
        return !!document.querySelector(step.element)
      } catch {
        return false
      }
    })
  }

  /**
   * 初始化 Driver 实例
   */
  const initializeDriver = (availableSteps: DriverStepConfig[] = steps) => {
    const processedSteps = availableSteps.map(processStep)

    driverInstance = driver({
      ...mergedConfig,
      steps: processedSteps
    })
  }

  /**
   * 开始引导
   * 引导属于增强功能，任何异常都不允许影响主流程，因此整体包裹 try/catch。
   */
  const startTour = () => {
    try {
      const availableSteps = pickAvailableSteps()
      if (!availableSteps.length) {
        console.warn('[Driver] 没有可用的引导步骤，跳过引导')
        guideStore.markGuideCompleted()
        return
      }
      // 每次都按当前 DOM 重建，避免使用定位失败的旧实例
      initializeDriver(availableSteps)
      driverInstance?.drive()
    } catch (error) {
      console.warn('[Driver] 启动引导失败:', error)
    }
  }

  /**
   * 停止引导
   */
  const stopTour = () => {
    driverInstance?.destroy()
    driverInstance = null
  }

  /**
   * 移动到下一步
   */
  const moveNext = () => {
    driverInstance?.moveNext()
  }

  /**
   * 移动到上一步
   */
  const movePrevious = () => {
    driverInstance?.movePrevious()
  }

  /**
   * 移动到指定步骤
   * @param stepIndex 步骤索引（从0开始）
   */
  const moveTo = (stepIndex: number) => {
    driverInstance?.moveTo(stepIndex)
  }

  /**
   * 重新初始化引导
   * @param newSteps 新的步骤配置
   * @param newConfig 新的配置（可选）
   */
  const reinitialize = (newSteps: DriverStepConfig[], newConfig?: Partial<DriverConfig>) => {
    // 销毁现有实例
    stopTour()

    // 更新步骤和配置
    steps.splice(0, steps.length, ...newSteps)
    if (newConfig) {
      Object.assign(mergedConfig, newConfig)
    }

    // 重新初始化
    initializeDriver()
  }

  // 初始化 Driver 实例
  initializeDriver()

  return {
    driverInstance,
    startTour,
    stopTour,
    moveNext,
    movePrevious,
    moveTo,
    reinitialize
  }
}

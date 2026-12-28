package com.cherryim.app

import android.Manifest
import android.app.Activity
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {

    private var splashHidden = false
    private var currentWebView: WebView? = null

    @Suppress("unused")
    fun show() {
        android.util.Log.i("MainActivity", "✨ Splash show() called from Rust")
    }

    @Suppress("unused")
    fun hide() {
        android.util.Log.i("MainActivity", "🎯 Splash hide() called from Rust - setting WebView background")
        runOnUiThread {
            hideStartupBackground()
        }
    }

    private fun hideStartupBackground() {
        if (!splashHidden) {
            splashHidden = true
            android.util.Log.d("MainActivity", "hideStartupBackground called, splashHidden set to true")
            currentWebView?.let {
                android.util.Log.d("MainActivity", "WebView reference found, setting background")
                it.setBackgroundColor(0xFFFFFFFF.toInt())
                window.setBackgroundDrawableResource(android.R.color.transparent)
                android.util.Log.i("MainActivity", "✅ WebView background set to opaque white")
                forceWebViewRedraw(it)
            } ?: android.util.Log.e("MainActivity", "❌ WebView reference not found")
        } else {
            android.util.Log.w("MainActivity", "hideStartupBackground called but splashHidden already true")
        }
    }

    /**
     * WebView 首帧在部分 GPU（模拟器 SwiftShader / 部分国产 ROM）上不会被提交合成，
     * 结果是整屏空白但 DOM 已渲染完成。这里强制触发若干次重绘与重新布局，
     * 确保首帧真正进入合成管线。
     */
    private fun forceWebViewRedraw(webView: WebView) {
        webView.post {
            try {
                webView.invalidate()
                webView.requestLayout()
                webView.postDelayed({
                    webView.setBackgroundColor(0x00000000)
                    webView.invalidate()
                    webView.requestLayout()
                }, 120)
                webView.postDelayed({
                    webView.setBackgroundColor(0xFFFFFFFF.toInt())
                    webView.invalidate()
                    webView.requestLayout()
                }, 320)
                android.util.Log.i("MainActivity", "🔁 Forced WebView redraw scheduled")
            } catch (t: Throwable) {
                android.util.Log.e("MainActivity", "❌ Forced WebView redraw failed", t)
            }
        }
    }

    /**
     * Android PhotoPicker 返回的 File.name 往往是 MediaStore 的 _id（例如 "32.png"），
     * 真实文件名需要回查媒体库。这里按 _id 查询 DISPLAY_NAME，查不到时返回 null。
     *
     * 注意：Android 10+ 的 MediaProvider 不再接受 "content://media/external/file/media"
     * （会抛 UnsupportedOperationException），必须按媒体类型分别查询 images/video/audio。
     */
    @Suppress("unused")
    fun queryMediaDisplayName(mediaId: Long): String? {
        return try {
            val id = mediaId.toString()
            val projection = arrayOf(android.provider.OpenableColumns.DISPLAY_NAME)
            val selection = "${android.provider.MediaStore.MediaColumns._ID} = ?"
            val candidates = listOf(
                "content://media/external/images/media",
                "content://media/external/video/media",
                "content://media/external/audio/media",
                "content://media/external/downloads",
                "content://media/external/file"
            )
            for (candidate in candidates) {
                val name = contentResolver
                    .query(
                        android.net.Uri.parse(candidate),
                        projection,
                        selection,
                        arrayOf(id),
                        null
                    )
                    ?.use { cursor ->
                        if (cursor.moveToFirst()) {
                            val idx = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                            if (idx >= 0) cursor.getString(idx) else null
                        } else {
                            null
                        }
                    }
                if (!name.isNullOrEmpty()) {
                    android.util.Log.i(
                        "MainActivity",
                        "✅ media name for id $mediaId = $name (via $candidate)"
                    )
                    return name
                }
            }
            android.util.Log.w("MainActivity", "⚠️ media name not found for id $mediaId")
            null
        } catch (t: Throwable) {
            android.util.Log.w("MainActivity", "queryMediaDisplayName failed: ${t.message}")
            null
        }
    }

    // ===== P3 隐私安全：原生防护（由 Rust 经 JNI 调用） =====

    /**
     * FLAG_SECURE 系统级防截屏：开启后本 Activity 不出现在系统截屏/录屏/最近任务缩略图中。
     * 由策略驱动开合，与 Windows 端 SetWindowDisplayAffinity 等效。
     */
    @Suppress("unused")
    fun setSecure(enabled: Boolean) {
        runOnUiThread {
            try {
                if (enabled) {
                    window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
                } else {
                    window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
                }
                android.util.Log.i("CherryGuard", "FLAG_SECURE -> $enabled")
            } catch (t: Throwable) {
                android.util.Log.e("CherryGuard", "setSecure failed", t)
            }
        }
    }

    /** 清空系统剪贴板：P2 剪贴板隔离在 Android 端的落地（arboard 无 Android 实现）。 */
    @Suppress("unused")
    fun clearClipboard() {
        runOnUiThread {
            try {
                val cm = getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                cm.setPrimaryClip(android.content.ClipData.newPlainText("", ""))
                android.util.Log.i("CherryGuard", "clipboard cleared")
            } catch (t: Throwable) {
                android.util.Log.e("CherryGuard", "clearClipboard failed", t)
            }
        }
    }

    /** 调试器附加检测：本地调试器连接或等待附加中。与 PC 端 IsDebuggerPresent 等效。 */
    @Suppress("unused")
    fun debuggerConnected(): Boolean {
        return try {
            android.os.Debug.isDebuggerConnected() || android.os.Debug.waitingForDebugger()
        } catch (t: Throwable) {
            android.util.Log.e("CherryGuard", "debuggerConnected failed", t)
            false
        }
    }

    /**
     * P4 原生录音会话检测：查询系统 AudioService 的活跃录音配置。
     * 注意：AudioRecordingConfiguration.getClientUid/getClientPackageName 为 SystemApi
     * （compileSdk 36 公开 stub 中不可见），无法按 uid 区分自己，因此语义为
     * 「存在任何活跃录音会话即告警（WARN 级）」。本应用自身录制语音消息期间
     * 会出现短暂 WARN 提示，属可接受噪声；失败 fail-open。
     */
    @Suppress("unused")
    fun recordingActive(): Boolean {
        return try {
            val am = getSystemService(android.content.Context.AUDIO_SERVICE) as android.media.AudioManager
            val configs = am.activeRecordingConfigurations
            if (configs.isNotEmpty()) {
                val sources = configs.joinToString(",") { it.clientAudioSource.toString() }
                android.util.Log.i("CherryGuard", "recording_session_detected count=${configs.size} sources=[$sources]")
            }
            configs.isNotEmpty()
        } catch (t: Throwable) {
            android.util.Log.w("CherryGuard", "recordingActive failed: ${t.message}")
            false
        }
    }

    /**
     * API 34+ 系统截屏回调：截屏发生后通知前端（window.__cherryScreenCapture），
     * 走与桌面端 security-screen-capture 事件相同的焚毁 + 上报 + 重锁链路。
     * minSdk 26 < 34 时仅保留 FLAG_SECURE 阻止能力，无事件回调（设计文档 §4 已标注）。
     */
    private fun registerScreenCaptureGuard() {
        if (android.os.Build.VERSION.SDK_INT < 34) {
            android.util.Log.i("CherryGuard", "ScreenCaptureCallback requires API 34+, skip (api=${android.os.Build.VERSION.SDK_INT})")
            return
        }
        try {
            // compileSdk 36 stub 中 ScreenCaptureCallback 已改为接口（API 34/35 为抽象类），
            // 本机 AVD 为 android-36，接口语法与运行时一致。
            registerScreenCaptureCallback(
                java.util.concurrent.Executors.newSingleThreadExecutor(),
                object : Activity.ScreenCaptureCallback {
                    override fun onScreenCaptured() {
                        android.util.Log.i("CherryGuard", "screen_capture_detected")
                        runOnUiThread {
                            try {
                                currentWebView?.evaluateJavascript(
                                    "window.__cherryScreenCapture&&window.__cherryScreenCapture()",
                                    null
                                )
                            } catch (t: Throwable) {
                                android.util.Log.e("CherryGuard", "notify webview failed", t)
                            }
                        }
                    }
                }
            )
            android.util.Log.i("CherryGuard", "ScreenCaptureCallback registered")
        } catch (t: Throwable) {
            android.util.Log.e("CherryGuard", "registerScreenCaptureCallback failed", t)
        }
    }

    private val requestPermissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { permissions ->
            permissions.entries.forEach { entry ->
                val permissionName = entry.key
                val isGranted = entry.value
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        val rootView: View = findViewById(android.R.id.content)

        ViewCompat.setOnApplyWindowInsetsListener(rootView) { v, insets ->
            val imeVisible = insets.isVisible(WindowInsetsCompat.Type.ime())
            val imeHeight = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom

            if (imeVisible) {
                v.setPadding(0, 0, 0, imeHeight)
            } else {
                v.setPadding(0, 0, 0, 0)
            }

            insets
        }

        requestPermissions()
    }

    private fun requestPermissions() {
        val permissions = mutableListOf(
            Manifest.permission.CAMERA,
            Manifest.permission.RECORD_AUDIO
        )

        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) {
            permissions.add(Manifest.permission.READ_MEDIA_IMAGES)
            permissions.add(Manifest.permission.READ_MEDIA_VIDEO)
            permissions.add(Manifest.permission.READ_MEDIA_AUDIO)
        } else {
            permissions.add(Manifest.permission.READ_EXTERNAL_STORAGE)
            if (android.os.Build.VERSION.SDK_INT <= android.os.Build.VERSION_CODES.Q) {
                permissions.add(Manifest.permission.WRITE_EXTERNAL_STORAGE)
            }
        }

        requestPermissionLauncher.launch(permissions.toTypedArray())
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        currentWebView = webView

        webView.setBackgroundColor(0x00000000)
        window.setBackgroundDrawableResource(R.drawable.launch_screen)
        splashHidden = false

        registerScreenCaptureGuard()

        android.util.Log.i("MainActivity", "WebView created, waiting for Rust hide() call...")
    }
}

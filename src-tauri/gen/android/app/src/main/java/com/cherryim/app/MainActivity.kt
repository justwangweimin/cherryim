package com.cherryim.app

import android.Manifest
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

        android.util.Log.i("MainActivity", "WebView created, waiting for Rust hide() call...")
    }
}

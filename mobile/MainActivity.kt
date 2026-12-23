package io.github.abostrom.lorewright

import android.graphics.Color
import android.os.Bundle
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  private var page: WebView? = null

  /** Always on, and the page decides. Tauri's own handler can be off while there is a page to go
   * back to, and Android then closes the app from the middle of a note. */
  private val back = object : OnBackPressedCallback(true) {
    override fun handleOnBackPressed() {
      val page = page ?: return leave()
      page.evaluateJavascript("window.goBack?.()") { if (it != "true") leave() }
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Light clock and icons even when the phone is in light mode: the app is dark behind them.
    enableEdgeToEdge(statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    page = webView
    listenFirst()
  }

  override fun onWebViewHistoryChanged(webView: WebView) {
    super.onWebViewHistoryChanged(webView)
    listenFirst()
  }

  /** Android asks the handler added last, and Tauri may add its own at any time while starting. */
  private fun listenFirst() {
    back.remove()
    onBackPressedDispatcher.addCallback(back)
  }

  /** To the home screen, with the app still open behind it, as Android itself does. */
  private fun leave() {
    moveTaskToBack(true)
  }
}

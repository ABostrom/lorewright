package io.github.abostrom.lorewright

import android.graphics.Color
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Light clock and icons even when the phone is in light mode: the app is dark behind them.
    enableEdgeToEdge(statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Phone(), "phone")
  }

  /** What the screens may ask of the phone itself, as `window.phone`. */
  inner class Phone {
    /** Back on the first screen: to the home screen, with the app still open behind it, as Android
     * does by itself. Not Tauri's exit, which can crash on its way out. */
    @JavascriptInterface
    fun leave() {
      runOnUiThread { moveTaskToBack(true) }
    }
  }
}

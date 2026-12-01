package com.ppclash.app

import android.view.View
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.test.core.app.ActivityScenario
import org.json.JSONObject
import org.json.JSONTokener
import java.net.URI
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

internal class InvokeRejected(message: String) : RuntimeException(message)

/** Promise callbacks live only in androidTest and call the existing public Tauri bridge. */
internal class WebViewInvokeBridge(private val scenario: ActivityScenario<MainActivity>) {
    private class Pending(val latch: CountDownLatch = CountDownLatch(1)) { @Volatile var result: String? = null }
    private val pending = ConcurrentHashMap<String, Pending>()
    private var webView: WebView? = null
    private val callback = object {
        @JavascriptInterface fun complete(id: String, result: String) {
            pending[id]?.let { it.result = result; it.latch.countDown() }
        }
    }

    fun awaitReady() {
        val started = System.nanoTime()
        fun diagnostic(phase: String): JSONObject {
            val values = evaluate("JSON.stringify({callback:typeof window.PlatformQaCallback,internals:typeof window.__TAURI_INTERNALS__,invoke:typeof window.__TAURI_INTERNALS__?.invoke,shell:!!document.querySelector('.android-shell'),readyState:document.readyState,root:!!document.getElementById('root'),alert:!!document.querySelector('[role=alert]'),hidden:document.hidden})") as? String
            val state = JSONObject(values ?: "{}")
            state.put("phase", phase).put("elapsedMs", TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - started))
            scenario.onActivity { state.put("urlScheme", URI(webView!!.url ?: "").scheme ?: "none") }
            android.util.Log.i("PPClashPlatformQA", "WebView readiness: $state")
            return state
        }
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(60)
        while (webView == null && System.nanoTime() < deadline) {
            scenario.onActivity { activity -> webView = findWebView(activity.window.decorView) }
            if (webView == null) Thread.sleep(100)
        }
        check(webView != null) { "MainActivity never created its WebView" }
        diagnostic("before-callback-reload")
        scenario.onActivity {
            webView!!.addJavascriptInterface(callback, "PlatformQaCallback")
            webView!!.reload() // WebView exposes a new JavascriptInterface on the next document.
        }
        var nextDiagnostic = System.nanoTime()
        while (System.nanoTime() < deadline) {
            if (evaluate("Boolean(window.PlatformQaCallback && window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function' && document.querySelector('.android-shell'))") == true) {
                diagnostic("ready")
                return
            }
            if (System.nanoTime() >= nextDiagnostic) {
                diagnostic("waiting-after-reload")
                nextDiagnostic = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
            }
            Thread.sleep(100)
        }
        throw AssertionError("The production Tauri WebView bridge or Android UI never became ready: ${diagnostic("timeout")}")
    }

    fun evaluate(expression: String): Any? {
        val waiting = Pending()
        scenario.onActivity { webView!!.evaluateJavascript(expression) { result -> waiting.result = result; waiting.latch.countDown() } }
        check(waiting.latch.await(5, TimeUnit.SECONDS)) { "WebView evaluation timed out" }
        val value = JSONTokener(waiting.result ?: "null").nextValue()
        return if (value == JSONObject.NULL) null else value
    }

    fun awaitCondition(expression: String, timeoutSeconds: Long = 15) {
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(timeoutSeconds)
        while (System.nanoTime() < deadline) {
            if (evaluate(expression) == true) return
            Thread.sleep(100)
        }
        throw AssertionError("WebView condition timed out: $expression")
    }

    fun clickButton(label: String, within: String = "body") {
        val clicked = evaluate("(() => {const root=document.querySelector(${JSONObject.quote(within)}); const button=[...(root?.querySelectorAll('button') || [])].find(b => b.getAttribute('aria-label') === ${JSONObject.quote(label)} || b.textContent.trim() === ${JSONObject.quote(label)}); if (!button || button.disabled) return false; button.click(); return true;})()")
        check(clicked == true) { "No enabled button: $label inside $within" }
    }

    fun openSubscriptionImport() {
        clickButton("订阅", ".android-nav")
        awaitCondition("Boolean(document.querySelector('.profiles-page'))")
        // JS click() alone does not focus a trigger, so seed focus for the restoration assertion.
        evaluate("document.querySelector('.android-main button[aria-label=\"添加订阅\"]').focus()")
        clickButton("添加订阅", ".android-main")
        awaitCondition("Boolean(document.querySelector('[role=dialog] .subscription-import input'))")
        evaluate("document.querySelector('[role=dialog] input[aria-label=\"订阅链接\"]').focus()")
    }

    fun screenY(cssY: Double): Double {
        var result = 0.0
        scenario.onActivity {
            val location = IntArray(2)
            webView!!.getLocationOnScreen(location)
            result = location[1] + cssY * webView!!.resources.displayMetrics.density
        }
        return result
    }

    fun keyboard(show: Boolean) {
        scenario.onActivity { activity ->
            val manager = activity.getSystemService(android.content.Context.INPUT_METHOD_SERVICE) as android.view.inputmethod.InputMethodManager
            if (show) {
                webView!!.requestFocus()
                manager.showSoftInput(webView, android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT)
            } else manager.hideSoftInputFromWindow(webView!!.windowToken, 0)
        }
    }

    fun invoke(command: String, args: JSONObject): Any? {
        val id = UUID.randomUUID().toString()
        val waiting = Pending()
        pending[id] = waiting
        val script = """
            (async () => {
              try {
                const value = await window.__TAURI_INTERNALS__.invoke(${JSONObject.quote(command)}, $args);
                PlatformQaCallback.complete(${JSONObject.quote(id)}, JSON.stringify({ok:true,value:value ?? null}));
              } catch(error) {
                PlatformQaCallback.complete(${JSONObject.quote(id)}, JSON.stringify({ok:false,error:typeof error==='string'?error:JSON.stringify(error)}));
              }
            })();
        """.trimIndent()
        try {
            scenario.onActivity { webView!!.evaluateJavascript(script, null) }
            check(waiting.latch.await(90, TimeUnit.SECONDS)) { "Tauri command timed out: $command" }
            val result = JSONObject(waiting.result ?: error("No WebView promise result"))
            if (!result.getBoolean("ok")) throw InvokeRejected(result.optString("error", "Tauri command rejected"))
            return result.opt("value").let { if (it == JSONObject.NULL) null else it }
        } finally { pending.remove(id) }
    }

    fun close() {
        scenario.onActivity { webView?.removeJavascriptInterface("PlatformQaCallback") }
        pending.clear()
    }
    private fun findWebView(view: View): WebView? {
        if (view is WebView) return view
        if (view is ViewGroup) for (index in 0 until view.childCount) findWebView(view.getChildAt(index))?.let { return it }
        return null
    }
}

package com.ppclash.app

import android.content.pm.ActivityInfo
import android.graphics.Bitmap
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Reusable real-screen checks. This suite only runs in a fresh VITE_DEVICE_QA=1 .dialogqa APK. */
@RunWith(AndroidJUnit4::class)
class DialogLayoutInstrumentedTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private var scenario: ActivityScenario<MainActivity>? = null
    private lateinit var bridge: WebViewInvokeBridge
    private var originalOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED

    @Before fun launchIsolatedApp() {
        check(context.packageName.endsWith(".dialogqa")) { "Only use the isolated dialog QA package" }
        val data = File(context.dataDir, "PPClash").apply { mkdirs() }
        // Dedicated disposable package: never read or change the installed product's data.
        File(data, "state.json").writeText(JSONObject().put("profiles", JSONArray()).put("activeId", JSONObject.NULL)
            .put("tunEnabled", false).put("sysProxyEnabled", false).put("settings", JSONObject()
                .put("geoAutoUpdate", false).put("updateCheckOnLaunch", false)
                .put("mixedPort", 17890).put("controllerPort", 17891)).toString())
        scenario = ActivityScenario.launch(MainActivity::class.java)
        scenario!!.onActivity { originalOrientation = it.requestedOrientation }
        bridge = WebViewInvokeBridge(scenario!!)
        bridge.awaitReady()
        bridge.awaitCondition("!document.hidden && window.innerWidth > 0 && window.innerHeight > 0", 60)
        bridge.awaitCondition("document.documentElement.dataset.deviceQaReady === 'true'")
        bridge.awaitCondition("!document.querySelector('.boot-screen')")
    }

    @After fun restoreOrientationAndClose() {
        if (scenario == null) return
        if (::bridge.isInitialized) bridge.keyboard(false)
        scenario!!.onActivity { it.requestedOrientation = originalOrientation }
        if (::bridge.isInitialized) bridge.close()
        // Closing the last Activity also exits Tauri's native event loop and the test runner.
        scenario!!.onActivity { it.moveTaskToBack(true) }
        scenario = null
    }

    @Test fun updateStatesStayCenteredAndReadableInBothOrientationsAndThemes() {
        for (landscape in listOf(false, true)) {
            rotate(landscape)
            for (theme in listOf("light", "dark")) {
                for (phase in listOf("available", "downloading", "verifying", "ready", "failed")) {
                    update(phase, theme)
                    val geometry = assertDialogBounds("$landscape/$theme/$phase")
                    assertTrue("Long notes need a scrollable reading area: $geometry", geometry.getDouble("bodyHeight") >= 40)
                    assertTrue("Long notes should scroll: $geometry", geometry.getDouble("bodyScroll") > geometry.getDouble("bodyHeight"))
                    assertButtonsVisible(geometry)
                    bridge.evaluate("document.querySelector('.dialog-scroll-body').scrollTop = 100000")
                    assertTrue("Cannot reach the end of release notes", (bridge.evaluate("document.querySelector('.dialog-scroll-body').scrollTop > 0") as Boolean))
                    if (phase == "available") screenshot("update-${if (landscape) "landscape" else "portrait"}-$theme")
                }
            }
            bridge.clickButton("收起更新窗口", "[role=dialog]")
            bridge.awaitCondition("!document.querySelector('[role=dialog]')")
            assertNavigationBounds(landscape)
        }
    }

    @Test fun actualSubscriptionDialogAvoidsRealKeyboardAfterRotation() {
        rotate(false)
        bridge.openSubscriptionImport()
        bridge.keyboard(true)
        awaitKeyboard()
        assertDialogBounds("portrait/keyboard")
        assertKeyboardBoundary()
        screenshot("subscription-portrait-keyboard")
        rotate(true)
        bridge.evaluate("document.querySelector('[role=dialog] input').focus()")
        bridge.keyboard(true)
        awaitKeyboard()
        assertDialogBounds("landscape/keyboard")
        assertKeyboardBoundary()
        // The shared card must scroll, keeping all fields/actions reachable in the short viewport.
        // The hint follows the action, so the end of the card is not the action's scroll position.
        bridge.evaluate("document.querySelector('[role=dialog] .import-submit').scrollIntoView({block:'center',behavior:'instant'})")
        val reachable = bridge.evaluate("(() => {const d=document.querySelector('[role=dialog]'),r=d.getBoundingClientRect(),button=d.querySelector('.import-submit').getBoundingClientRect();return button.top >= r.top && button.bottom <= r.bottom;})()")
        screenshot("subscription-landscape-keyboard")
        assertEquals("Import action is unreachable above the landscape keyboard", true, reachable)
        bridge.keyboard(false)
        bridge.awaitCondition("!document.querySelector('[data-dialog-keyboard]')")
        assertDialogBounds("landscape/keyboard-hidden")
        bridge.clickButton("取消添加订阅", "[role=dialog]")
        bridge.awaitCondition("!document.querySelector('[role=dialog]')")
        assertEquals("Closing the dialog must restore the add button", "添加订阅", bridge.evaluate("document.activeElement?.getAttribute('aria-label')"))
    }

    @Test fun dismissingDownloadKeepsTheTaskAndInstallerFailureCanBeRetried() {
        rotate(false)
        update("available", "light")
        bridge.clickButton("下载更新", "[role=dialog]")
        bridge.awaitCondition("document.querySelector('.app-update-status')?.dataset.phase === 'downloading'")
        bridge.clickButton("收起更新窗口", "[role=dialog]")
        bridge.awaitCondition("!document.querySelector('[role=dialog]')")
        bridge.awaitCondition("document.querySelector('.app-update-status')?.dataset.phase === 'ready'")
        bridge.evaluate("document.querySelector('.app-update-status').click()")
        bridge.awaitCondition("Boolean(document.querySelector('[role=dialog]'))")
        bridge.awaitCondition("document.querySelector('[role=dialog]').getAnimations().every(a=>a.playState !== 'running')")
        bridge.clickButton("打开安装器", "[role=dialog]")
        bridge.awaitCondition("Boolean([...document.querySelectorAll('[role=dialog] button')].find(b=>b.textContent.includes('重试安装')))")
        assertDialogBounds("installer-failed")
        bridge.clickButton("重试安装", "[role=dialog]")
        bridge.awaitCondition("document.querySelector('.app-update-download')?.dataset.phase === 'failed'")
        assertTrue("Installer error must stay readable", (bridge.evaluate("document.querySelector('[role=dialog]').textContent.includes('模拟安装器无法打开')") as Boolean))
    }

    @Test fun nativeUpdateRejectsInvalidMetadataWithoutCreatingAnInstaller() {
        try {
            bridge.invoke("download_app_update", JSONObject().put("url", "https://example.invalid/update.apk")
                .put("sha256", "invalid").put("downloadId", "dialog-qa-invalid"))
            fail("Invalid update metadata was accepted")
        } catch (error: InvokeRejected) {
            assertTrue("Native SHA-256 validation should reject the update", error.message?.contains("SHA-256") == true)
        }
        val updates = File(context.cacheDir, "updates")
        assertTrue("Rejected update left installer files", updates.listFiles()?.isEmpty() != false)
    }

    private fun update(phase: String, theme: String) {
        bridge.evaluate("window.dispatchEvent(new CustomEvent('ppclash-ui-qa',{detail:{update:${JSONObject.quote(phase)},theme:${JSONObject.quote(theme)}}}))")
        bridge.awaitCondition("document.querySelector('.app-update-download')?.dataset.phase === ${JSONObject.quote(phase)}")
    }

    private fun rotate(landscape: Boolean) {
        scenario!!.onActivity { it.requestedOrientation = if (landscape) ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_PORTRAIT }
        bridge.awaitCondition("window.innerWidth ${if (landscape) ">" else "<"} window.innerHeight")
        bridge.awaitCondition("!document.querySelector('[role=dialog]') || Math.abs(document.querySelector('[data-dialog-viewport]').getBoundingClientRect().width-document.documentElement.clientWidth)<1")
    }

    private fun assertDialogBounds(label: String): JSONObject {
        bridge.awaitCondition("Boolean(document.querySelector('[role=dialog]'))")
        bridge.awaitCondition("document.querySelector('[role=dialog]').getAnimations().every(a=>a.playState !== 'running')")
        val geometry = JSONObject(bridge.evaluate("""
            JSON.stringify((() => {
              const d=document.querySelector('[role=dialog]'),r=d.getBoundingClientRect(),b=d.parentElement,
                v=b.getBoundingClientRect(),s=getComputedStyle(b),body=d.querySelector('.dialog-scroll-body');
              const top=v.top+parseFloat(s.paddingTop),bottom=v.bottom-parseFloat(s.paddingBottom),
                left=v.left+parseFloat(s.paddingLeft),right=v.right-parseFloat(s.paddingRight);
              return {top:r.top,bottom:r.bottom,left:r.left,right:r.right,safeTop:top,safeBottom:bottom,safeLeft:left,safeRight:right,
                centerY:(r.top+r.bottom-top-bottom)/2,centerX:(r.left+r.right-left-right)/2,
                bodyHeight:body?.clientHeight || 0,bodyScroll:body?.scrollHeight || 0,
                overflow:document.documentElement.scrollWidth>document.documentElement.clientWidth,
                buttons:[...d.querySelectorAll('.app-update-actions button')].map(e=>{const b=e.getBoundingClientRect();return {top:b.top,bottom:b.bottom,left:b.left,right:b.right};})};
            })())
        """.trimIndent()) as String)
        android.util.Log.i("PPClashDialogQA", "$label $geometry")
        assertEquals("Vertical center: $label $geometry", 0.0, geometry.getDouble("centerY"), 1.0)
        assertEquals("Horizontal center: $label $geometry", 0.0, geometry.getDouble("centerX"), 1.0)
        assertTrue("Top safety gap: $label $geometry", geometry.getDouble("top") >= geometry.getDouble("safeTop") - 1)
        assertTrue("Bottom safety gap: $label $geometry", geometry.getDouble("bottom") <= geometry.getDouble("safeBottom") + 1)
        assertTrue("Left safety gap: $label $geometry", geometry.getDouble("left") >= geometry.getDouble("safeLeft") - 1)
        assertTrue("Right safety gap: $label $geometry", geometry.getDouble("right") <= geometry.getDouble("safeRight") + 1)
        assertFalse("Horizontal overflow: $label $geometry", geometry.getBoolean("overflow"))
        return geometry
    }

    private fun assertButtonsVisible(geometry: JSONObject) {
        val buttons = geometry.getJSONArray("buttons")
        assertEquals(2, buttons.length())
        for (index in 0 until buttons.length()) {
            val button = buttons.getJSONObject(index)
            assertTrue("Action clipped: $geometry", button.getDouble("top") >= geometry.getDouble("top") && button.getDouble("bottom") <= geometry.getDouble("bottom"))
            assertTrue("Action extends sideways: $geometry", button.getDouble("left") >= geometry.getDouble("left") && button.getDouble("right") <= geometry.getDouble("right"))
        }
    }

    private fun assertNavigationBounds(landscape: Boolean) {
        val result = bridge.evaluate("(() => {const nav=document.querySelector('.android-nav'),r=nav.getBoundingClientRect();return r.top>=0 && r.bottom<=window.innerHeight+1 && r.left>=0 && r.right<=window.innerWidth+1 && [...nav.querySelectorAll('button')].every(b=>b.getBoundingClientRect().height>=44);})()")
        assertEquals("Navigation outside visible viewport ($landscape)", true, result)
    }

    private fun awaitKeyboard() {
        instrumentation.uiAutomation.waitForIdle(300, 3_000)
        bridge.awaitCondition("Boolean(document.querySelector('[data-dialog-keyboard]'))")
        assertKeyboardBoundary()
    }

    private fun assertKeyboardBoundary() {
        var keyboardTop = 0.0
        scenario!!.onActivity { activity ->
            val view = activity.window.decorView
            val insets = ViewCompat.getRootWindowInsets(view)!!
            assertTrue("The real keyboard must be visible", insets.isVisible(WindowInsetsCompat.Type.ime()))
            val location = IntArray(2)
            view.getLocationOnScreen(location)
            keyboardTop = (location[1] + view.height - insets.getInsets(WindowInsetsCompat.Type.ime()).bottom).toDouble()
        }
        val bottom = bridge.screenY((bridge.evaluate("document.querySelector('[data-dialog-viewport]').getBoundingClientRect().bottom") as Number).toDouble())
        assertEquals("Visual viewport and native keyboard disagree", keyboardTop, bottom, 3.0)
        val cardBottom = bridge.screenY((bridge.evaluate("document.querySelector('[role=dialog]').getBoundingClientRect().bottom") as Number).toDouble())
        assertTrue("Card touches the keyboard", cardBottom < keyboardTop - 10)
    }

    private fun screenshot(name: String) {
        instrumentation.uiAutomation.waitForIdle(300, 3_000)
        bridge.evaluate("window.__dialogQaPainted=false;requestAnimationFrame(()=>requestAnimationFrame(()=>window.__dialogQaPainted=true))")
        bridge.awaitCondition("window.__dialogQaPainted === true")
        val bitmap = instrumentation.uiAutomation.takeScreenshot() ?: throw AssertionError("Could not capture $name")
        val directory = context.getExternalFilesDir("layout-qa")!!.apply { mkdirs() }
        File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        bitmap.recycle()
    }
}

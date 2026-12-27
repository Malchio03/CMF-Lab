package dev.cmflab.companion

import android.Manifest.permission.BLUETOOTH_CONNECT
import android.os.ParcelFileDescriptor.AutoCloseInputStream
import androidx.test.platform.app.InstrumentationRegistry
import dev.cmflab.core.PairingCode
import dev.cmflab.core.PairingKey
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNotNull
import org.junit.Before

/**
 * The real service, on Android, with the real watch app in the SDK's simulator on the computer. `scripts/e2e-android`
 * starts both and passes the address; without one these tests are skipped.
 */
abstract class WatchTest {
    protected val instrumentation = checkNotNull(InstrumentationRegistry.getInstrumentation())
    protected val context = checkNotNull(instrumentation.targetContext)
    protected val store = Store(context)
    private val arguments = InstrumentationRegistry.getArguments()

    @Before
    fun prepare() {
        assumeNotNull(arguments.getString("simulator"))
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, BLUETOOTH_CONNECT)
        store.pair(PairingKey.of(checkNotNull(PairingCode.parse(checkNotNull(arguments.getString("code"))))))
        store.watch = SimulatorTransport.PREFIX + arguments.getString("simulator")
        store.enabled = true
    }

    @After
    fun stopService() = WatchService.stop(context)

    protected fun shell(command: String) =
        AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use { it.readBytes().decodeToString() }

    protected fun allowNotificationAccess() {
        shell("cmd notification allow_listener ${NotificationAccess.component(context).flattenToString()}")
        waitUntil("access to notifications") { NotificationAccess.isGranted(context) }
    }

    protected fun waitUntil(what: String, condition: () -> Boolean) {
        val end = System.currentTimeMillis() + 30_000
        while (!condition() && System.currentTimeMillis() < end) Thread.sleep(50)
        assertTrue("waited in vain for $what", condition())
    }
}

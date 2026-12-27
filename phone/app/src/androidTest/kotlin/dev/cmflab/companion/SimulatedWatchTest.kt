package dev.cmflab.companion

import android.Manifest.permission.BLUETOOTH_CONNECT
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.cmflab.core.PairingCode
import dev.cmflab.core.PairingKey
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeNotNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The real service, on Android, with the real watch app in the SDK's simulator on the computer. `scripts/e2e-android`
 * starts both and passes the port; without one the test is skipped.
 */
@RunWith(AndroidJUnit4::class)
class SimulatedWatchTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val arguments = InstrumentationRegistry.getArguments()

    @Before
    fun setUp() {
        assumeNotNull(arguments.getString("simulator"))
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, BLUETOOTH_CONNECT)
        val store = Store(context)
        store.pair(PairingKey.of(checkNotNull(PairingCode.parse(checkNotNull(arguments.getString("code"))))))
        store.watch = SimulatorTransport.PREFIX + arguments.getString("simulator")
        store.enabled = true
    }

    @After
    fun tearDown() = WatchService.stop(context)

    @Test
    fun pairsAndConnects() {
        WatchService.startIfWanted(context)
        waitFor(ConnectionStatus.OPEN)
        assertEquals("the HELLO is stored", true, checkNotNull(Store(context).pairing).lastHello.epoch > 0)
    }

    private fun waitFor(wanted: ConnectionStatus) {
        val end = System.currentTimeMillis() + 30_000
        while (WatchService.connection.value != wanted && System.currentTimeMillis() < end) Thread.sleep(50)
        assertEquals(wanted, WatchService.connection.value)
    }
}

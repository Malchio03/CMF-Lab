package dev.cmflab.companion

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** What only the radio can do: `scripts/e2e-firmware --android`. The watch app is open and paired. */
@RunWith(AndroidJUnit4::class)
class BluetoothTest : WatchTest() {
    override fun clean() {
        shell("cmd bluetooth_manager enable")
    }

    @Test
    fun connectsAgainAfterBluetoothWasOff() {
        WatchService.startIfWanted(context)
        waitFor(ConnectionStatus.OPEN)
        shell("cmd bluetooth_manager disable")
        waitFor(ConnectionStatus.BLUETOOTH_OFF)
        shell("cmd bluetooth_manager enable")
        waitFor(ConnectionStatus.OPEN)
    }

    /** The script restarts the watch when the session is open, and opens the app again. */
    @Test
    fun connectsAgainAfterTheWatchWasAway() {
        WatchService.startIfWanted(context)
        waitFor(ConnectionStatus.OPEN)
        waitFor(ConnectionStatus.CONNECTING, seconds = 90)
        waitFor(ConnectionStatus.OPEN, seconds = 180)
    }

    @Test
    fun staysConnectedWhenTheOtherAppLeaves() {
        WatchService.startIfWanted(context)
        waitFor(ConnectionStatus.OPEN)
        closeNeighbour()
        Thread.sleep(6_000) // longer than the watch waits for an answer
        assertEquals(ConnectionStatus.OPEN, WatchService.connection.value)
    }

    private fun waitFor(status: ConnectionStatus, seconds: Int = 30) =
        waitUntil("$status", seconds) { WatchService.connection.value == status }
}

package dev.cmflab.companion

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PairingTest : WatchTest() {
    @Test
    fun pairsAndConnects() {
        WatchService.startIfWanted(context)
        waitUntil("an open session") { WatchService.connection.value == ConnectionStatus.OPEN }
        assertTrue("the HELLO is stored", checkNotNull(Store(context).pairing).lastHello.epoch > 0)
    }
}

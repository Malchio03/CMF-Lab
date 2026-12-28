package dev.cmflab.companion

import android.Manifest.permission.BLUETOOTH_CONNECT
import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.os.ParcelFileDescriptor.AutoCloseInputStream
import androidx.test.platform.app.InstrumentationRegistry
import dev.cmflab.core.PairingCode
import dev.cmflab.core.PairingKey
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNotNull
import org.junit.Before
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

/**
 * The real service, on Android, with the real watch app in the SDK's simulator on the computer. `scripts/e2e-android`
 * starts both and passes the address; without one these tests are skipped. With "bluetooth" in its place the watch is found
 * on the (virtual) radio: `scripts/e2e-firmware --android`. "neighbour" adds another GATT client on the same link, as the
 * manufacturer's app is.
 */
abstract class WatchTest {
    protected val instrumentation = checkNotNull(InstrumentationRegistry.getInstrumentation())
    protected val context = checkNotNull(instrumentation.targetContext)
    protected val store = Store(context)
    private val arguments = InstrumentationRegistry.getArguments()
    private var isPrepared = false
    private var neighbour: BluetoothGatt? = null

    @Before
    fun prepare() {
        assumeNotNull(arguments.getString("simulator"))
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, BLUETOOTH_CONNECT)
        store.pair(PairingKey.of(checkNotNull(PairingCode.parse(checkNotNull(arguments.getString("code"))))))
        store.watch = arguments.getString("simulator").let { if (it == "bluetooth") scan() else SimulatorTransport.PREFIX + it }
        store.enabled = true
        if (arguments.getString("neighbour") != null) neighbour = connectNeighbour(checkNotNull(store.watch))
        isPrepared = true
    }

    @After
    fun finish() {
        if (!isPrepared) return // JUnit comes here also after a skipped test
        clean()
        WatchService.stop(context)
        closeNeighbour()
        Thread.sleep(500) // so that an error while the service stops still counts
    }

    @SuppressLint("MissingPermission")
    private fun connectNeighbour(address: String): BluetoothGatt {
        val discovered = CountDownLatch(1)
        val callback = object : BluetoothGattCallback() {
            override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
                if (newState == BluetoothProfile.STATE_CONNECTED) gatt.discoverServices()
            }

            override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
                gatt.services.flatMap { it.characteristics }.forEach { gatt.setCharacteristicNotification(it, true) }
                discovered.countDown()
            }
        }
        val gatt = checkNotNull(
            context.getSystemService(BluetoothManager::class.java).adapter.getRemoteDevice(address)
                .connectGatt(context, false, callback, BluetoothDevice.TRANSPORT_LE),
        )
        assertTrue("the neighbour connects", discovered.await(30, TimeUnit.SECONDS))
        return gatt
    }

    @SuppressLint("MissingPermission")
    protected fun closeNeighbour() {
        neighbour?.close()
        neighbour = null
    }

    /** The address of a watch nearby. The companion itself never scans: it offers the paired devices. */
    @SuppressLint("MissingPermission")
    private fun scan(): String {
        val found = AtomicReference<String>()
        val callback = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, result: ScanResult) {
                if (result.scanRecord?.deviceName?.startsWith("CMF Watch") == true) found.set(result.device.address)
            }
        }
        instrumentation.uiAutomation.adoptShellPermissionIdentity()
        try {
            val scanner = context.getSystemService(BluetoothManager::class.java).adapter.bluetoothLeScanner!!
            scanner.startScan(callback)
            waitUntil("a watch on the radio") { found.get() != null }
            scanner.stopScan(callback)
        } finally {
            instrumentation.uiAutomation.dropShellPermissionIdentity()
        }
        return found.get()
    }

    /** Undoes what the test did to the phone. */
    protected open fun clean() {}

    protected fun shell(command: String) =
        AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use { it.readBytes().decodeToString() }

    protected fun allowNotificationAccess() {
        shell("cmd notification allow_listener ${NotificationAccess.component(context).flattenToString()}")
        waitUntil("access to notifications") { NotificationAccess.isGranted(context) }
    }

    protected fun waitUntil(what: String, seconds: Int = 30, condition: () -> Boolean) {
        val end = System.currentTimeMillis() + seconds * 1000L
        while (!condition() && System.currentTimeMillis() < end) Thread.sleep(50)
        assertTrue("waited in vain for $what", condition())
    }
}

package dev.cmflab.companion

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothStatusCodes
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build
import android.os.Handler
import android.os.SystemClock
import android.util.Log
import dev.cmflab.core.HostStep
import dev.cmflab.core.Port
import dev.cmflab.core.StubHost
import java.util.UUID

/**
 * Bluetooth Low Energy: a second GATT client next to the manufacturer's app, on the link the phone already has.
 *
 * Android allows one GATT operation at a time and silently drops the others, so writes wait in [operations]. The
 * protocol with the firmware is in [StubHost]; this class only moves its bytes.
 */
@SuppressLint("MissingPermission") // WatchService starts this only with BLUETOOTH_CONNECT
class BleTransport(
    private val context: Context,
    private val handler: Handler,
    private val store: Store,
    private val listener: Transport.Listener,
) : Transport {
    private val adapter: BluetoothAdapter? = context.getSystemService(BluetoothManager::class.java)?.adapter
    private val host = StubHost(store.transportKey)
    private var gatt: BluetoothGatt? = null
    private val operations = ArrayDeque<(BluetoothGatt) -> Boolean>()
    private var busy = false
    private var ready = false
    private val tick = Runnable { perform(host.tick(now())) }
    private val reconnect = Runnable { connect() }

    private val bluetoothSwitched = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR)) {
                BluetoothAdapter.STATE_ON -> connect()
                BluetoothAdapter.STATE_TURNING_OFF, BluetoothAdapter.STATE_OFF -> {
                    close()
                    listener.onState(LinkState.BLUETOOTH_OFF)
                }
            }
        }
    }

    override fun start() {
        // Not with the service's own context: stop() runs after onDestroy, when Android has already removed the receivers
        // of the service. Only the system can send this one, so it needs no flag against other apps.
        context.applicationContext.registerReceiver(bluetoothSwitched, IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED), null, handler)
        connect()
    }

    override fun stop() {
        context.applicationContext.unregisterReceiver(bluetoothSwitched)
        close()
    }

    override fun send(frames: List<ByteArray>) {
        if (frames.isNotEmpty()) perform(host.send(frames, now()))
    }

    private fun connect() {
        close()
        val address = store.watch
        if (adapter?.isEnabled != true || address == null) {
            listener.onState(LinkState.BLUETOOTH_OFF)
            return
        }
        listener.onState(LinkState.CONNECTING)
        // autoConnect: Android waits for the watch at low power, for hours if it has to
        @Suppress("DEPRECATION") // its replacement is only in Android 17
        gatt = adapter.getRemoteDevice(address)
            .connectGatt(context, true, callback, BluetoothDevice.TRANSPORT_LE, BluetoothDevice.PHY_LE_1M_MASK, handler)
    }

    private fun close() {
        handler.removeCallbacks(reconnect)
        handler.removeCallbacks(tick)
        host.disconnected()
        operations.clear()
        busy = false
        ready = false
        gatt?.close()
        gatt = null
    }

    /** Starts from nothing: after an error the state of a BluetoothGatt cannot be trusted. */
    private fun startAgain(why: String) {
        Log.i(TAG, "connecting again: $why")
        close()
        listener.onState(LinkState.CONNECTING)
        handler.postDelayed(reconnect, RECONNECT_MS)
    }

    /** There is nothing to say to such a watch, so its link is left to the manufacturer's app. Only a new start tries again. */
    private fun leave() {
        Log.i(TAG, "the watch does not run community firmware")
        close()
        listener.onState(LinkState.UNSUPPORTED)
    }

    private val callback = object : BluetoothGattCallback() {
        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
            if (gatt != this@BleTransport.gatt) return
            when {
                newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS ->
                    if (!gatt.requestMtu(MTU)) gatt.discoverServices()
                newState == BluetoothProfile.STATE_DISCONNECTED -> startAgain("link lost, status $status")
            }
        }

        override fun onMtuChanged(gatt: BluetoothGatt, mtu: Int, status: Int) {
            // The other GATT client can change the MTU later on: that is not our setup.
            if (gatt == this@BleTransport.gatt && !ready && operations.isEmpty() && !busy) gatt.discoverServices()
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            if (gatt != this@BleTransport.gatt || ready) return
            if (status != BluetoothGatt.GATT_SUCCESS) { // says nothing about the watch
                startAgain("its services could not be read, status $status")
                return
            }
            val wanted = listOf(SHELL_NOTIFY, COMMAND_NOTIFY).map { gatt.find(it) }
            if (wanted.any { it == null } || gatt.find(COMMAND_WRITE) == null) {
                leave()
                return
            }
            ready = true
            wanted.filterNotNull().forEach { characteristic -> operation { it.subscribe(characteristic) } }
            // runs when both subscriptions are done
            operation {
                handler.post {
                    if (gatt != this@BleTransport.gatt) return@post
                    busy = false
                    perform(host.connected(now()))
                    nextOperation()
                }
                true
            }
        }

        override fun onDescriptorWrite(gatt: BluetoothGatt, descriptor: BluetoothGattDescriptor, status: Int) =
            finished(gatt, status)

        override fun onCharacteristicWrite(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic, status: Int) =
            finished(gatt, status)

        override fun onCharacteristicChanged(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic, value: ByteArray) {
            if (gatt != this@BleTransport.gatt) return
            when (characteristic.uuid) {
                SHELL_NOTIFY -> perform(host.shellNotified(value, now()))
                COMMAND_NOTIFY -> perform(host.commandNotified(value, now()))
            }
        }

        @Deprecated("Android 12 still calls this one")
        @Suppress("DEPRECATION")
        override fun onCharacteristicChanged(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                onCharacteristicChanged(gatt, characteristic, characteristic.value ?: return)
            }
        }
    }

    private fun perform(steps: List<HostStep>) {
        for (step in steps) {
            when (step) {
                is HostStep.Write -> operation { it.write(step.port, step.bytes) }
                is HostStep.LearnedKey -> store.transportKey = step.key
                is HostStep.Received -> listener.onFrame(step.message)
                HostStep.Ready -> listener.onState(LinkState.LINKED)
                HostStep.Unsupported -> leave()
            }
        }
        handler.removeCallbacks(tick)
        if (host.wakeAt != Long.MAX_VALUE) handler.postDelayed(tick, (host.wakeAt - now()).coerceAtLeast(0))
    }

    private fun operation(run: (BluetoothGatt) -> Boolean) {
        operations += run
        nextOperation()
    }

    private fun nextOperation() {
        val gatt = gatt ?: return
        if (busy) return
        val operation = operations.removeFirstOrNull() ?: return
        busy = true
        if (!operation(gatt)) startAgain("Android refused a GATT operation")
    }

    private fun finished(gatt: BluetoothGatt, status: Int) {
        if (gatt != this.gatt) return
        busy = false
        if (status == BluetoothGatt.GATT_SUCCESS) nextOperation() else startAgain("a GATT operation failed, status $status")
    }

    private fun BluetoothGatt.find(id: UUID): BluetoothGattCharacteristic? =
        services.firstNotNullOfOrNull { it.getCharacteristic(id) }

    private fun BluetoothGatt.subscribe(characteristic: BluetoothGattCharacteristic): Boolean {
        val descriptor = characteristic.getDescriptor(NOTIFY_SWITCH) ?: return false
        val enable = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
        return setCharacteristicNotification(characteristic, true) &&
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                writeDescriptor(descriptor, enable) == BluetoothStatusCodes.SUCCESS
            } else {
                @Suppress("DEPRECATION")
                descriptor.setValue(enable) && writeDescriptor(descriptor)
            }
    }

    private fun BluetoothGatt.write(port: Port, bytes: ByteArray): Boolean {
        val characteristic = find(if (port == Port.SHELL) SHELL_WRITE else COMMAND_WRITE) ?: return false
        // with a response, so that Android also splits what does not fit in the MTU
        val type = BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            writeCharacteristic(characteristic, bytes, type) == BluetoothStatusCodes.SUCCESS
        } else {
            @Suppress("DEPRECATION")
            characteristic.run {
                writeType = type
                setValue(bytes) && writeCharacteristic(this)
            }
        }
    }

    private fun now() = SystemClock.elapsedRealtime()

    private companion object {
        const val TAG = "BleTransport"
        const val MTU = 247
        const val RECONNECT_MS = 2000L

        // docs/abi-1.4.md, "Writing a host", in cmf-watch-sdk
        val SHELL_WRITE: UUID = UUID.fromString("77d4ff01-2fe2-2334-0d35-9ccd078f529c")
        val SHELL_NOTIFY: UUID = UUID.fromString("77d4ff02-2fe2-2334-0d35-9ccd078f529c")
        val COMMAND_WRITE: UUID = UUID.fromString("0000fff2-0000-1000-8000-00805f9b34fb")
        val COMMAND_NOTIFY: UUID = UUID.fromString("0000fff1-0000-1000-8000-00805f9b34fb")
        /** Client Characteristic Configuration, from the Bluetooth specification. */
        val NOTIFY_SWITCH: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
    }
}

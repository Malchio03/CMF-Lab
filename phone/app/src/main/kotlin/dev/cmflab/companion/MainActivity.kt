package dev.cmflab.companion

import android.Manifest.permission.BLUETOOTH_CONNECT
import android.Manifest.permission.POST_NOTIFICATIONS
import android.annotation.SuppressLint
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import dev.cmflab.core.Message
import dev.cmflab.core.PairingCode
import dev.cmflab.core.PairingKey

class MainActivity : ComponentActivity() {
    /** Raised whenever the user comes back, perhaps from the system settings: permissions may have changed there. */
    private var visits by mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // the app is always dark, also when the phone is not: light icons in the status bar
        val bars = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = Color(0xFF7DE2C3))) {
                Surface(Modifier.fillMaxSize()) { CompanionScreen(visits) }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        visits++
        WatchService.startIfWanted(this)
    }
}

@Composable
private fun CompanionScreen(visits: Int) {
    val context = LocalContext.current
    val store = remember { Store(context) }
    var changes by remember { mutableIntStateOf(0) }
    val state = remember(visits, changes) { Setup.read(context, store) }
    val status by WatchService.connection.collectAsState()
    val changed: () -> Unit = { changes++ }

    Column(
        Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Text(stringResource(R.string.app_name), style = MaterialTheme.typography.headlineMedium)
        if (!state.devicesAllowed) {
            DevicePermissions(changed)
        } else {
            // what is used every day comes before what is set up once
            if (status != ConnectionStatus.OFF) NavigationCard(store, state.locationAllowed, state.locationAlways, state.locationOn, changed)
            if (state.watch != null && state.paired) ConnectionCard(state, status, store, changed)
            WatchCard(state, store, changed)
            if (state.watch != null) PairingCard(state, store, changed)
            AccessCard(state)
            if (state.notificationsAllowed) TurnsCard(store)
            if (state.watch != null && state.notificationsAllowed) MessagesCard(store)
        }
    }
}

/** What is set up so far. */
private class Setup(
    val devicesAllowed: Boolean,
    val bonded: List<Device>,
    val watch: Device?,
    val paired: Boolean,
    val enabled: Boolean,
    val notificationsAllowed: Boolean,
    val locationAllowed: Boolean,
    val locationAlways: Boolean,
    val locationOn: Boolean,
) {
    class Device(val name: String, val address: String)

    companion object {
        fun read(context: Context, store: Store): Setup {
            val allowed = context.checkSelfPermission(BLUETOOTH_CONNECT) == PERMISSION_GRANTED
            val bonded = if (allowed) bonded(context) + simulators.map { (address, name) -> Device(name, address) } else emptyList()
            val watch = store.watch?.let { address -> bonded.find { it.address == address } ?: Device(address, address) }
            return Setup(
                allowed, bonded, watch, store.pairing != null, store.enabled, NotificationAccess.isGranted(context),
                Locations.isAllowed(context), Locations.isAlwaysAllowed(context), Locations.isOn(context),
            )
        }

        @SuppressLint("MissingPermission") // the caller checked it
        private fun bonded(context: Context): List<Device> =
            context.getSystemService(BluetoothManager::class.java)?.adapter?.bondedDevices.orEmpty()
                .map { Device(it.name ?: it.address, it.address) }.sortedBy(Device::name)
    }
}

@Composable
private fun DevicePermissions(onChange: () -> Unit) {
    val request = rememberLauncherForActivityResult(RequestMultiplePermissions()) { onChange() }
    Section(R.string.permissions_title) {
        Text(stringResource(R.string.permission_devices))
        Button({
            val notifications = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) arrayOf(POST_NOTIFICATIONS) else emptyArray()
            request.launch(arrayOf(BLUETOOTH_CONNECT) + notifications)
        }) { Text(stringResource(R.string.allow)) }
    }
}

@Composable
private fun WatchCard(state: Setup, store: Store, onChange: () -> Unit) {
    val context = LocalContext.current
    val choose = { address: String? ->
        store.watch = address
        WatchService.restart(context)
        onChange()
    }
    Section(R.string.watch_title) {
        when {
            state.watch != null -> {
                Text(state.watch.name)
                OutlinedButton({ choose(null) }) { Text(stringResource(R.string.change)) }
            }
            state.bonded.isEmpty() -> Text(stringResource(R.string.watch_none))
            else -> {
                Text(stringResource(R.string.watch_choose))
                for (device in state.bonded) {
                    OutlinedButton({ choose(device.address) }, Modifier.fillMaxWidth()) { Text(device.name) }
                }
            }
        }
    }
}

@Composable
private fun PairingCard(state: Setup, store: Store, onChange: () -> Unit) {
    val context = LocalContext.current
    // not saved anywhere, also not when the screen turns: only the key derived from it is
    var code by remember { mutableStateOf<PairingCode?>(null) }
    Section(R.string.pairing_title) {
        if (state.paired) Text(stringResource(R.string.pairing_done))
        OutlinedButton({
            code = PairingCode.random().also { store.pair(PairingKey.of(it)) }
            store.enabled = true
            WatchService.restart(context)
            onChange()
        }) { Text(stringResource(R.string.pairing_new)) }
    }
    code?.let { CodeDialog(it) { code = null } }
}

/** Only its button closes it: nothing can bring the digits back. They do not appear in screenshots, recordings or the list of recent apps. */
@Composable
private fun CodeDialog(code: PairingCode, onDone: () -> Unit) {
    AlertDialog(
        onDismissRequest = {},
        confirmButton = { Button(onDone) { Text(stringResource(R.string.done)) } },
        title = { Text(stringResource(R.string.pairing_title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(
                    code.digits.chunked(4).chunked(2).joinToString("\n") { it.joinToString("  ") },
                    style = MaterialTheme.typography.headlineMedium,
                    fontFamily = FontFamily.Monospace,
                )
                Text(stringResource(R.string.pairing_explanation))
            }
        },
        properties = DialogProperties(securePolicy = SecureFlagPolicy.SecureOn),
    )
}

/** For the music, the messages and Google Maps. Only the system's own settings can grant this. */
@Composable
private fun AccessCard(state: Setup) {
    val context = LocalContext.current
    Section(R.string.access_title) {
        Text(stringResource(if (state.notificationsAllowed) R.string.access_granted else R.string.access_explanation))
        OutlinedButton({
            context.startActivity(
                Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                    .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, NotificationAccess.component(context).flattenToString()),
            )
        }) { Text(stringResource(R.string.access_open)) }
    }
}

@Composable
private fun MessagesCard(store: Store) {
    val context = LocalContext.current
    var shown by remember { mutableStateOf(store.showMessages) }
    var replies by remember { mutableStateOf(List(Message.REPLIES_MAX) { store.quickReplies.getOrElse(it) { "" } }) }
    Section(R.string.messages_title) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.messages_explanation), Modifier.weight(1f).padding(end = 12.dp))
            Switch(shown, {
                shown = it
                store.showMessages = it
                WatchService.messagesChanged(context)
            })
        }
        if (!shown) return@Section
        Text(stringResource(R.string.messages_replies))
        replies.forEachIndexed { index, reply ->
            OutlinedTextField(reply, { typed ->
                if (typed.encodeToByteArray().size <= Message.QUICK_REPLY_MAX) { // the watch would get it cut
                    replies = replies.toMutableList().also { it[index] = typed }
                    store.quickReplies = replies
                }
            }, Modifier.fillMaxWidth(), singleLine = true)
        }
    }
}

/** For a watch as it was bought: it needs neither CMF Lab on the watch nor a pairing with it. */
@Composable
private fun TurnsCard(store: Store) {
    val context = LocalContext.current
    var shown by remember { mutableStateOf(store.turnAlerts) }
    Section(R.string.turns_title) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.turns_explanation), Modifier.weight(1f).padding(end = 12.dp))
            Switch(shown, {
                shown = it
                store.turnAlerts = it
            })
        }
        if (shown) OutlinedButton({ TurnNotifications.tryOut(context) }) { Text(stringResource(R.string.turns_try)) }
    }
}

@Composable
private fun ConnectionCard(state: Setup, status: ConnectionStatus, store: Store, onChange: () -> Unit) {
    val context = LocalContext.current
    Section(R.string.connection_title) {
        Text(stringResource(status.text))
        OutlinedButton({
            store.enabled = !state.enabled
            if (store.enabled) WatchService.startIfWanted(context) else WatchService.stop(context)
            onChange()
        }) { Text(stringResource(if (state.enabled) R.string.stop else R.string.start)) }
    }
}

@Composable
internal fun Section(title: Int, content: @Composable ColumnScope.() -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
            Text(stringResource(title), style = MaterialTheme.typography.titleMedium)
            content()
        }
    }
}

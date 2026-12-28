package dev.cmflab.companion

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import dev.cmflab.core.Destination
import dev.cmflab.core.OpenStreetMap
import dev.cmflab.core.Progress
import dev.cmflab.core.Travel
import java.util.Locale

private val Travel.label
    get() = when (this) {
        Travel.FOOT -> R.string.travel_foot
        Travel.BIKE -> R.string.travel_bike
        Travel.CAR -> R.string.travel_car
    }

private val Progress.label
    get() = when (this) {
        Progress.IDLE, Progress.SEARCHING -> R.string.trip_searching
        Progress.UNDERWAY -> R.string.trip_underway
        Progress.OFF_ROUTE -> R.string.trip_off_route
        Progress.ARRIVED -> R.string.trip_arrived
        Progress.FAILED -> R.string.trip_failed
    }

@Composable
fun NavigationCard(store: Store, locationAllowed: Boolean, locationAlways: Boolean, locationOn: Boolean, onChange: () -> Unit) {
    val context = LocalContext.current
    val trip by WatchService.trip.collectAsState()
    val request = rememberLauncherForActivityResult(RequestMultiplePermissions()) { onChange() }
    Section(R.string.navigation_title) {
        val current = trip
        when {
            !locationAllowed -> {
                Text(stringResource(R.string.navigation_permission))
                Button({ request.launch(arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)) }) { Text(stringResource(R.string.allow)) }
            }
            current != null -> {
                Text(current.name)
                Text(stringResource(if (locationOn) current.progress.label else R.string.trip_location_off))
                OutlinedButton({ WatchService.endTrip(context) }) { Text(stringResource(R.string.trip_end)) }
            }
            else -> DestinationSearch(store)
        }
        if (locationAllowed) SpeakSwitch(store)
        if (locationAllowed && !locationAlways) {
            Text(stringResource(R.string.navigation_always))
            // Android does not ask for this one in a dialog: it opens its settings
            OutlinedButton({ request.launch(arrayOf(ACCESS_BACKGROUND_LOCATION)) }) { Text(stringResource(R.string.navigation_always_open)) }
        }
    }
}

@Composable
private fun SpeakSwitch(store: Store) {
    var speak by remember { mutableStateOf(store.speak) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(stringResource(R.string.navigation_speak), Modifier.weight(1f).padding(end = 12.dp))
        Switch(speak, {
            speak = it
            store.speak = it
        })
    }
}

@Composable
private fun DestinationSearch(store: Store) {
    val context = LocalContext.current
    var travel by remember { mutableStateOf(store.travel) }
    var text by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf(false) }
    // null before the first search
    var found by remember { mutableStateOf<List<Destination>?>(null) }
    var failed by remember { mutableStateOf(false) }

    fun search() {
        if (text.isBlank() || searching) return
        searching = true
        val address = OpenStreetMap.searchUrl(store.server(MapServer.SEARCH), text.trim(), Locale.getDefault().toLanguageTag())
        MapServer.SEARCH.ask(address) { json ->
            val places = json?.let(OpenStreetMap::places)
            context.mainExecutor.execute {
                searching = false
                failed = places == null
                found = places
            }
        }
    }

    Text(stringResource(R.string.navigation_explanation))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (choice in Travel.entries) {
            FilterChip(travel == choice, {
                travel = choice
                store.travel = choice
            }, { Text(stringResource(choice.label)) })
        }
    }
    OutlinedTextField(
        text, { text = it }, Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.navigation_where)) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { search() }),
    )
    Button(::search, enabled = !searching) { Text(stringResource(R.string.navigation_search)) }
    if (failed) Text(stringResource(R.string.navigation_failed))
    found?.let { places ->
        if (places.isEmpty()) Text(stringResource(R.string.navigation_nothing))
        for (place in places) {
            OutlinedButton({ WatchService.go(context, place, travel) }, Modifier.fillMaxWidth()) { Text(place.address) }
        }
    }
    Text(OpenStreetMap.ATTRIBUTION, style = MaterialTheme.typography.bodySmall)
    Servers(store)
}

/** The operators of the public servers may ask an app to go elsewhere; that must not need a new version. */
@Composable
private fun Servers(store: Store) {
    var open by remember { mutableStateOf(false) }
    TextButton({ open = !open }) { Text(stringResource(R.string.servers)) }
    if (!open) return
    for (server in MapServer.entries) {
        var address by remember { mutableStateOf(store.server(server)) }
        OutlinedTextField(address, {
            address = it
            store.setServer(server, it)
        }, Modifier.fillMaxWidth(), label = { Text(stringResource(server.label)) }, singleLine = true)
    }
}

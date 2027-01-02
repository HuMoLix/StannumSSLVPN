package com.stannum.sslvpn.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Logout
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.VpnKey
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.theme.StannumAmber
import com.stannum.sslvpn.ui.theme.StannumEmerald
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode

@Composable
fun HomeScreen(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    repository: StannumRepository,
    onConnectRequested: () -> Unit,
    onDisconnectRequested: () -> Unit,
) {
    var selectedTab by remember { mutableIntStateOf(0) }

    Scaffold(
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = selectedTab == 0,
                    onClick = { selectedTab = 0 },
                    icon = { Icon(Icons.Rounded.VpnKey, contentDescription = null) },
                    label = { Text(stringResource(R.string.tab_connection)) },
                )
                NavigationBarItem(
                    selected = selectedTab == 1,
                    onClick = { selectedTab = 1 },
                    icon = { Icon(Icons.Rounded.Person, contentDescription = null) },
                    label = { Text(stringResource(R.string.tab_profile)) },
                )
                NavigationBarItem(
                    selected = selectedTab == 2,
                    onClick = { selectedTab = 2 },
                    icon = { Icon(Icons.Rounded.Settings, contentDescription = null) },
                    label = { Text(stringResource(R.string.tab_settings)) },
                )
                NavigationBarItem(
                    selected = selectedTab == 3,
                    onClick = { selectedTab = 3 },
                    icon = { Icon(Icons.Rounded.Info, contentDescription = null) },
                    label = { Text(stringResource(R.string.tab_about)) },
                )
            }
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            when (selectedTab) {
                0 -> ConnectionTab(snapshot, stage, onConnectRequested, onDisconnectRequested)
                1 -> ProfileTab(snapshot, repository)
                2 -> SettingsTab(snapshot, repository)
                else -> AboutTab(snapshot, repository)
            }
        }
    }
}

@Composable
private fun ConnectionTab(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    onConnect: () -> Unit,
    onDisconnect: () -> Unit,
) {
    val online = snapshot.status == MobileConnectionStatus.ONLINE
    val connecting = snapshot.status == MobileConnectionStatus.CONNECTING
    val statusColor = when {
        online -> StannumEmerald
        connecting -> StannumAmber
        else -> MaterialTheme.colorScheme.outline
    }

    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(CircleShape)
                    .background(statusColor.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.PowerSettingsNew,
                    contentDescription = null,
                    tint = statusColor,
                    modifier = Modifier.size(36.dp),
                )
            }
            Text(
                text = when {
                    stage.message.isNotBlank() -> stage.message
                    online -> stringResource(R.string.status_online)
                    connecting -> stringResource(R.string.status_connecting)
                    else -> stringResource(R.string.status_offline)
                },
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.SemiBold,
            )
            Button(
                onClick = { if (online || connecting) onDisconnect() else onConnect() },
                colors = ButtonDefaults.buttonColors(
                    containerColor = if (online) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                ),
                modifier = Modifier.fillMaxWidth().height(48.dp),
            ) {
                Text(
                    if (online || connecting) stringResource(R.string.action_disconnect)
                    else stringResource(R.string.action_connect),
                )
            }
        }
    }

    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            KeyValueRow(stringResource(R.string.label_server), snapshot.serverAddress.ifBlank { "—" })
            HorizontalDivider()
            KeyValueRow(stringResource(R.string.label_vip), snapshot.virtualIp.ifBlank { "—" })
            HorizontalDivider()
            KeyValueRow(
                stringResource(R.string.label_engine),
                if (snapshot.engine == MobileTunnelEngine.WG) "WG" else "STP",
            )
            HorizontalDivider()
            KeyValueRow(stringResource(R.string.label_protocol), snapshot.protocol)
            HorizontalDivider()
            KeyValueRow("DNS", snapshot.dnsServer.ifBlank { "—" })
            HorizontalDivider()
            KeyValueRow("MTU", snapshot.mtu.toString())
        }
    }

    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            MetricCol("↑", formatRate(snapshot.upKbps), formatBytes(snapshot.upBytes))
            MetricCol("↓", formatRate(snapshot.downKbps), formatBytes(snapshot.downBytes))
        }
    }
}

@Composable
private fun ProfileTab(snapshot: MobileSnapshot, repository: StannumRepository) {
    val scope = rememberCoroutineScope()
    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            KeyValueRow(stringResource(R.string.field_account), snapshot.username)
            HorizontalDivider()
            KeyValueRow(stringResource(R.string.label_role), snapshot.role)
            HorizontalDivider()
            KeyValueRow(
                stringResource(R.string.label_expires),
                if (snapshot.daysRemaining > 365_000) "∞"
                else snapshot.expiresAt.ifBlank { "—" },
            )
            HorizontalDivider()
            KeyValueRow(
                stringResource(R.string.label_quota),
                if (snapshot.remainingBytes > 1000L * 1024L * 1024L * 1024L * 1024L) "∞"
                else formatSignedBytes(snapshot.remainingBytes),
            )
            HorizontalDivider()
            KeyValueRow(
                stringResource(R.string.label_devices),
                "${snapshot.boundDeviceCount} / ${if (snapshot.maxDeviceCount == 0u) "∞" else snapshot.maxDeviceCount.toString()}",
            )
        }
    }
    OutlinedButton(
        onClick = { scope.launch { repository.logout() } },
        modifier = Modifier.fillMaxWidth().height(48.dp),
    ) {
        Icon(Icons.Rounded.Logout, contentDescription = null, modifier = Modifier.size(18.dp))
        Spacer(Modifier.size(8.dp))
        Text(stringResource(R.string.action_logout))
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettingsTab(snapshot: MobileSnapshot, repository: StannumRepository) {
    val scope = rememberCoroutineScope()
    val engineLocked = snapshot.status != MobileConnectionStatus.OFFLINE

    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text(stringResource(R.string.label_engine), style = MaterialTheme.typography.titleSmall)
            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                SegmentedButton(
                    selected = snapshot.engine == MobileTunnelEngine.STP,
                    onClick = { scope.launch { repository.updateSettings(engine = MobileTunnelEngine.STP) } },
                    enabled = !engineLocked,
                    shape = SegmentedButtonDefaults.itemShape(0, 2),
                ) { Text("STP") }
                SegmentedButton(
                    selected = snapshot.engine == MobileTunnelEngine.WG,
                    onClick = { scope.launch { repository.updateSettings(engine = MobileTunnelEngine.WG) } },
                    enabled = !engineLocked,
                    shape = SegmentedButtonDefaults.itemShape(1, 2),
                ) { Text("WG") }
            }

            Text(stringResource(R.string.label_tunnel_mode), style = MaterialTheme.typography.titleSmall)
            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                SegmentedButton(
                    selected = snapshot.tunnelMode == MobileTunnelMode.GLOBAL,
                    onClick = { scope.launch { repository.updateSettings(tunnelMode = MobileTunnelMode.GLOBAL) } },
                    shape = SegmentedButtonDefaults.itemShape(0, 2),
                ) { Text(stringResource(R.string.mode_global)) }
                SegmentedButton(
                    selected = snapshot.tunnelMode == MobileTunnelMode.RULE,
                    onClick = { scope.launch { repository.updateSettings(tunnelMode = MobileTunnelMode.RULE) } },
                    shape = SegmentedButtonDefaults.itemShape(1, 2),
                ) { Text(stringResource(R.string.mode_rule)) }
            }

            HorizontalDivider()
            SwitchRow(
                title = stringResource(R.string.setting_tls_verify),
                subtitle = stringResource(R.string.setting_tls_verify_desc),
                checked = snapshot.tlsVerify,
                onCheckedChange = { scope.launch { repository.updateSettings(tlsVerify = it) } },
            )
            SwitchRow(
                title = stringResource(R.string.setting_auto_reconnect),
                subtitle = stringResource(R.string.setting_auto_reconnect_desc),
                checked = snapshot.autoReconnect,
                onCheckedChange = { scope.launch { repository.updateSettings(autoReconnect = it) } },
            )
            SwitchRow(
                title = stringResource(R.string.setting_mtu_opt),
                subtitle = "1380 MTU",
                checked = snapshot.mtuOptimize,
                onCheckedChange = { scope.launch { repository.updateSettings(mtuOptimize = it) } },
            )
        }
    }
}

@Composable
private fun AboutTab(snapshot: MobileSnapshot, repository: StannumRepository) {
    val scope = rememberCoroutineScope()
    var exportStatus by remember { mutableStateOf<String?>(null) }

    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            KeyValueRow(stringResource(R.string.label_version), snapshot.appVersion)
            HorizontalDivider()
            KeyValueRow(stringResource(R.string.label_build_hash), snapshot.buildHash.take(12))
            HorizontalDivider()
            KeyValueRow(stringResource(R.string.label_device_id), snapshot.machineId)
        }
    }
    OutlinedButton(
        onClick = {
            scope.launch {
                exportStatus = repository.exportLogs().fold(
                    onSuccess = { path -> path },
                    onFailure = { err -> err.message ?: "export failed" },
                )
            }
        },
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(stringResource(R.string.action_export_logs))
    }
    if (exportStatus != null) {
        Text(
            text = exportStatus!!,
            style = MaterialTheme.typography.bodySmall,
            fontFamily = FontFamily.Monospace,
        )
    }
}

@Composable
private fun KeyValueRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(value, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun MetricCol(symbol: String, rate: String, total: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(symbol, style = MaterialTheme.typography.titleMedium)
        Text(rate, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold)
        Text(total, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun SwitchRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, fontWeight = FontWeight.Medium)
            Text(
                subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

private fun formatRate(kbps: Double): String =
    if (kbps >= 1024.0) "%.2f MB/s".format(kbps / 1024.0) else "%.1f KB/s".format(kbps)

private fun formatBytes(bytes: ULong): String {
    val v = bytes.toDouble()
    return when {
        v >= 1024 * 1024 * 1024 -> "%.2f GB".format(v / (1024 * 1024 * 1024))
        v >= 1024 * 1024 -> "%.1f MB".format(v / (1024 * 1024))
        else -> "%.0f KB".format(v / 1024)
    }
}

private fun formatSignedBytes(bytes: Long): String {
    val sign = if (bytes < 0) "-" else ""
    val v = kotlin.math.abs(bytes.toDouble())
    return when {
        v >= 1024.0 * 1024 * 1024 * 1024 * 1024 -> "$sign%.2f PB".format(v / (1024.0 * 1024 * 1024 * 1024 * 1024))
        v >= 1024.0 * 1024 * 1024 * 1024 -> "$sign%.2f TB".format(v / (1024.0 * 1024 * 1024 * 1024))
        v >= 1024.0 * 1024 * 1024 -> "$sign%.2f GB".format(v / (1024.0 * 1024 * 1024))
        v >= 1024.0 * 1024 -> "$sign%.1f MB".format(v / (1024.0 * 1024))
        else -> "$sign%.0f KB".format(v / 1024.0)
    }
}

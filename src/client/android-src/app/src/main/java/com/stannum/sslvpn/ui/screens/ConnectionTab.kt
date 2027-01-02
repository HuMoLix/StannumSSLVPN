package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AllInclusive
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
import com.stannum.sslvpn.ui.components.SoftDangerButton
import com.stannum.sslvpn.ui.components.StatusPill
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileProxyMode
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode

private const val INFINITE_TRAFFIC_THRESHOLD = 1000L * 1024L * 1024L * 1024L * 1024L

@Composable
fun ConnectionTab(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    repository: StannumRepository,
    onConnect: () -> Unit,
    onDisconnect: () -> Unit,
    onOpenSplitRules: () -> Unit,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    val haptics = LocalHapticFeedback.current
    val clipboard = LocalClipboardManager.current
    val copiedToast = stringResource(R.string.toast_copied)

    val online = snapshot.status == MobileConnectionStatus.ONLINE
    val connecting = snapshot.status == MobileConnectionStatus.CONNECTING || (stage.stage.isNotBlank() && stage.stage != "connected")
    val stageConnected = stage.stage == "connected"
    val stepIndex = when (stage.stage) {
        "checking_adapter" -> 1
        "fetching_config" -> 2
        "building_tunnel" -> 3
        "configuring_adapter" -> 4
        "connected" -> 5
        else -> 0
    }

    val statusDotColor = when {
        stageConnected || online -> c.successDot
        connecting -> c.brand
        else -> c.textDisabled
    }
    val statusText = when {
        stage.message.isNotBlank() -> stage.message
        online -> "${snapshot.rttMs ?: 0}ms · ${"%.1f".format(snapshot.packetLossPct ?: 0.0)}%"
        connecting -> stringResource(R.string.status_connecting)
        else -> stringResource(R.string.status_offline)
    }

    val infiniteTransition = rememberInfiniteTransition(label = "haloPulse")
    val haloScale by infiniteTransition.animateFloat(
        initialValue = 1f,
        targetValue = 1.18f,
        animationSpec = infiniteRepeatable(
            animation = tween(1400, easing = MotionTokens.EaseInOutStrong),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "haloScale",
    )

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        // Header Row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.conn_title),
                color = c.textPrimary,
                fontSize = 22.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.44).sp,
            )
            StatusPill(text = statusText, dotColor = statusDotColor)
        }

        // Hero Card
        InsetGroupedCard {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    val showHalo = (online || connecting) && !reduced
                    if (showHalo) {
                        Box(
                            modifier = Modifier
                                .size(76.dp)
                                .graphicsLayer {
                                    scaleX = haloScale
                                    scaleY = haloScale
                                    alpha = 0.25f
                                }
                                .clip(CircleShape)
                                .background(statusDotColor),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(68.dp)
                            .clip(CircleShape)
                            .background(statusDotColor.copy(alpha = 0.14f))
                            .border(1.dp, statusDotColor.copy(alpha = 0.35f), CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.PowerSettingsNew,
                            contentDescription = null,
                            tint = statusDotColor,
                            modifier = Modifier.size(32.dp),
                        )
                    }
                }

                Text(
                    text = when {
                        stage.message.isNotBlank() -> stage.message
                        online -> stringResource(R.string.status_online)
                        connecting -> stringResource(R.string.status_connecting)
                        else -> stringResource(R.string.status_offline)
                    },
                    color = c.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                )

                if (stepIndex > 0) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        TabularMonoText(
                            text = stringResource(R.string.conn_stage_step, stepIndex, 5),
                            color = c.textTertiary,
                            style = TextStyle(fontSize = 12.sp),
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            for (i in 1..5) {
                                Box(
                                    modifier = Modifier
                                        .height(4.dp)
                                        .size(width = 24.dp, height = 4.dp)
                                        .clip(CircleShape)
                                        .background(if (i <= stepIndex) statusDotColor else c.subtle),
                                )
                            }
                        }
                    }
                } else if (online) {
                    TabularMonoText(
                        text = formatDuration(snapshot.uptimeSec),
                        color = c.textSecondary,
                        style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                    )
                }

                Spacer(Modifier.height(2.dp))
                if (online || connecting) {
                    SoftDangerButton(
                        text = stringResource(R.string.action_disconnect),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onDisconnect()
                        },
                    )
                } else {
                    PrimaryActionButton(
                        text = stringResource(R.string.action_connect),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onConnect()
                        },
                    )
                }
            }
        }

        // Info Inset Card (with one-tap copy + Split Rules trigger)
        InsetGroupedCard {
            CopyableRow(
                label = stringResource(R.string.label_server),
                value = snapshot.serverAddress.ifBlank { "—" },
                canCopy = snapshot.serverAddress.isNotBlank(),
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.serverAddress))
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            CopyableRow(
                label = stringResource(R.string.label_vip),
                value = if (online && snapshot.virtualIp.isNotBlank()) snapshot.virtualIp else "—",
                canCopy = online && snapshot.virtualIp.isNotBlank(),
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.virtualIp))
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            CopyableRow(
                label = "DNS",
                value = if (online && snapshot.dnsServer.isNotBlank()) snapshot.dnsServer else "—",
                canCopy = online && snapshot.dnsServer.isNotBlank(),
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.dnsServer))
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            SimpleMonoRow(
                label = stringResource(R.string.label_engine),
                value = if (snapshot.engine == MobileTunnelEngine.WG) "WG" else "STP",
            )
            InsetDivider()
            SimpleMonoRow(
                label = stringResource(R.string.label_protocol),
                value = snapshot.protocol.ifBlank { "—" },
            )
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = snapshot.tunnelMode == MobileTunnelMode.RULE) { onOpenSplitRules() }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.label_tunnel_mode), color = c.textSecondary, fontSize = 13.5.sp)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = if (snapshot.tunnelMode == MobileTunnelMode.RULE) {
                            stringResource(R.string.mode_rule)
                        } else {
                            stringResource(R.string.mode_global)
                        },
                        color = c.textPrimary,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    if (snapshot.tunnelMode == MobileTunnelMode.RULE) {
                        val enabledCount = snapshot.splitRules.count { it.enabled }
                        val defaultLbl = if (snapshot.splitDefaultAction == MobileProxyMode.PROXY) "Proxy" else "Direct"
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .background(c.subtle)
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                        ) {
                            TabularMonoText(
                                text = "$enabledCount · $defaultLbl",
                                color = c.textSecondary,
                                style = TextStyle(fontSize = 12.sp),
                            )
                        }
                        Icon(
                            imageVector = Icons.Rounded.ChevronRight,
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }

        // 3-Part Telemetry Card (Speed / Session Total / Remaining Quota)
        InsetGroupedCard {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 14.dp, horizontal = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TelemetryColumn(
                    title = stringResource(R.string.conn_telemetry_rate),
                    upText = formatRate(if (online) snapshot.upKbps else 0.0),
                    downText = formatRate(if (online) snapshot.downKbps else 0.0),
                    modifier = Modifier.weight(1f),
                )
                VerticalDivider(modifier = Modifier.height(52.dp), thickness = 0.5.dp, color = c.rowDivider)
                TelemetryColumn(
                    title = stringResource(R.string.conn_telemetry_total),
                    upText = formatBytes(if (online) snapshot.upBytes else 0uL),
                    downText = formatBytes(if (online) snapshot.downBytes else 0uL),
                    modifier = Modifier.weight(1f),
                )
                VerticalDivider(modifier = Modifier.height(52.dp), thickness = 0.5.dp, color = c.rowDivider)
                Column(
                    modifier = Modifier.weight(0.95f),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = stringResource(R.string.label_quota),
                        color = c.textTertiary,
                        fontSize = 12.sp,
                        maxLines = 1,
                    )
                    if (snapshot.unlimitedTraffic || snapshot.remainingBytes > INFINITE_TRAFFIC_THRESHOLD) {
                        Icon(
                            imageVector = Icons.Rounded.AllInclusive,
                            contentDescription = stringResource(R.string.common_unlimited),
                            tint = c.brand,
                            modifier = Modifier.size(22.dp),
                        )
                    } else {
                        val color = when {
                            snapshot.remainingBytes <= 0 -> c.danger
                            snapshot.remainingBytes < 1024L * 1024L * 1024L -> c.warning
                            else -> c.textPrimary
                        }
                        TabularMonoText(
                            text = formatSignedBytes(snapshot.remainingBytes),
                            color = color,
                            style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.SemiBold),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun TelemetryColumn(
    title: String,
    upText: String,
    downText: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    Column(
        modifier = modifier.padding(horizontal = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(title, color = c.textTertiary, fontSize = 12.sp, maxLines = 1)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            Icon(Icons.Rounded.ArrowUpward, contentDescription = null, tint = c.brand, modifier = Modifier.size(12.dp))
            TabularMonoText(upText, color = c.textPrimary, style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium))
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            Icon(Icons.Rounded.ArrowDownward, contentDescription = null, tint = c.success, modifier = Modifier.size(12.dp))
            TabularMonoText(downText, color = c.textPrimary, style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium))
        }
    }
}

@Composable
private fun CopyableRow(
    label: String,
    value: String,
    canCopy: Boolean,
    onCopy: () -> Unit,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = if (canCopy) 6.dp else 16.dp, top = 8.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.5.sp)
        Row(verticalAlignment = Alignment.CenterVertically) {
            TabularMonoText(
                text = value,
                color = if (canCopy) c.textPrimary else c.textTertiary,
                style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
            )
            if (canCopy) {
                IconButton(onClick = onCopy, modifier = Modifier.size(32.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.ContentCopy,
                        contentDescription = stringResource(R.string.common_copy),
                        tint = c.textTertiary,
                        modifier = Modifier.size(15.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun SimpleMonoRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.5.sp)
        TabularMonoText(
            text = value,
            color = c.textPrimary,
            style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
        )
    }
}

internal fun formatDuration(uptimeSec: ULong): String {
    val sec = uptimeSec.toLong().coerceAtLeast(0L)
    val h = sec / 3600
    val m = (sec % 3600) / 60
    val s = sec % 60
    return "%02d:%02d:%02d".format(h, m, s)
}

internal fun formatRate(kbps: Double): String =
    if (kbps >= 1024.0) "%.2f MB/s".format(kbps / 1024.0) else "%.1f KB/s".format(kbps)

internal fun formatBytes(bytes: ULong): String {
    val v = bytes.toDouble()
    return when {
        v >= 1024 * 1024 * 1024 -> "%.2f GB".format(v / (1024 * 1024 * 1024))
        v >= 1024 * 1024 -> "%.1f MB".format(v / (1024 * 1024))
        else -> "%.0f KB".format(v / 1024)
    }
}

internal fun formatSignedBytes(bytes: Long): String {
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

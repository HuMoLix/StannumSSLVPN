package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.rounded.AllInclusive
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopDangerSoftButton
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumMetaPill
import com.stannum.sslvpn.ui.components.StannumTagMuted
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

    val stagedConnecting = stage.stage.isNotBlank()
    val stageConnected = stage.stage == "connected"
    val online = snapshot.status == MobileConnectionStatus.ONLINE
    val connecting = snapshot.status == MobileConnectionStatus.CONNECTING
    val disconnecting = snapshot.status == MobileConnectionStatus.DISCONNECTING
    val stepIndex = when (stage.stage) {
        "checking_adapter" -> 1
        "fetching_config" -> 2
        "building_tunnel" -> 3
        "configuring_adapter" -> 4
        "connected" -> 5
        else -> 0
    }

    val isOnlineVisual = (stagedConnecting && stageConnected) || (!stagedConnecting && online)
    val isConnectingVisual = (stagedConnecting && !stageConnected) || (!stagedConnecting && connecting)

    val indicatorBg = when {
        isOnlineVisual -> c.successBg
        isConnectingVisual -> c.infoBg
        disconnecting -> c.warningBg
        else -> c.subtle
    }
    val indicatorDot = when {
        isOnlineVisual -> c.successDot
        isConnectingVisual -> c.brand
        disconnecting -> c.warning
        else -> c.textDisabled
    }
    val indicatorHalo = when {
        isOnlineVisual -> c.successHalo
        isConnectingVisual -> c.connectingHalo
        disconnecting -> c.warningBg
        else -> Color.Transparent
    }

    val pillText = when {
        stagedConnecting -> stage.message
        online -> stringResource(
            R.string.conn_pill_online,
            snapshot.rttMs?.toInt() ?: 0,
            "%.1f".format(snapshot.packetLossPct ?: 0.0),
        )
        connecting -> stringResource(R.string.status_connecting)
        else -> stringResource(R.string.status_offline)
    }

    val heroTitle = when {
        stagedConnecting -> stage.message
        online -> stringResource(R.string.conn_hero_online)
        connecting -> stringResource(R.string.conn_hero_connecting)
        else -> stringResource(R.string.conn_hero_offline)
    }

    val infiniteTransition = rememberInfiniteTransition(label = "heroHaloPulse")
    val haloScale by infiniteTransition.animateFloat(
        initialValue = 1f,
        targetValue = 1.32f,
        animationSpec = infiniteRepeatable(
            animation = tween(1400, easing = MotionTokens.EaseInOutStrong),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "heroHaloScale",
    )

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        // .sn-pane-header
        Row(
            modifier = Modifier.fillMaxWidth().padding(bottom = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.conn_title),
                color = c.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.4).sp,
            )
            StannumMetaPill(
                text = pillText,
                dotColor = indicatorDot,
                modifier = Modifier.padding(start = 8.dp),
            )
        }

        // Horizontal Desktop .conn-hero Card
        StannumCard {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    modifier = Modifier.weight(1f).padding(end = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    // 38dp circular .hero-indicator with soft bg + 11dp dot + halo ring
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .background(indicatorBg),
                        contentAlignment = Alignment.Center,
                    ) {
                        if ((isOnlineVisual || isConnectingVisual) && !reduced) {
                            Box(
                                modifier = Modifier
                                    .size(19.dp)
                                    .graphicsLayer {
                                        scaleX = haloScale
                                        scaleY = haloScale
                                    }
                                    .clip(CircleShape)
                                    .background(indicatorHalo),
                            )
                        } else if (indicatorHalo != Color.Transparent) {
                            Box(
                                modifier = Modifier
                                    .size(19.dp)
                                    .clip(CircleShape)
                                    .background(indicatorHalo),
                            )
                        }
                        Box(
                            modifier = Modifier
                                .size(11.dp)
                                .clip(CircleShape)
                                .background(indicatorDot),
                        )
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = heroTitle,
                            color = c.textPrimary,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (stepIndex > 0) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                TabularMonoText(
                                    text = stringResource(R.string.conn_stage_step, stepIndex, 5),
                                    color = c.textSecondary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                                    for (i in 1..5) {
                                        Box(
                                            modifier = Modifier
                                                .size(width = 12.dp, height = 3.dp)
                                                .clip(CircleShape)
                                                .background(if (i <= stepIndex) indicatorDot else c.subtle),
                                        )
                                    }
                                }
                            }
                        } else if (online) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = stringResource(R.string.conn_sub_online),
                                    color = c.textSecondary,
                                    fontSize = 12.5.sp,
                                )
                                TabularMonoText(
                                    text = formatDuration(snapshot.uptimeSec),
                                    color = c.textSecondary,
                                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                                )
                            }
                        } else if (connecting) {
                            Text(
                                text = stringResource(R.string.conn_sub_connecting),
                                color = c.textSecondary,
                                fontSize = 12.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        } else {
                            Text(
                                text = stringResource(R.string.conn_sub_offline),
                                color = c.textSecondary,
                                fontSize = 12.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                when {
                    stagedConnecting -> DesktopPrimaryButton(
                        text = if (stageConnected) stringResource(R.string.status_online)
                        else stringResource(R.string.status_connecting),
                        enabled = false,
                        loading = !stageConnected,
                        onClick = {},
                    )
                    online || connecting || disconnecting -> DesktopDangerSoftButton(
                        text = stringResource(R.string.action_disconnect),
                        enabled = !disconnecting,
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onDisconnect()
                        },
                    )
                    else -> DesktopPrimaryButton(
                        text = stringResource(R.string.action_connect),
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onConnect()
                        },
                    )
                }
            }
        }

        // Desktop .conn-info-card (44dp rows)
        StannumCard {
            val unassigned = stringResource(R.string.conn_unassigned)
            InfoKvCopyRow(
                label = stringResource(R.string.label_server),
                value = snapshot.serverAddress.ifBlank { "—" },
                muted = snapshot.serverAddress.isBlank(),
                canCopy = snapshot.serverAddress.isNotBlank(),
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.serverAddress))
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            val vipOnline = online && snapshot.virtualIp.isNotBlank()
            InfoKvCopyRow(
                label = stringResource(R.string.label_vip),
                value = if (vipOnline) snapshot.virtualIp else unassigned,
                muted = !vipOnline,
                canCopy = vipOnline,
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.virtualIp))
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            val dnsOnline = online && snapshot.dnsServer.isNotBlank()
            InfoKvCopyRow(
                label = "DNS",
                value = if (dnsOnline) snapshot.dnsServer else unassigned,
                muted = !dnsOnline,
                canCopy = dnsOnline,
                onCopy = {
                    clipboard.setText(AnnotatedString(snapshot.dnsServer))
                    repository.showToast(copiedToast, ToastTone.SUCCESS)
                },
            )
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .padding(horizontal = 18.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.label_engine),
                    color = c.textSecondary,
                    fontSize = 13.sp,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    TabularMonoText(
                        text = if (snapshot.engine == MobileTunnelEngine.WG) "WG" else "STP",
                        color = c.textPrimary,
                        style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                    )
                    if (online && snapshot.protocol.isNotBlank()) {
                        StannumTagMuted(snapshot.protocol)
                    }
                }
            }
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .clickable(enabled = snapshot.tunnelMode == MobileTunnelMode.RULE) {
                        onOpenSplitRules()
                    }
                    .padding(horizontal = 18.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.label_tunnel_mode),
                    color = c.textSecondary,
                    fontSize = 13.sp,
                )
                if (snapshot.tunnelMode == MobileTunnelMode.RULE) {
                    val enabledCount = snapshot.splitRules.count { it.enabled }
                    val defaultAction = when (snapshot.splitDefaultAction) {
                        MobileProxyMode.PROXY -> "Proxy"
                        MobileProxyMode.BLOCK -> "Block"
                        else -> "Direct"
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        Text(
                            text = stringResource(R.string.mode_rule),
                            color = c.textPrimary,
                            fontSize = 13.5.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        StannumTagMuted(stringResource(R.string.conn_route_summary, enabledCount, defaultAction))
                        Icon(
                            imageVector = Icons.Outlined.ChevronRight,
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                } else {
                    Text(
                        text = stringResource(R.string.mode_global),
                        color = c.textPrimary,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }
        }

        // Desktop .conn-telemetry Card (arrow badges + responsive 3-col / 2+1 grid)
        val upRate = formatRateParts(if (online) snapshot.upKbps else 0.0)
        val downRate = formatRateParts(if (online) snapshot.downKbps else 0.0)
        val upTotal = formatTotalParts(if (online) snapshot.upBytes else 0uL)
        val downTotal = formatTotalParts(if (online) snapshot.downBytes else 0uL)
        val isInfTraffic = snapshot.unlimitedTraffic || snapshot.remainingBytes > INFINITE_TRAFFIC_THRESHOLD
        val remainColor = when {
            snapshot.remainingBytes <= 0 -> c.danger
            snapshot.remainingBytes < 1024L * 1024L * 1024L -> c.warning
            else -> c.textPrimary
        }

        StannumCard {
            BoxWithConstraints(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 16.dp),
            ) {
                if (maxWidth >= 500.dp) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        TelemetryBlock(
                            title = stringResource(R.string.conn_telemetry_rate),
                            upParts = upRate,
                            downParts = downRate,
                            modifier = Modifier.weight(1f),
                        )
                        VerticalDivider(
                            modifier = Modifier.height(64.dp).padding(horizontal = 14.dp),
                            thickness = 1.dp,
                            color = c.rowDivider,
                        )
                        TelemetryBlock(
                            title = stringResource(R.string.conn_telemetry_total),
                            upParts = upTotal,
                            downParts = downTotal,
                            modifier = Modifier.weight(1f),
                        )
                        VerticalDivider(
                            modifier = Modifier.height(64.dp).padding(horizontal = 14.dp),
                            thickness = 1.dp,
                            color = c.rowDivider,
                        )
                        Column(
                            modifier = Modifier.weight(0.85f),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = stringResource(R.string.label_quota),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            RemainingQuotaValue(isInfTraffic, snapshot.remainingBytes, remainColor)
                        }
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            TelemetryBlock(
                                title = stringResource(R.string.conn_telemetry_rate),
                                upParts = upRate,
                                downParts = downRate,
                                modifier = Modifier.weight(1f),
                            )
                            VerticalDivider(
                                modifier = Modifier.height(60.dp).padding(horizontal = 12.dp),
                                thickness = 1.dp,
                                color = c.rowDivider,
                            )
                            TelemetryBlock(
                                title = stringResource(R.string.conn_telemetry_total),
                                upParts = upTotal,
                                downParts = downTotal,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        HorizontalDivider(thickness = 1.dp, color = c.rowDivider)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = stringResource(R.string.label_quota),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            RemainingQuotaValue(isInfTraffic, snapshot.remainingBytes, remainColor)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RemainingQuotaValue(
    isInfinite: Boolean,
    remainingBytes: Long,
    color: Color,
) {
    val c = LocalStannumColors.current
    if (isInfinite) {
        Icon(
            imageVector = Icons.Rounded.AllInclusive,
            contentDescription = stringResource(R.string.common_unlimited),
            tint = c.textPrimary,
            modifier = Modifier.size(25.dp),
        )
    } else {
        val parts = formatSignedParts(remainingBytes)
        Row(verticalAlignment = Alignment.Bottom) {
            TabularMonoText(
                text = parts.first,
                color = color,
                style = TextStyle(fontSize = 17.sp, fontWeight = FontWeight.SemiBold),
            )
            Spacer(Modifier.width(4.dp))
            Text(
                text = parts.second,
                color = c.textTertiary,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.padding(bottom = 1.dp),
            )
        }
    }
}

@Composable
private fun TelemetryBlock(
    title: String,
    upParts: Pair<String, String>,
    downParts: Pair<String, String>,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = title,
            color = c.textTertiary,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
        )
        MetricDirRow(
            isUp = true,
            label = stringResource(R.string.conn_up),
            num = upParts.first,
            unit = upParts.second,
        )
        MetricDirRow(
            isUp = false,
            label = stringResource(R.string.conn_down),
            num = downParts.first,
            unit = downParts.second,
        )
    }
}

@Composable
private fun MetricDirRow(
    isUp: Boolean,
    label: String,
    num: String,
    unit: String,
) {
    val c = LocalStannumColors.current
    val badgeBg = if (isUp) c.brandSoft else c.successBg
    val badgeFg = if (isUp) c.brand else c.success
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(17.dp)
                    .clip(RoundedCornerShape(5.dp))
                    .background(badgeBg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (isUp) Icons.Rounded.ArrowUpward else Icons.Rounded.ArrowDownward,
                    contentDescription = null,
                    tint = badgeFg,
                    modifier = Modifier.size(11.dp),
                )
            }
            Text(text = label, color = c.textSecondary, fontSize = 12.sp)
        }
        Row(verticalAlignment = Alignment.Bottom) {
            TabularMonoText(
                text = num,
                color = c.textPrimary,
                style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
            )
            Spacer(Modifier.width(3.dp))
            Text(
                text = unit,
                color = c.textTertiary,
                fontSize = 10.5.sp,
                modifier = Modifier.padding(bottom = 0.5.dp),
            )
        }
    }
}

@Composable
private fun InfoKvCopyRow(
    label: String,
    value: String,
    muted: Boolean,
    canCopy: Boolean,
    onCopy: () -> Unit,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(44.dp)
            .padding(start = 18.dp, end = if (canCopy) 10.dp else 18.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, color = c.textSecondary, fontSize = 13.sp)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            TabularMonoText(
                text = value,
                color = if (muted) c.textTertiary else c.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
            )
            if (canCopy) {
                DesktopIconButton(
                    icon = Icons.Outlined.ContentCopy,
                    contentDescription = stringResource(R.string.common_copy),
                    size = 26.dp,
                    iconSize = 14.dp,
                    onClick = onCopy,
                )
            }
        }
    }
}

internal fun formatDuration(uptimeSec: ULong): String {
    val sec = uptimeSec.toLong().coerceAtLeast(0L)
    val h = sec / 3600
    val m = (sec % 3600) / 60
    val s = sec % 60
    return "%02d:%02d:%02d".format(h, m, s)
}

internal fun formatRateParts(kbps: Double): Pair<String, String> =
    if (kbps >= 1024.0) "%.2f".format(kbps / 1024.0) to "MB/s"
    else "%.1f".format(kbps) to "KB/s"

internal fun formatTotalParts(bytes: ULong): Pair<String, String> {
    val v = bytes.toDouble()
    return when {
        v >= 1024.0 * 1024 * 1024 -> "%.2f".format(v / (1024.0 * 1024 * 1024)) to "GB"
        v >= 1024.0 * 1024 -> "%.2f".format(v / (1024.0 * 1024)) to "MB"
        else -> "%.1f".format(v / 1024.0) to "KB"
    }
}

internal fun formatSignedParts(bytes: Long): Pair<String, String> {
    val sign = if (bytes < 0) "-" else ""
    val v = kotlin.math.abs(bytes.toDouble())
    return when {
        v >= 1024.0 * 1024 * 1024 * 1024 * 1024 -> "$sign%.2f".format(v / (1024.0 * 1024 * 1024 * 1024 * 1024)) to "PB"
        v >= 1024.0 * 1024 * 1024 * 1024 -> "$sign%.2f".format(v / (1024.0 * 1024 * 1024 * 1024)) to "TB"
        v >= 1024.0 * 1024 * 1024 -> "$sign%.2f".format(v / (1024.0 * 1024 * 1024)) to "GB"
        v >= 1024.0 * 1024 -> "$sign%.2f".format(v / (1024.0 * 1024)) to "MB"
        else -> "$sign%.1f".format(v / 1024.0) to "KB"
    }
}

internal fun formatSignedBytes(bytes: Long): String {
    val p = formatSignedParts(bytes)
    return "${p.first} ${p.second}"
}

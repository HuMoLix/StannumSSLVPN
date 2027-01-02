package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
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
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumMetaPill
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import uniffi.stannum_android_ffi.MobileConnectionStatus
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

    val infiniteTransition = rememberInfiniteTransition(label = "orbHaloPulse")
    val haloScale by infiniteTransition.animateFloat(
        initialValue = 1f,
        targetValue = 1.12f,
        animationSpec = infiniteRepeatable(
            animation = tween(1600, easing = MotionTokens.EaseInOutStrong),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "orbHaloScale",
    )

    val orbInteraction = remember { MutableInteractionSource() }
    val orbPressed by orbInteraction.collectIsPressedAsState()
    val orbScale by animateFloatAsState(
        targetValue = if (orbPressed && !reduced && !stagedConnecting && !disconnecting) 0.95f else 1f,
        animationSpec = tween(if (reduced) 0 else MotionTokens.PRESS_MS, easing = MotionTokens.EaseOutStrong),
        label = "orbPressScale",
    )

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // ===== Google One VPN Inspired Centered Big Circular Connect Orb =====
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 6.dp, bottom = 4.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Box(
                modifier = Modifier.size(164.dp),
                contentAlignment = Alignment.Center,
            ) {
                // Soft breathing halo when online
                if (isOnlineVisual) {
                    Box(
                        modifier = Modifier
                            .size(154.dp)
                            .graphicsLayer {
                                if (!reduced) {
                                    scaleX = haloScale
                                    scaleY = haloScale
                                }
                            }
                            .clip(CircleShape)
                            .background(c.successHalo),
                    )
                    Box(
                        modifier = Modifier
                            .size(138.dp)
                            .clip(CircleShape)
                            .background(c.successBg),
                    )
                }

                // Sweeping progress ring during staged connect / reconnect
                if (isConnectingVisual) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(140.dp),
                        color = c.brand,
                        trackColor = c.brandSoft,
                        strokeWidth = 3.dp,
                    )
                }

                // Main 124dp Tactile Circular Orb
                val orbBgBrush = when {
                    isOnlineVisual && c.isDark -> Brush.verticalGradient(
                        listOf(Color(0xFF28B94E), Color(0xFF30D158)),
                    )
                    isOnlineVisual -> Brush.verticalGradient(
                        listOf(Color(0xFF16A34A), Color(0xFF22C55E)),
                    )
                    isConnectingVisual -> Brush.verticalGradient(listOf(c.infoBg, c.infoBg))
                    else -> Brush.verticalGradient(listOf(c.surface, c.surface))
                }
                val orbBorder = when {
                    isOnlineVisual -> Color.Transparent
                    isConnectingVisual -> c.brand.copy(alpha = 0.35f)
                    else -> c.borderDefault
                }
                val iconTint = when {
                    isOnlineVisual -> Color.White
                    isConnectingVisual -> c.brand
                    else -> c.brand
                }
                val labelColor = when {
                    isOnlineVisual -> Color.White
                    isConnectingVisual -> c.brand
                    else -> c.textPrimary
                }
                val labelText = when {
                    stepIndex > 0 -> "$stepIndex / 5"
                    isOnlineVisual -> stringResource(R.string.status_online)
                    isConnectingVisual -> stringResource(R.string.status_connecting)
                    disconnecting -> stringResource(R.string.status_offline)
                    else -> stringResource(R.string.action_connect)
                }

                Box(
                    modifier = Modifier
                        .size(124.dp)
                        .graphicsLayer {
                            scaleX = orbScale
                            scaleY = orbScale
                        }
                        .shadow(
                            elevation = when {
                                isOnlineVisual -> if (c.isDark) 12.dp else 10.dp
                                isConnectingVisual -> 0.dp
                                else -> if (c.isDark) 0.dp else 6.dp
                            },
                            shape = CircleShape,
                            ambientColor = if (isOnlineVisual) c.successDot.copy(alpha = 0.38f) else Color(0x1C0F172A),
                            spotColor = if (isOnlineVisual) c.successDot.copy(alpha = 0.36f) else Color(0x180F172A),
                        )
                        .clip(CircleShape)
                        .background(orbBgBrush)
                        .then(
                            if (orbBorder != Color.Transparent) Modifier.border(1.5.dp, orbBorder, CircleShape)
                            else Modifier,
                        )
                        .clickable(
                            enabled = !stagedConnecting && !disconnecting,
                            interactionSource = orbInteraction,
                            indication = null,
                        ) {
                            if (online || connecting) {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                onDisconnect()
                            } else {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                onConnect()
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.PowerSettingsNew,
                            contentDescription = labelText,
                            tint = iconTint,
                            modifier = Modifier.size(38.dp),
                        )
                        if (stepIndex > 0) {
                            TabularMonoText(
                                text = labelText,
                                color = labelColor,
                                style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold),
                            )
                        } else {
                            Text(
                                text = labelText,
                                color = labelColor,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }

            // Minimal Centered Status Caption (zero filler text)
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                when {
                    stagedConnecting -> {
                        Text(
                            text = stage.message,
                            color = c.brand,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            for (i in 1..5) {
                                Box(
                                    modifier = Modifier
                                        .size(width = 22.dp, height = 4.dp)
                                        .clip(CircleShape)
                                        .background(if (i <= stepIndex) c.brand else c.subtle),
                                )
                            }
                        }
                    }
                    online -> {
                        Text(
                            text = stringResource(R.string.conn_hero_online),
                            color = c.textPrimary,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            TabularMonoText(
                                text = formatDuration(snapshot.uptimeSec),
                                color = c.textSecondary,
                                style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                            )
                            StannumMetaPill(
                                text = stringResource(
                                    R.string.conn_pill_online,
                                    snapshot.rttMs?.toInt() ?: 0,
                                    "%.1f".format(snapshot.packetLossPct ?: 0.0),
                                ),
                                dotColor = c.successDot,
                            )
                        }
                    }
                    connecting -> {
                        Text(
                            text = stringResource(R.string.conn_hero_connecting),
                            color = c.brand,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    else -> {
                        Text(
                            text = stringResource(R.string.conn_hero_offline),
                            color = c.textPrimary,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        if (snapshot.serverAddress.isNotBlank()) {
                            TabularMonoText(
                                text = snapshot.serverAddress,
                                color = c.textTertiary,
                                style = TextStyle(fontSize = 12.5.sp),
                            )
                        }
                    }
                }
            }
        }

        // ===== Telemetry Bento Card =====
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

        StannumCard(cornerRadius = 20.dp) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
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
                        modifier = Modifier.height(60.dp).padding(horizontal = 14.dp),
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
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    RemainingQuotaValue(isInfTraffic, snapshot.remainingBytes, remainColor)
                }
            }
        }

        // ===== Clean 5-Row Details Card (ZERO redundant tags like "QUIC · h3" or "3 条规则 · Direct") =====
        StannumCard(cornerRadius = 20.dp) {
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
                    .height(48.dp)
                    .padding(horizontal = 18.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.label_engine),
                    color = c.textSecondary,
                    fontSize = 13.5.sp,
                )
                TabularMonoText(
                    text = if (snapshot.engine == MobileTunnelEngine.WG) "WG" else "STP",
                    color = c.textPrimary,
                    style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                )
            }
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp)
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
                    fontSize = 13.5.sp,
                )
                if (snapshot.tunnelMode == MobileTunnelMode.RULE) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = stringResource(R.string.mode_rule),
                            color = c.textPrimary,
                            fontSize = 13.5.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        Icon(
                            imageVector = Icons.Outlined.ChevronRight,
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(16.dp),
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
        Spacer(Modifier.height(4.dp))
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
            modifier = Modifier.size(24.dp),
        )
    } else {
        val parts = formatSignedParts(remainingBytes)
        Row(verticalAlignment = Alignment.Bottom) {
            TabularMonoText(
                text = parts.first,
                color = color,
                style = TextStyle(fontSize = 18.sp, fontWeight = FontWeight.SemiBold),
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
internal fun TelemetryBlock(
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
            .height(48.dp)
            .padding(start = 18.dp, end = if (canCopy) 10.dp else 18.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, color = c.textSecondary, fontSize = 13.5.sp)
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
                    size = 28.dp,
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

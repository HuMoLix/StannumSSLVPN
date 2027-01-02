package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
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
private val RingEase = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)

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

    // Smooth continuous determinate progress on the outer ring (never resets between steps)
    val targetProgress = when {
        isOnlineVisual -> 1f
        stepIndex == 1 -> 0.20f
        stepIndex == 2 -> 0.40f
        stepIndex == 3 -> 0.62f
        stepIndex == 4 -> 0.84f
        isConnectingVisual -> 0.28f
        else -> 0f
    }
    val animatedProgress by animateFloatAsState(
        targetValue = targetProgress,
        animationSpec = tween(
            durationMillis = if (reduced) 0 else 560,
            easing = RingEase,
        ),
        label = "connectRingProgress",
    )

    // Persistent color morph: brand blue while loading → luminous green when connected
    val ringColor by animateColorAsState(
        targetValue = when {
            isOnlineVisual -> c.successDot
            isConnectingVisual -> c.brand
            else -> Color.Transparent
        },
        animationSpec = tween(
            durationMillis = if (reduced) 0 else 420,
            easing = MotionTokens.EaseOutStrong,
        ),
        label = "connectRingColor",
    )
    val onlineGlowAlpha by animateFloatAsState(
        targetValue = if (isOnlineVisual) 1f else 0f,
        animationSpec = tween(
            durationMillis = if (reduced) 0 else 420,
            easing = MotionTokens.EaseOutStrong,
        ),
        label = "connectRingGlowAlpha",
    )

    // Single unbroken infinite transition for smooth radial breathing when connected
    val infiniteTransition = rememberInfiniteTransition(label = "connectOrbInfinite")
    val breathPhase by infiniteTransition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(2400, easing = MotionTokens.EaseInOutStrong),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "breathPhase",
    )

    val orbInteraction = remember { MutableInteractionSource() }
    val orbPressed by orbInteraction.collectIsPressedAsState()
    val orbScale by animateFloatAsState(
        targetValue = if (orbPressed && !reduced && !stagedConnecting && !disconnecting) 0.95f else 1f,
        animationSpec = tween(if (reduced) 0 else MotionTokens.PRESS_MS, easing = MotionTokens.EaseOutStrong),
        label = "orbPressScale",
    )

    val statusTint by animateColorAsState(
        targetValue = when {
            isOnlineVisual -> c.success
            isConnectingVisual -> c.brand
            else -> c.brand
        },
        animationSpec = tween(if (reduced) 0 else 360, easing = MotionTokens.EaseOutStrong),
        label = "orbContentTint",
    )

    val innerLabel = when {
        isOnlineVisual -> stringResource(R.string.status_online)
        isConnectingVisual -> stringResource(R.string.status_connecting)
        disconnecting -> stringResource(R.string.status_offline)
        else -> stringResource(R.string.action_connect)
    }

    val captionState = when {
        stagedConnecting -> "stage:${stage.message}"
        online -> "online"
        connecting -> "connecting"
        else -> "offline"
    }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // ===== Persistent Continuous Outer-Ring Connect Orb =====
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 2.dp, bottom = 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier.size(168.dp),
                contentAlignment = Alignment.Center,
            ) {
                // Soft diffused radial breathing halo + minimal gradient ring (zero hard concentric borders)
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val phase = if (reduced) 0.5f else breathPhase
                    val strokePx = 2.8.dp.toPx()
                    val ringDiameter = 124.dp.toPx()
                    val topLeft = Offset((size.width - ringDiameter) / 2f, (size.height - ringDiameter) / 2f)
                    val arcSize = Size(ringDiameter, ringDiameter)

                    // 1. Diffused multi-stop radial breathing glow when connected (fades smoothly to transparent)
                    if (onlineGlowAlpha > 0.01f) {
                        val glowColor = if (c.isDark) Color(0xFF34D399) else Color(0xFF10B981)
                        val glowRadius = (66.dp + 15.dp * phase).toPx()
                        drawCircle(
                            brush = Brush.radialGradient(
                                0.00f to glowColor.copy(alpha = (0.34f + 0.14f * phase) * onlineGlowAlpha),
                                0.55f to glowColor.copy(alpha = (0.20f + 0.10f * phase) * onlineGlowAlpha),
                                0.80f to glowColor.copy(alpha = (0.06f + 0.04f * phase) * onlineGlowAlpha),
                                1.00f to Color.Transparent,
                                center = center,
                                radius = glowRadius,
                            ),
                            radius = glowRadius,
                            center = center,
                        )
                    }

                    // 2. Subtle track ring ONLY while actively connecting (no harsh offline border!)
                    if (isConnectingVisual) {
                        drawArc(
                            color = c.brandSoft,
                            startAngle = 0f,
                            sweepAngle = 360f,
                            useCenter = false,
                            topLeft = topLeft,
                            size = arcSize,
                            style = Stroke(width = strokePx, cap = StrokeCap.Round),
                        )
                    }

                    // 3. Single determinate sweep-gradient progress arc (blue → luminous emerald breathing ring)
                    if (animatedProgress > 0.005f) {
                        if (isOnlineVisual) {
                            drawArc(
                                brush = Brush.linearGradient(
                                    colors = if (c.isDark) {
                                        listOf(Color(0xFF34D399), Color(0xFF10B981), Color(0xFF4ADE80))
                                    } else {
                                        listOf(Color(0xFF34D399), Color(0xFF10B981), Color(0xFF22C55E))
                                    },
                                    start = Offset(topLeft.x, topLeft.y),
                                    end = Offset(topLeft.x + ringDiameter, topLeft.y + ringDiameter),
                                ),
                                alpha = (0.68f + 0.28f * phase) * onlineGlowAlpha,
                                startAngle = -90f,
                                sweepAngle = 360f * animatedProgress,
                                useCenter = false,
                                topLeft = topLeft,
                                size = arcSize,
                                style = Stroke(width = strokePx, cap = StrokeCap.Round),
                            )
                        } else {
                            drawArc(
                                brush = Brush.sweepGradient(
                                    0.00f to c.brand.copy(alpha = 0.72f),
                                    0.75f to c.brand,
                                    1.00f to ringColor,
                                    center = center,
                                ),
                                startAngle = -90f,
                                sweepAngle = 360f * animatedProgress,
                                useCenter = false,
                                topLeft = topLeft,
                                size = arcSize,
                                style = Stroke(width = strokePx, cap = StrokeCap.Round),
                            )
                        }
                    }
                }

                // Inner Tactile Circle (borderless gradient surface when connected)
                Box(
                    modifier = Modifier
                        .size(116.dp)
                        .graphicsLayer {
                            scaleX = orbScale
                            scaleY = orbScale
                        }
                        .shadow(
                            elevation = if (c.isDark) 0.dp else if (isOnlineVisual) 10.dp else 5.dp,
                            shape = CircleShape,
                            ambientColor = if (isOnlineVisual) Color(0xFF10B981).copy(alpha = 0.28f) else Color(0x180F172A),
                            spotColor = if (isOnlineVisual) Color(0xFF10B981).copy(alpha = 0.22f) else Color(0x140F172A),
                        )
                        .clip(CircleShape)
                        .background(
                            if (isOnlineVisual) {
                                Brush.verticalGradient(
                                    colors = if (c.isDark) {
                                        listOf(Color(0xFF21352B), Color(0xFF18251E))
                                    } else {
                                        listOf(Color(0xFFFFFFFF), Color(0xFFECFDF5))
                                    },
                                )
                            } else {
                                Brush.verticalGradient(colors = listOf(c.surface, c.surface))
                            },
                        )
                        .then(
                            if (isOnlineVisual) Modifier
                            else Modifier.border(width = 1.dp, color = c.borderSubtle, shape = CircleShape),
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
                            painter = painterResource(R.drawable.ic_sn_power),
                            contentDescription = innerLabel,
                            tint = statusTint,
                            modifier = Modifier.size(32.dp),
                        )
                        Text(
                            text = innerLabel,
                            color = if (isOnlineVisual) c.success else c.textPrimary,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                        )
                    }
                }
            }

            // Clean Status Caption (NO 5 horizontal step bars — progress lives inside the outer ring!)
            AnimatedContent(
                targetState = captionState,
                transitionSpec = {
                    if (reduced) fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                    else fadeIn(tween(MotionTokens.QUICK_MS, easing = MotionTokens.EaseOutStrong)) togetherWith
                        fadeOut(tween(120))
                },
                label = "orbCaptionFade",
            ) { stateKey ->
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    when {
                        stateKey.startsWith("stage:") -> {
                            Text(
                                text = stateKey.removePrefix("stage:"),
                                color = if (stageConnected) c.success else c.brand,
                                fontSize = 15.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        stateKey == "online" -> {
                            Text(
                                text = stringResource(R.string.conn_hero_online),
                                color = c.textPrimary,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                TabularMonoText(
                                    text = formatDuration(snapshot.uptimeSec),
                                    color = c.textSecondary,
                                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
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
                        stateKey == "connecting" -> {
                            Text(
                                text = stringResource(R.string.conn_hero_connecting),
                                color = c.brand,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        else -> {
                            Text(
                                text = stringResource(R.string.conn_hero_offline),
                                color = c.textPrimary,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            if (snapshot.serverAddress.isNotBlank()) {
                                TabularMonoText(
                                    text = snapshot.serverAddress,
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                            }
                        }
                    }
                }
            }
        }

        // ===== Compact Above-the-Fold Telemetry Card (with desktop SVG arrows + full Remaining Traffic) =====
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

        StannumCard(cornerRadius = 18.dp) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 13.dp),
                verticalArrangement = Arrangement.spacedBy(11.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TelemetryBlock(
                        title = stringResource(R.string.conn_telemetry_rate),
                        upParts = upRate,
                        downParts = downRate,
                        modifier = Modifier.weight(1f),
                    )
                    VerticalDivider(
                        modifier = Modifier.fillMaxHeight().padding(horizontal = 10.dp, vertical = 2.dp),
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

        // ===== Compact 5-Row Connection Details Card (Desktop SVG copy/chevron + zero redundant tags) =====
        StannumCard(cornerRadius = 18.dp) {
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
                    .heightIn(min = 44.dp)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.label_engine),
                    color = c.textSecondary,
                    fontSize = 13.sp,
                )
                TabularMonoText(
                    text = if (snapshot.engine == MobileTunnelEngine.WG) "WG" else "STP",
                    color = c.textPrimary,
                    style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
                )
            }
            InsetDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 44.dp)
                    .clickable(enabled = snapshot.tunnelMode == MobileTunnelMode.RULE) {
                        onOpenSplitRules()
                    }
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.label_tunnel_mode),
                    color = c.textSecondary,
                    fontSize = 13.sp,
                )
                if (snapshot.tunnelMode == MobileTunnelMode.RULE) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = stringResource(R.string.mode_rule),
                            color = c.textPrimary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        Icon(
                            painter = painterResource(R.drawable.ic_sn_chevron_right),
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                } else {
                    Text(
                        text = stringResource(R.string.mode_global),
                        color = c.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                    )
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
            painter = painterResource(R.drawable.ic_sn_infinity),
            contentDescription = stringResource(R.string.common_unlimited),
            tint = c.textPrimary,
            modifier = Modifier.size(24.dp),
        )
    } else {
        val parts = formatSignedParts(remainingBytes)
        Text(
            text = buildAnnotatedString {
                withStyle(
                    SpanStyle(
                        color = color,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                        fontFamily = FontFamily.Monospace,
                        fontFeatureSettings = "tnum",
                    ),
                ) {
                    append(parts.first)
                }
                append(" ")
                withStyle(
                    SpanStyle(
                        color = c.textTertiary,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        fontFamily = FontFamily.Default,
                    ),
                ) {
                    append(parts.second)
                }
            },
            maxLines = 1,
            softWrap = false,
            style = TextStyle(platformStyle = PlatformTextStyle(includeFontPadding = false)),
        )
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
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = title,
            color = c.textTertiary,
            fontSize = 11.5.sp,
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
                    painter = painterResource(if (isUp) R.drawable.ic_sn_arrow_up else R.drawable.ic_sn_arrow_down),
                    contentDescription = null,
                    tint = badgeFg,
                    modifier = Modifier.size(11.dp),
                )
            }
            Text(
                text = label,
                color = c.textSecondary,
                fontSize = 12.sp,
                style = TextStyle(platformStyle = PlatformTextStyle(includeFontPadding = false)),
                maxLines = 1,
                softWrap = false,
            )
        }
        Text(
            text = buildAnnotatedString {
                withStyle(
                    SpanStyle(
                        color = c.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                        fontFamily = FontFamily.Monospace,
                        fontFeatureSettings = "tnum",
                    ),
                ) {
                    append(num)
                }
                append(" ")
                withStyle(
                    SpanStyle(
                        color = c.textTertiary,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.Normal,
                        fontFamily = FontFamily.Default,
                    ),
                ) {
                    append(unit)
                }
            },
            maxLines = 1,
            softWrap = false,
            style = TextStyle(platformStyle = PlatformTextStyle(includeFontPadding = false)),
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun InfoKvCopyRow(
    label: String,
    value: String,
    muted: Boolean,
    canCopy: Boolean,
    onCopy: () -> Unit,
) {
    val c = LocalStannumColors.current
    val haptics = LocalHapticFeedback.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .combinedClickable(
                enabled = canCopy,
                onClick = {},
                onLongClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    onCopy()
                },
            )
            .padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, color = c.textSecondary, fontSize = 13.sp)
        TabularMonoText(
            text = value,
            color = if (muted) c.textTertiary else c.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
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

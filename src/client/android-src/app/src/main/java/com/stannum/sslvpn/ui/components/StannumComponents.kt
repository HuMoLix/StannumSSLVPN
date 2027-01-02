package com.stannum.sslvpn.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Diamond
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class ToastTone { SUCCESS, ERROR, INFO }

data class ToastMessage(
    val id: Long = System.nanoTime(),
    val text: String,
    val tone: ToastTone = ToastTone.INFO,
)

fun Modifier.tactilePress(
    interactionSource: MutableInteractionSource,
    enabled: Boolean = true,
): Modifier = composed {
    val reduced = LocalReducedMotion.current
    val pressed by interactionSource.collectIsPressedAsState()
    val targetScale = if (enabled && pressed && !reduced) MotionTokens.PRESS_SCALE else 1f
    val scale by animateFloatAsState(
        targetValue = targetScale,
        animationSpec = tween(
            durationMillis = if (reduced) 0 else MotionTokens.PRESS_MS,
            easing = MotionTokens.EaseOutStrong,
        ),
        label = "tactileScale",
    )
    this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

@Composable
fun InsetGroupedCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalStannumColors.current
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .border(0.5.dp, c.borderSubtle, RoundedCornerShape(14.dp)),
        shape = RoundedCornerShape(14.dp),
        color = c.surface,
        tonalElevation = 0.dp,
        shadowElevation = 0.dp,
    ) {
        Column(content = content)
    }
}

@Composable
fun GroupSectionLabel(
    text: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    Text(
        text = text,
        color = c.textTertiary,
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
        letterSpacing = 0.2.sp,
        modifier = modifier.padding(start = 6.dp, bottom = 6.dp),
    )
}

@Composable
fun InsetDivider(
    hasIconTile: Boolean = false,
) {
    val c = LocalStannumColors.current
    HorizontalDivider(
        modifier = Modifier.padding(start = if (hasIconTile) 56.dp else 16.dp, end = 16.dp),
        thickness = 0.5.dp,
        color = c.rowDivider,
    )
}

@Composable
fun IconTile(
    icon: ImageVector,
    tone: IconTileTone,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val (bg, fg) = c.tileColors(tone)
    Box(
        modifier = modifier
            .size(28.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = fg,
            modifier = Modifier.size(16.dp),
        )
    }
}

@Composable
fun TabularMonoText(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = Color.Unspecified,
    style: TextStyle = LocalTextStyle.current,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
) {
    Text(
        text = text,
        modifier = modifier,
        color = color,
        maxLines = maxLines,
        overflow = overflow,
        style = style.copy(
            fontFamily = FontFamily.Monospace,
            fontFeatureSettings = "tnum",
        ),
    )
}

@Composable
fun StatusPill(
    text: String,
    dotColor: Color,
    modifier: Modifier = Modifier,
    textColor: Color = LocalStannumColors.current.textSecondary,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = modifier
            .height(26.dp)
            .clip(CircleShape)
            .background(c.surface)
            .border(0.5.dp, c.borderSubtle, CircleShape)
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(6.dp)
                .clip(CircleShape)
                .background(dotColor),
        )
        TabularMonoText(
            text = text,
            color = textColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium),
        )
    }
}

@Composable
fun <T> SlidingSegmentedControl(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    val haptics = LocalHapticFeedback.current
    val count = options.size.coerceAtLeast(1)
    val selectedIndex = options.indexOfFirst { it.first == selected }.coerceAtLeast(0)

    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .graphicsLayer { alpha = if (enabled) 1f else 0.55f }
            .clip(RoundedCornerShape(10.dp))
            .background(c.segBg)
            .padding(3.dp),
    ) {
        val segmentWidth: Dp = maxWidth / count
        val thumbOffset by animateDpAsState(
            targetValue = segmentWidth * selectedIndex,
            animationSpec = tween(
                durationMillis = if (reduced) 0 else MotionTokens.SLIDE_PILL_MS,
                easing = MotionTokens.EaseDrawer,
            ),
            label = "segThumbOffset",
        )

        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .width(segmentWidth)
                .height(38.dp)
                .clip(RoundedCornerShape(7.dp))
                .background(c.segActive)
                .border(0.5.dp, c.borderSubtle, RoundedCornerShape(7.dp)),
        )

        Row(modifier = Modifier.fillMaxWidth().height(38.dp)) {
            options.forEach { (value, label) ->
                val isActive = value == selected
                val interaction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .tactilePress(interaction, enabled = enabled)
                        .clickable(
                            enabled = enabled,
                            interactionSource = interaction,
                            indication = null,
                        ) {
                            if (!isActive) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                onSelect(value)
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = label,
                        fontSize = 12.5.sp,
                        fontWeight = if (isActive) FontWeight.SemiBold else FontWeight.Medium,
                        color = if (isActive) c.textPrimary else c.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
fun RoleCornerBadge(
    role: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val (bg, fg, icon) = when (role) {
        "超级管理员" -> Triple(c.tileIndigoFg, Color.White, Icons.Rounded.Shield)
        "管理员" -> Triple(c.brand, Color.White, Icons.Rounded.Shield)
        "VIP" -> Triple(c.warning, Color.White, Icons.Rounded.Diamond)
        "封禁" -> Triple(c.danger, Color.White, Icons.Rounded.Block)
        else -> Triple(c.textTertiary, Color.White, Icons.Rounded.Person)
    }
    Box(
        modifier = modifier
            .size(20.dp)
            .clip(CircleShape)
            .background(c.surface)
            .padding(2.dp)
            .clip(CircleShape)
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = role,
            tint = fg,
            modifier = Modifier.size(11.dp),
        )
    }
}

@Composable
fun RoleTagPill(
    role: String,
    displayLabel: String = role,
) {
    val c = LocalStannumColors.current
    val (bg, fg) = when (role) {
        "超级管理员" -> c.tileIndigoBg to c.tileIndigoFg
        "管理员" -> c.brandSoft to c.brand
        "VIP" -> c.warningBg to c.warning
        "封禁" -> c.dangerBg to c.danger
        else -> c.subtle to c.textSecondary
    }
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(bg)
            .padding(horizontal = 8.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = displayLabel,
            color = fg,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
fun HoldToConfirmButton(
    label: String,
    holdingLabel: String,
    enabled: Boolean = true,
    onConfirmed: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val progress = remember { Animatable(0f) }
    var holding by remember { mutableStateOf(false) }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(44.dp)
            .graphicsLayer { alpha = if (enabled) 1f else 0.45f }
            .clip(RoundedCornerShape(10.dp))
            .background(c.dangerBg)
            .border(0.5.dp, c.danger.copy(alpha = 0.35f), RoundedCornerShape(10.dp))
            .pointerInput(enabled) {
                if (!enabled) return@pointerInput
                detectTapGestures(
                    onPress = {
                        holding = true
                        val job = scope.launch {
                            progress.snapTo(0f)
                            progress.animateTo(
                                targetValue = 1f,
                                animationSpec = tween(
                                    durationMillis = MotionTokens.HOLD_CONFIRM_MS,
                                    easing = LinearEasing,
                                ),
                            )
                            if (progress.value >= 0.99f) {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                holding = false
                                onConfirmed()
                                progress.snapTo(0f)
                            }
                        }
                        tryAwaitRelease()
                        if (job.isActive) {
                            job.cancel()
                        }
                        holding = false
                        scope.launch {
                            progress.animateTo(
                                targetValue = 0f,
                                animationSpec = tween(
                                    durationMillis = MotionTokens.EXIT_MS,
                                    easing = MotionTokens.EaseOutStrong,
                                ),
                            )
                        }
                    },
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    scaleX = progress.value
                    transformOrigin = TransformOrigin(0f, 0.5f)
                }
                .background(c.danger.copy(alpha = 0.22f)),
        )
        Text(
            text = if (holding) holdingLabel else label,
            color = c.danger,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
fun SonnerToastHost(
    toast: ToastMessage?,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    var dragOffsetY by remember(toast?.id) { mutableFloatStateOf(0f) }

    LaunchedEffect(toast?.id) {
        if (toast != null) {
            delay(2800)
            onDismiss()
        }
    }

    Box(
        modifier = modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.TopCenter,
    ) {
        AnimatedVisibility(
            visible = toast != null,
            enter = if (reduced) {
                fadeIn(tween(150))
            } else {
                fadeIn(tween(MotionTokens.TOAST_MS, easing = MotionTokens.EaseOutStrong)) +
                    slideInVertically(tween(MotionTokens.TOAST_MS, easing = MotionTokens.EaseOutStrong)) { -it / 2 } +
                    scaleIn(tween(MotionTokens.TOAST_MS, easing = MotionTokens.EaseOutStrong), initialScale = MotionTokens.ENTER_SCALE)
            },
            exit = if (reduced) {
                fadeOut(tween(120))
            } else {
                fadeOut(tween(MotionTokens.EXIT_MS, easing = MotionTokens.EaseOutStrong)) +
                    slideOutVertically(tween(MotionTokens.EXIT_MS, easing = MotionTokens.EaseOutStrong)) { -it / 2 } +
                    scaleOut(tween(MotionTokens.EXIT_MS, easing = MotionTokens.EaseOutStrong), targetScale = MotionTokens.ENTER_SCALE)
            },
        ) {
            val current = toast ?: return@AnimatedVisibility
            val (accent, icon) = when (current.tone) {
                ToastTone.SUCCESS -> c.success to Icons.Rounded.CheckCircle
                ToastTone.ERROR -> c.danger to Icons.Rounded.ErrorOutline
                ToastTone.INFO -> c.brand to Icons.Rounded.Info
            }
            Row(
                modifier = Modifier
                    .graphicsLayer { translationY = dragOffsetY.coerceAtMost(0f) }
                    .pointerInput(current.id) {
                        detectVerticalDragGestures(
                            onDragEnd = {
                                if (dragOffsetY < -36f) {
                                    onDismiss()
                                }
                                dragOffsetY = 0f
                            },
                            onDragCancel = { dragOffsetY = 0f },
                            onVerticalDrag = { _, delta ->
                                dragOffsetY = (dragOffsetY + delta).coerceAtMost(8f)
                            },
                        )
                    }
                    .clip(CircleShape)
                    .background(c.surfaceElevated)
                    .border(0.5.dp, c.borderDefault, CircleShape)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(17.dp),
                )
                Text(
                    text = current.text,
                    color = c.textPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
fun PrimaryActionButton(
    text: String,
    enabled: Boolean = true,
    loading: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    containerColor: Color = LocalStannumColors.current.brand,
    contentColor: Color = Color.White,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .height(48.dp)
            .tactilePress(interaction, enabled = enabled && !loading)
            .graphicsLayer { alpha = if (enabled) 1f else 0.5f }
            .clip(RoundedCornerShape(12.dp))
            .background(containerColor)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (loading) {
            androidx.compose.material3.CircularProgressIndicator(
                modifier = Modifier.size(18.dp),
                strokeWidth = 2.dp,
                color = contentColor,
            )
        } else {
            Text(
                text = text,
                color = contentColor,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
        }
    }
}

@Composable
fun SoftDangerButton(
    text: String,
    enabled: Boolean = true,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .height(48.dp)
            .tactilePress(interaction, enabled = enabled)
            .graphicsLayer { alpha = if (enabled) 1f else 0.5f }
            .clip(RoundedCornerShape(12.dp))
            .background(c.dangerBg)
            .border(0.5.dp, c.danger.copy(alpha = 0.3f), RoundedCornerShape(12.dp))
            .clickable(
                enabled = enabled,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = c.danger,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

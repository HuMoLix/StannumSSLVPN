package com.stannum.sslvpn.ui.components

import android.graphics.Bitmap
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.stannum.sslvpn.R
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import kotlinx.coroutines.delay

enum class ToastTone { SUCCESS, ERROR, INFO }

enum class SegmentTone { DEFAULT, DIRECT, PROXY, BLOCK }

enum class IconHoverTone { DEFAULT, WARNING, DANGER, SUCCESS }

data class SegmentedOption<T>(
    val value: T,
    val label: String,
    val tone: SegmentTone = SegmentTone.DEFAULT,
)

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
    val targetScale = if (enabled && pressed && !reduced) 0.97f else 1f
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
fun StannumCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 20.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalStannumColors.current
    val shape = RoundedCornerShape(cornerRadius)
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .then(
                if (!c.isDark) {
                    Modifier.shadow(
                        elevation = 1.dp,
                        shape = shape,
                        ambientColor = Color(0x140F172A),
                        spotColor = Color(0x0E0F172A),
                    )
                } else {
                    Modifier
                },
            )
            .border(1.dp, c.borderSubtle, shape),
        shape = shape,
        color = c.surface,
        tonalElevation = 0.dp,
        shadowElevation = 0.dp,
    ) {
        Column(content = content)
    }
}

@Composable
fun InsetGroupedCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    StannumCard(modifier = modifier, cornerRadius = 20.dp, content = content)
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
        letterSpacing = 0.12.sp,
        modifier = modifier.padding(start = 4.dp, bottom = 6.dp),
    )
}

@Composable
fun InsetDivider(
    hasIconTile: Boolean = false,
) {
    val c = LocalStannumColors.current
    HorizontalDivider(
        modifier = Modifier.padding(start = if (hasIconTile) 56.dp else 16.dp, end = 16.dp),
        thickness = 1.dp,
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
            .clip(RoundedCornerShape(7.dp))
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = fg,
            modifier = Modifier.size(15.dp),
        )
    }
}

@Composable
fun IconTile(
    painter: Painter,
    tone: IconTileTone,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val (bg, fg) = c.tileColors(tone)
    Box(
        modifier = modifier
            .size(28.dp)
            .clip(RoundedCornerShape(7.dp))
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painter,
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
fun StannumMetaPill(
    text: String,
    modifier: Modifier = Modifier,
    dotColor: Color? = null,
    textColor: Color = LocalStannumColors.current.textSecondary,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = modifier
            .heightIn(min = 26.dp)
            .clip(CircleShape)
            .background(c.surface)
            .border(1.dp, c.borderSubtle, CircleShape)
            .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
        }
        Text(
            text = text,
            color = textColor,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
            style = TextStyle(
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
                fontFeatureSettings = "tnum",
                platformStyle = PlatformTextStyle(includeFontPadding = false),
            ),
        )
    }
}

@Composable
fun StannumTagMuted(
    text: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    Box(
        modifier = modifier
            .height(21.dp)
            .clip(RoundedCornerShape(6.dp))
            .background(c.subtle)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = c.textSecondary,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun StannumTagWarning(
    text: String,
    expired: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val bg = if (expired) c.dangerBg else c.warningBg
    val borderColor = if (expired) c.dangerBorder else c.warningBorder
    val fg = if (expired) c.danger else c.warning
    Box(
        modifier = modifier
            .height(21.dp)
            .clip(RoundedCornerShape(6.dp))
            .background(bg)
            .border(1.dp, borderColor, RoundedCornerShape(6.dp))
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = fg,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
fun RoleCornerBadge(
    role: String,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    val (bg, iconRes) = when (role) {
        "超级管理员" -> c.roleSuperBadge to R.drawable.ic_sn_role_shield
        "管理员" -> c.roleAdminBadge to R.drawable.ic_sn_role_shield
        "VIP" -> c.roleVipBadge to R.drawable.ic_sn_role_diamond
        "封禁" -> c.roleBannedBadge to R.drawable.ic_sn_role_ban
        else -> c.roleUserBadge to R.drawable.ic_sn_role_person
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
            painter = painterResource(iconRes),
            contentDescription = role,
            tint = Color.White,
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
            .height(20.dp)
            .clip(CircleShape)
            .background(bg)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = displayLabel,
            color = fg,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
fun DesktopSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    val haptics = LocalHapticFeedback.current
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val railColor by animateColorAsState(
        targetValue = if (checked) c.brand else c.switchRailOff,
        animationSpec = tween(if (reduced) 0 else 240, easing = MotionTokens.EaseDrawer),
        label = "switchRail",
    )
    val thumbWidth by animateDpAsState(
        targetValue = if (pressed && enabled && !reduced) 22.dp else 18.dp,
        animationSpec = if (reduced) snap() else spring(dampingRatio = 0.80f, stiffness = 520f),
        label = "switchThumbWidth",
    )
    val thumbOffset by animateDpAsState(
        targetValue = if (checked) (38.dp - 2.dp - thumbWidth) else 2.dp,
        animationSpec = if (reduced) snap() else spring(dampingRatio = 0.78f, stiffness = 480f),
        label = "switchThumb",
    )
    Box(
        modifier = modifier
            .size(width = 38.dp, height = 22.dp)
            .graphicsLayer { alpha = if (enabled) 1f else 0.45f }
            .clip(CircleShape)
            .background(railColor)
            .clickable(
                enabled = enabled,
                interactionSource = interaction,
                indication = null,
            ) {
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onCheckedChange(!checked)
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .width(thumbWidth)
                .height(18.dp)
                .shadow(1.5.dp, CircleShape, ambientColor = Color(0x28000000), spotColor = Color(0x28000000))
                .clip(CircleShape)
                .background(Color.White),
        )
    }
}

@Composable
fun DesktopCheckbox(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    invalid: Boolean = false,
) {
    val c = LocalStannumColors.current
    val bg = if (checked) c.brand else c.inputBg
    val borderColor = when {
        invalid -> c.danger
        checked -> c.brand
        else -> if (c.isDark) Color(0x38FFFFFF) else Color(0x330F172A)
    }
    val shape = RoundedCornerShape(4.5.dp)
    Box(
        modifier = modifier
            .size(17.dp)
            .graphicsLayer { alpha = if (enabled) 1f else 0.45f }
            .then(
                if (invalid) Modifier.border(2.dp, c.danger.copy(alpha = 0.2f), RoundedCornerShape(5.5.dp))
                else Modifier,
            )
            .clip(shape)
            .background(bg)
            .border(1.25.dp, borderColor, shape)
            .clickable(enabled = enabled) { onCheckedChange(!checked) },
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Icon(
                imageVector = Icons.Rounded.Check,
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.size(12.dp),
            )
        }
    }
}

@Composable
fun StannumTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    enabled: Boolean = true,
    compact: Boolean = false,
    isError: Boolean = false,
    singleLine: Boolean = true,
    mono: Boolean = false,
    leadingIcon: ImageVector? = null,
    leadingPainter: Painter? = null,
    trailingContent: (@Composable RowScope.() -> Unit)? = null,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val height = if (compact) 38.dp else 46.dp
    val borderColor = when {
        isError -> c.danger
        focused -> c.brand
        else -> if (c.isDark) Color(0x1CFFFFFF) else Color(0x210F172A)
    }
    val ringColor = when {
        isError && focused -> c.danger.copy(alpha = 0.14f)
        focused -> c.brand.copy(alpha = if (c.isDark) 0.22f else 0.14f)
        else -> Color.Transparent
    }
    val shape = RoundedCornerShape(12.dp)

    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier,
        enabled = enabled,
        singleLine = singleLine,
        visualTransformation = visualTransformation,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        interactionSource = interaction,
        cursorBrush = SolidColor(c.brand),
        textStyle = TextStyle(
            color = if (enabled) c.textPrimary else c.textDisabled,
            fontSize = if (compact) 13.sp else 13.5.sp,
            fontFamily = if (mono) FontFamily.Monospace else FontFamily.Default,
            fontFeatureSettings = if (mono) "tnum" else null,
        ),
        decorationBox = { innerTextField ->
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .border(
                        width = if (ringColor != Color.Transparent) 2.dp else 0.dp,
                        color = ringColor,
                        shape = RoundedCornerShape(11.dp),
                    )
                    .padding(if (ringColor != Color.Transparent) 1.dp else 0.dp)
                    .height(height)
                    .clip(shape)
                    .background(if (enabled) c.inputBg else c.subtle)
                    .border(1.dp, borderColor, shape)
                    .padding(horizontal = if (compact) 10.dp else 12.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (leadingPainter != null) {
                        Icon(
                            painter = leadingPainter,
                            contentDescription = null,
                            tint = if (focused) c.brand else c.textTertiary,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(Modifier.width(8.dp))
                    } else if (leadingIcon != null) {
                        Icon(
                            imageVector = leadingIcon,
                            contentDescription = null,
                            tint = if (focused) c.brand else c.textTertiary,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(Modifier.width(8.dp))
                    }
                    Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                        if (value.isEmpty() && placeholder.isNotEmpty()) {
                            Text(
                                text = placeholder,
                                color = if (c.isDark) Color(0xFF6B7280) else Color(0xFF7D8696),
                                fontSize = if (compact) 13.sp else 13.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        innerTextField()
                    }
                    if (trailingContent != null) {
                        Spacer(Modifier.width(4.dp))
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                            content = trailingContent,
                        )
                    }
                }
            }
        },
    )
}

@Composable
fun <T> SlidingSegmentedControl(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    compact: Boolean = false,
) {
    SlidingSegmentedControlRich(
        options = options.map { SegmentedOption(it.first, it.second, SegmentTone.DEFAULT) },
        selected = selected,
        onSelect = onSelect,
        modifier = modifier,
        enabled = enabled,
        compact = compact,
    )
}

@Composable
fun <T> SlidingSegmentedControlRich(
    options: List<SegmentedOption<T>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    compact: Boolean = false,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    val haptics = LocalHapticFeedback.current
    val count = options.size.coerceAtLeast(1)
    val selectedIndex = options.indexOfFirst { it.value == selected }.coerceAtLeast(0)
    val activeTone = options.getOrNull(selectedIndex)?.tone ?: SegmentTone.DEFAULT

    val outerRadius = if (compact) 9.dp else 10.dp
    val pad = if (compact) 2.5.dp else 3.dp
    val thumbRadius = if (compact) 6.5.dp else 7.5.dp
    val trackHeight = if (compact) 28.dp else 34.dp

    val targetThumbBg = when (activeTone) {
        SegmentTone.DIRECT -> c.successBg
        SegmentTone.PROXY -> c.brandSoft
        SegmentTone.BLOCK -> c.dangerBg
        SegmentTone.DEFAULT -> c.segActive
    }
    val targetThumbBorder = when (activeTone) {
        SegmentTone.DIRECT -> c.successDot.copy(alpha = if (c.isDark) 0.34f else 0.28f)
        SegmentTone.PROXY -> c.brand.copy(alpha = if (c.isDark) 0.38f else 0.26f)
        SegmentTone.BLOCK -> c.danger.copy(alpha = if (c.isDark) 0.38f else 0.26f)
        SegmentTone.DEFAULT -> c.borderSubtle
    }
    val thumbBg by animateColorAsState(
        targetValue = targetThumbBg,
        animationSpec = tween(if (reduced) 0 else 220, easing = MotionTokens.EaseDrawer),
        label = "segThumbBg",
    )
    val thumbBorder by animateColorAsState(
        targetValue = targetThumbBorder,
        animationSpec = tween(if (reduced) 0 else 220, easing = MotionTokens.EaseDrawer),
        label = "segThumbBorder",
    )
    val currentSelected by rememberUpdatedState(selected)
    val currentOnSelect by rememberUpdatedState(onSelect)

    BoxWithConstraints(
        modifier = modifier
            .graphicsLayer { alpha = if (enabled) 1f else 0.55f }
            .clip(RoundedCornerShape(outerRadius))
            .background(c.segBg)
            .pointerInput(enabled, options) {
                if (enabled && options.size > 1) {
                    detectHorizontalDragGestures { change, _ ->
                        change.consume()
                        val segW = size.width.toFloat() / options.size
                        val idx = (change.position.x / segW).toInt().coerceIn(0, options.lastIndex)
                        val target = options[idx].value
                        if (target != currentSelected) {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            currentOnSelect(target)
                        }
                    }
                }
            }
            .padding(pad),
    ) {
        val segmentWidth: Dp = maxWidth / count
        val thumbOffset by animateDpAsState(
            targetValue = segmentWidth * selectedIndex,
            animationSpec = if (reduced) snap() else spring(dampingRatio = 0.82f, stiffness = 460f),
            label = "segThumbOffset",
        )

        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .width(segmentWidth)
                .height(trackHeight)
                .then(
                    if (!c.isDark && activeTone == SegmentTone.DEFAULT) {
                        Modifier.shadow(1.dp, RoundedCornerShape(thumbRadius), ambientColor = Color(0x180F172A), spotColor = Color(0x120F172A))
                    } else {
                        Modifier
                    },
                )
                .clip(RoundedCornerShape(thumbRadius))
                .background(thumbBg)
                .border(0.75.dp, thumbBorder, RoundedCornerShape(thumbRadius)),
        )

        Row(modifier = Modifier.fillMaxWidth().height(trackHeight)) {
            options.forEach { opt ->
                val isActive = opt.value == selected
                val interaction = remember { MutableInteractionSource() }
                val targetTextColor = when {
                    isActive && opt.tone == SegmentTone.DIRECT -> c.success
                    isActive && opt.tone == SegmentTone.PROXY -> c.brand
                    isActive && opt.tone == SegmentTone.BLOCK -> c.danger
                    isActive -> c.textPrimary
                    else -> c.textSecondary
                }
                val textColor by animateColorAsState(
                    targetValue = targetTextColor,
                    animationSpec = tween(if (reduced) 0 else 200, easing = MotionTokens.EaseOutStrong),
                    label = "segTextColor",
                )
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
                                onSelect(opt.value)
                            }
                        }
                        .padding(horizontal = 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = opt.label,
                        fontSize = if (compact) 11.5.sp else 12.sp,
                        fontWeight = if (isActive) FontWeight.SemiBold else FontWeight.Medium,
                        color = textColor,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
fun DesktopPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
    compact: Boolean = false,
    height: Dp = if (compact) 32.dp else 42.dp,
    icon: ImageVector? = null,
    letterSpacingSp: Float = 0f,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(if (compact) 10.dp else 12.dp)
    val bg = if (enabled) c.brand else c.brand.copy(alpha = if (c.isDark) 0.35f else 0.55f)
    Box(
        modifier = modifier
            .height(height)
            .tactilePress(interaction, enabled = enabled && !loading)
            .then(
                if (!c.isDark && enabled) {
                    Modifier.shadow(2.dp, shape, ambientColor = c.brand.copy(alpha = 0.25f), spotColor = c.brand.copy(alpha = 0.22f))
                } else {
                    Modifier
                },
            )
            .clip(shape)
            .background(bg)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = if (compact) 12.dp else 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(if (compact) 13.dp else 15.dp),
                strokeWidth = 2.dp,
                color = Color.White,
            )
        } else {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (icon != null) {
                    Icon(
                        imageVector = icon,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(if (compact) 14.dp else 16.dp),
                    )
                }
                Text(
                    text = text,
                    color = if (enabled) Color.White else Color.White.copy(alpha = 0.72f),
                    fontSize = if (compact) 12.5.sp else 13.sp,
                    fontWeight = FontWeight.Medium,
                    letterSpacing = letterSpacingSp.sp,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
fun DesktopSecondaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
    compact: Boolean = false,
    height: Dp = if (compact) 32.dp else 38.dp,
    icon: ImageVector? = null,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(if (compact) 10.dp else 12.dp)
    Box(
        modifier = modifier
            .height(height)
            .tactilePress(interaction, enabled = enabled && !loading)
            .graphicsLayer { alpha = if (enabled) 1f else 0.5f }
            .clip(shape)
            .background(if (c.isDark) c.subtle else c.surface)
            .border(1.dp, c.borderDefault, shape)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = if (compact) 12.dp else 15.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(13.dp),
                strokeWidth = 2.dp,
                color = c.brand,
            )
        } else {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (icon != null) {
                    Icon(
                        imageVector = icon,
                        contentDescription = null,
                        tint = c.textPrimary,
                        modifier = Modifier.size(14.dp),
                    )
                }
                Text(
                    text = text,
                    color = c.textPrimary,
                    fontSize = if (compact) 12.5.sp else 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
fun DesktopDangerSoftButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    compact: Boolean = false,
    height: Dp = if (compact) 32.dp else 42.dp,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(if (compact) 10.dp else 12.dp)
    Box(
        modifier = modifier
            .height(height)
            .tactilePress(interaction, enabled = enabled)
            .graphicsLayer { alpha = if (enabled) 1f else 0.45f }
            .clip(shape)
            .background(c.dangerBg)
            .border(1.dp, c.dangerBorder, shape)
            .clickable(
                enabled = enabled,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = if (compact) 12.dp else 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = c.danger,
            fontSize = if (compact) 12.5.sp else 13.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
fun DesktopDangerSolidButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
    height: Dp = 34.dp,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(8.dp)
    Box(
        modifier = modifier
            .height(height)
            .tactilePress(interaction, enabled = enabled && !loading)
            .graphicsLayer { alpha = if (enabled) 1f else 0.45f }
            .clip(shape)
            .background(c.dangerSolid)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 15.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(13.dp),
                strokeWidth = 2.dp,
                color = Color.White,
            )
        } else {
            Text(
                text = text,
                color = Color.White,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
            )
        }
    }
}

@Composable
fun DesktopIconButton(
    icon: ImageVector,
    contentDescription: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = LocalStannumColors.current.textTertiary,
    hoverTone: IconHoverTone = IconHoverTone.DEFAULT,
    enabled: Boolean = true,
    size: Dp = 28.dp,
    iconSize: Dp = 15.dp,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val bg = when {
        !pressed -> Color.Transparent
        hoverTone == IconHoverTone.WARNING -> c.warningBg
        hoverTone == IconHoverTone.DANGER -> c.dangerBg
        hoverTone == IconHoverTone.SUCCESS -> c.successBg
        else -> c.navHoverBg
    }
    Box(
        modifier = modifier
            .size(size)
            .graphicsLayer { alpha = if (enabled) 1f else 0.4f }
            .clip(RoundedCornerShape(6.dp))
            .background(bg)
            .clickable(
                enabled = enabled,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(iconSize),
        )
    }
}

@Composable
fun DesktopIconButton(
    painter: Painter,
    contentDescription: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = LocalStannumColors.current.textTertiary,
    hoverTone: IconHoverTone = IconHoverTone.DEFAULT,
    enabled: Boolean = true,
    size: Dp = 28.dp,
    iconSize: Dp = 15.dp,
) {
    val c = LocalStannumColors.current
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val bg = when {
        !pressed -> Color.Transparent
        hoverTone == IconHoverTone.WARNING -> c.warningBg
        hoverTone == IconHoverTone.DANGER -> c.dangerBg
        hoverTone == IconHoverTone.SUCCESS -> c.successBg
        else -> c.navHoverBg
    }
    Box(
        modifier = modifier
            .size(size)
            .graphicsLayer { alpha = if (enabled) 1f else 0.4f }
            .clip(RoundedCornerShape(6.dp))
            .background(bg)
            .clickable(
                enabled = enabled,
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painter,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(iconSize),
        )
    }
}

@Composable
fun DesktopLinkButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    fontSize: Float = 12.5f,
) {
    val c = LocalStannumColors.current
    Text(
        text = text,
        color = if (enabled) c.brand else c.textDisabled,
        fontSize = fontSize.sp,
        fontWeight = FontWeight.Medium,
        maxLines = 1,
        modifier = modifier
            .clip(RoundedCornerShape(4.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 2.dp, vertical = 2.dp),
    )
}

@Composable
fun StannumDialog(
    title: String,
    onDismiss: () -> Unit,
    dismissible: Boolean = true,
    maxWidth: Dp = 440.dp,
    footer: (@Composable RowScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalStannumColors.current
    Dialog(
        onDismissRequest = { if (dismissible) onDismiss() },
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            dismissOnBackPress = dismissible,
            dismissOnClickOutside = dismissible,
        ),
    ) {
        val shape = RoundedCornerShape(22.dp)
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.92f)
                .widthIn(max = maxWidth)
                .heightIn(max = 640.dp)
                .shadow(
                    elevation = if (c.isDark) 24.dp else 18.dp,
                    shape = shape,
                    ambientColor = Color(0x400F172A),
                    spotColor = Color(0x380F172A),
                )
                .border(1.dp, c.borderDefault, shape),
            shape = shape,
            color = c.surface,
            tonalElevation = 0.dp,
            shadowElevation = 0.dp,
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(50.dp)
                        .padding(start = 20.dp, end = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = title,
                        color = c.textPrimary,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    DesktopIconButton(
                        icon = Icons.Outlined.Close,
                        contentDescription = stringResource(R.string.common_close),
                        enabled = dismissible,
                        onClick = onDismiss,
                        size = 28.dp,
                        iconSize = 16.dp,
                    )
                }
                HorizontalDivider(thickness = 1.dp, color = c.rowDivider)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    content = content,
                )
                if (footer != null) {
                    HorizontalDivider(thickness = 1.dp, color = c.rowDivider)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                        verticalAlignment = Alignment.CenterVertically,
                        content = footer,
                    )
                }
            }
        }
    }
}

@Composable
fun UserAvatarView(
    bitmap: Bitmap?,
    sizeDp: Dp,
    iconSizeDp: Dp,
    modifier: Modifier = Modifier,
) {
    val c = LocalStannumColors.current
    Box(
        modifier = modifier
            .size(sizeDp)
            .clip(CircleShape)
            .background(
                Brush.linearGradient(
                    colors = listOf(c.avatarFallbackStart, c.avatarFallbackEnd),
                    start = Offset.Zero,
                    end = Offset(100f, 100f),
                ),
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Icon(
                painter = painterResource(R.drawable.ic_sn_role_person),
                contentDescription = null,
                tint = c.avatarFallbackIcon,
                modifier = Modifier.size(iconSizeDp),
            )
        }
    }
}

/**
 * Compose port of desktop LoginBackdrop.vue:
 * blueprint grid, soft ambient glows, top-right security radar arcs,
 * flank network topology graphs, hexagonal shield watermark, and dual wave ribbons.
 */
@Composable
fun LoginBackdropCanvas(modifier: Modifier = Modifier) {
    val c = LocalStannumColors.current
    val primary = c.backdropPrimary
    val secondary = c.backdropSecondary
    val opacityScale = if (c.isDark) 1.18f else 1f

    Canvas(modifier = modifier.fillMaxSize().background(c.loginBg)) {
        val sx = size.width / 800f
        val sy = size.height / 600f
        val sMin = minOf(sx, sy)

        // Subtle blueprint grid strongest near top & bottom edges
        val gridStep = 32f * sMin.coerceAtLeast(0.6f)
        val gridStroke = 1f
        var x = 0f
        while (x <= size.width) {
            drawLine(
                color = primary.copy(alpha = 0.032f * opacityScale),
                start = Offset(x, 0f),
                end = Offset(x, size.height),
                strokeWidth = gridStroke,
            )
            x += gridStep
        }
        var y = 0f
        while (y <= size.height) {
            drawLine(
                color = primary.copy(alpha = 0.032f * opacityScale),
                start = Offset(0f, y),
                end = Offset(size.width, y),
                strokeWidth = gridStroke,
            )
            y += gridStep
        }

        // Ambient glows (top-right + left)
        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(secondary.copy(alpha = 0.085f * opacityScale), Color.Transparent),
                center = Offset(size.width * 0.9f, size.height * 0.09f),
                radius = size.width * 0.72f,
            ),
        )
        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(primary.copy(alpha = 0.065f * opacityScale), Color.Transparent),
                center = Offset(size.width * 0.1f, size.height * 0.70f),
                radius = size.width * 0.65f,
            ),
        )

        // Top-right concentric security radar arcs
        val radarCenter = Offset(size.width * 0.94f, size.height * 0.06f)
        val rUnit = size.width * 0.30f
        drawCircle(
            color = primary.copy(alpha = 0.075f * opacityScale),
            radius = rUnit * 0.55f,
            center = radarCenter,
            style = Stroke(width = 1.2f),
        )
        drawCircle(
            color = primary.copy(alpha = 0.075f * opacityScale),
            radius = rUnit * 0.9f,
            center = radarCenter,
            style = Stroke(
                width = 1.2f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 14f), 0f),
            ),
        )
        drawCircle(
            color = primary.copy(alpha = 0.065f * opacityScale),
            radius = rUnit * 1.25f,
            center = radarCenter,
            style = Stroke(width = 1.2f),
        )

        // Subtle left-flank network topology graph
        val lx = size.width
        val ly = size.height
        val leftPts = listOf(
            Offset(lx * 0.06f, ly * 0.24f),
            Offset(lx * 0.18f, ly * 0.29f),
            Offset(lx * 0.11f, ly * 0.38f),
            Offset(lx * 0.24f, ly * 0.34f),
            Offset(lx * 0.03f, ly * 0.33f),
        )
        val leftEdges = listOf(0 to 1, 1 to 2, 1 to 3, 0 to 4, 4 to 2)
        leftEdges.forEach { (a, b) ->
            drawLine(
                color = primary.copy(alpha = 0.10f * opacityScale),
                start = leftPts[a],
                end = leftPts[b],
                strokeWidth = 1.2f,
                cap = StrokeCap.Round,
            )
        }
        leftPts.forEachIndexed { idx, pt ->
            drawCircle(
                color = primary.copy(alpha = 0.16f * opacityScale),
                radius = if (idx == 1) 4.5f else 3f,
                center = pt,
            )
        }

        // Subtle right-flank network topology graph
        val rightPts = listOf(
            Offset(lx * 0.94f, ly * 0.26f),
            Offset(lx * 0.82f, ly * 0.32f),
            Offset(lx * 0.90f, ly * 0.42f),
            Offset(lx * 0.76f, ly * 0.36f),
        )
        val rightEdges = listOf(0 to 1, 1 to 2, 1 to 3, 0 to 2)
        rightEdges.forEach { (a, b) ->
            drawLine(
                color = secondary.copy(alpha = 0.11f * opacityScale),
                start = rightPts[a],
                end = rightPts[b],
                strokeWidth = 1.2f,
                cap = StrokeCap.Round,
            )
        }
        rightPts.forEachIndexed { idx, pt ->
            drawCircle(
                color = secondary.copy(alpha = 0.16f * opacityScale),
                radius = if (idx == 1) 4.5f else 3f,
                center = pt,
            )
        }

        // Hexagonal shield watermark (bottom-right)
        withTransform({
            translate(left = size.width * 0.76f, top = size.height * 0.70f)
            scale(scaleX = sMin * 1.15f, scaleY = sMin * 1.15f, pivot = Offset.Zero)
        }) {
            val outer = Path().apply {
                moveTo(42f, 0f)
                lineTo(84f, 16f)
                lineTo(84f, 54f)
                cubicTo(84f, 84f, 65f, 104f, 42f, 116f)
                cubicTo(19f, 104f, 0f, 84f, 0f, 54f)
                lineTo(0f, 16f)
                close()
            }
            drawPath(outer, color = primary.copy(alpha = 0.025f * opacityScale))
            drawPath(outer, color = primary.copy(alpha = 0.08f * opacityScale), style = Stroke(width = 1.8f))
            val inner = Path().apply {
                moveTo(42f, 20f)
                lineTo(68f, 30f)
                lineTo(68f, 53f)
                cubicTo(68f, 72f, 56f, 85f, 42f, 93f)
                cubicTo(28f, 85f, 16f, 72f, 16f, 53f)
                lineTo(16f, 30f)
                close()
            }
            drawPath(inner, color = secondary.copy(alpha = 0.07f * opacityScale), style = Stroke(width = 1.2f))
        }

        // Flowing bottom SSLVPN wave ribbons
        val w = size.width
        val h = size.height
        val waveDeep = Path().apply {
            moveTo(-20f, h * 0.83f)
            cubicTo(w * 0.2f, h * 0.78f, w * 0.42f, h * 0.90f, w * 0.65f, h * 0.84f)
            cubicTo(w * 0.82f, h * 0.80f, w * 0.92f, h * 0.78f, w + 20f, h * 0.81f)
            lineTo(w + 20f, h + 10f)
            lineTo(-20f, h + 10f)
            close()
        }
        drawPath(
            path = waveDeep,
            brush = Brush.linearGradient(
                colors = listOf(
                    primary.copy(alpha = 0.09f * opacityScale),
                    secondary.copy(alpha = 0.05f * opacityScale),
                    primary.copy(alpha = 0.02f * opacityScale),
                ),
                start = Offset(0f, h),
                end = Offset(w, h * 0.76f),
            ),
        )
        val waveDeepLine = Path().apply {
            moveTo(-20f, h * 0.83f)
            cubicTo(w * 0.2f, h * 0.78f, w * 0.42f, h * 0.90f, w * 0.65f, h * 0.84f)
            cubicTo(w * 0.82f, h * 0.80f, w * 0.92f, h * 0.78f, w + 20f, h * 0.81f)
        }
        drawPath(waveDeepLine, color = primary.copy(alpha = 0.12f * opacityScale), style = Stroke(width = 1.4f))

        val waveSoft = Path().apply {
            moveTo(-20f, h * 0.89f)
            cubicTo(w * 0.24f, h * 0.84f, w * 0.48f, h * 0.94f, w * 0.72f, h * 0.87f)
            cubicTo(w * 0.86f, h * 0.84f, w * 0.94f, h * 0.83f, w + 20f, h * 0.85f)
            lineTo(w + 20f, h + 10f)
            lineTo(-20f, h + 10f)
            close()
        }
        drawPath(
            path = waveSoft,
            brush = Brush.linearGradient(
                colors = listOf(
                    secondary.copy(alpha = 0.08f * opacityScale),
                    primary.copy(alpha = 0.04f * opacityScale),
                    Color.Transparent,
                ),
                start = Offset(w, h),
                end = Offset(0f, h * 0.8f),
            ),
        )
        val waveSoftLine = Path().apply {
            moveTo(-20f, h * 0.89f)
            cubicTo(w * 0.24f, h * 0.84f, w * 0.48f, h * 0.94f, w * 0.72f, h * 0.87f)
            cubicTo(w * 0.86f, h * 0.84f, w * 0.94f, h * 0.83f, w + 20f, h * 0.85f)
        }
        drawPath(waveSoftLine, color = secondary.copy(alpha = 0.11f * opacityScale), style = Stroke(width = 1.1f))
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
            val shape = RoundedCornerShape(9.dp)
            Row(
                modifier = Modifier
                    .graphicsLayer { translationY = dragOffsetY.coerceAtMost(0f) }
                    .pointerInput(current.id) {
                        detectVerticalDragGestures(
                            onDragEnd = {
                                if (dragOffsetY < -36f) onDismiss()
                                dragOffsetY = 0f
                            },
                            onDragCancel = { dragOffsetY = 0f },
                            onVerticalDrag = { _, delta ->
                                dragOffsetY = (dragOffsetY + delta).coerceAtMost(8f)
                            },
                        )
                    }
                    .shadow(6.dp, shape, ambientColor = Color(0x280F172A), spotColor = Color(0x200F172A))
                    .clip(shape)
                    .background(c.surfaceElevated)
                    .border(1.dp, c.borderDefault, shape)
                    .padding(horizontal = 14.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(16.dp),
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

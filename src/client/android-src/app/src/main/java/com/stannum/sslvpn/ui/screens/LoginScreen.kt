package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material.icons.rounded.VpnKey
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.components.tactilePress
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileCertChallenge
import uniffi.stannum_android_ffi.MobileSnapshot

@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
fun LoginScreen(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    repository: StannumRepository,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    val uriHandler = LocalUriHandler.current

    var server by rememberSaveable { mutableStateOf(snapshot.savedServer.ifBlank { snapshot.serverAddress }) }
    var account by rememberSaveable { mutableStateOf(snapshot.savedAccount.ifBlank { snapshot.username }) }
    var password by rememberSaveable {
        mutableStateOf(if (snapshot.rememberPassword) repository.getSavedPassword() else "")
    }
    var passwordVisible by rememberSaveable { mutableStateOf(false) }
    var activationCode by rememberSaveable { mutableStateOf("") }
    var rememberPassword by rememberSaveable { mutableStateOf(snapshot.rememberPassword) }
    var autoLogin by rememberSaveable { mutableStateOf(snapshot.autoLogin) }
    var agreedTerms by rememberSaveable { mutableStateOf(true) }
    var registerMode by rememberSaveable { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var langMenuOpen by remember { mutableStateOf(false) }
    var termsSheetTitle by remember { mutableStateOf<String?>(null) }

    val pendingCert by repository.pendingCertChallenge.collectAsState()
    val forceUpdateMsg by repository.forceUpdateNotice.collectAsState()
    val updateCheck by repository.updateCheck.collectAsState()

    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = c.brand,
        unfocusedBorderColor = c.borderDefault,
        focusedLabelColor = c.brand,
        unfocusedLabelColor = c.textTertiary,
        cursorColor = c.brand,
        focusedTextColor = c.textPrimary,
        unfocusedTextColor = c.textPrimary,
    )

    val regSuccessText = stringResource(R.string.register_success_toast)
    val copiedText = stringResource(R.string.toast_copied)
    val agreeRequiredText = stringResource(R.string.login_agree_required)
    val termsTitle = stringResource(R.string.login_terms_title)
    val privacyTitle = stringResource(R.string.login_privacy_title)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        // Subtle ambient static radial wash (zero loop, pure calm visual hierarchy)
        Canvas(modifier = Modifier.fillMaxSize()) {
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        c.brand.copy(alpha = if (c.isDark) 0.14f else 0.08f),
                        Color.Transparent,
                    ),
                    center = Offset(size.width * 0.85f, size.height * 0.08f),
                    radius = size.width * 0.85f,
                ),
                center = Offset(size.width * 0.85f, size.height * 0.08f),
                radius = size.width * 0.85f,
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        c.tileIndigoFg.copy(alpha = if (c.isDark) 0.10f else 0.05f),
                        Color.Transparent,
                    ),
                    center = Offset(size.width * 0.12f, size.height * 0.90f),
                    radius = size.width * 0.75f,
                ),
                center = Offset(size.width * 0.12f, size.height * 0.90f),
                radius = size.width * 0.75f,
            )
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 22.dp, vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Top Language Pill
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                Box {
                    val langInteraction = remember { MutableInteractionSource() }
                    Row(
                        modifier = Modifier
                            .height(34.dp)
                            .tactilePress(langInteraction)
                            .clip(CircleShape)
                            .background(c.surface)
                            .border(0.5.dp, c.borderSubtle, CircleShape)
                            .clickable(interactionSource = langInteraction, indication = null) {
                                langMenuOpen = true
                            }
                            .padding(horizontal = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Language,
                            contentDescription = null,
                            tint = c.textSecondary,
                            modifier = Modifier.size(15.dp),
                        )
                        Text(
                            text = when (snapshot.language) {
                                "zh-CN" -> "简体中文"
                                "zh-TW" -> "繁體中文"
                                "en-US" -> "EN"
                                "ja-JP" -> "日本語"
                                else -> stringResource(R.string.lang_system_short)
                            },
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = c.textSecondary,
                        )
                    }
                    DropdownMenu(
                        expanded = langMenuOpen,
                        onDismissRequest = { langMenuOpen = false },
                    ) {
                        listOf(
                            "system" to stringResource(R.string.lang_system),
                            "zh-CN" to "简体中文",
                            "zh-TW" to "繁體中文",
                            "en-US" to "English",
                            "ja-JP" to "日本語",
                        ).forEach { (tag, label) ->
                            DropdownMenuItem(
                                text = { Text(label) },
                                onClick = {
                                    langMenuOpen = false
                                    scope.launch {
                                        repository.updateSettings(language = tag)
                                    }
                                },
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(26.dp))

            // Brand Mark
            Box(
                modifier = Modifier
                    .size(58.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(c.brandSoft)
                    .border(0.5.dp, c.brand.copy(alpha = 0.25f), RoundedCornerShape(16.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.VpnKey,
                    contentDescription = null,
                    tint = c.brand,
                    modifier = Modifier.size(28.dp),
                )
            }
            Spacer(Modifier.height(14.dp))
            Text(
                text = stringResource(R.string.app_name),
                color = c.textPrimary,
                fontSize = 26.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.52).sp,
            )
            Spacer(Modifier.height(4.dp))
            AnimatedContent(
                targetState = registerMode,
                transitionSpec = {
                    if (reduced) fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                    else fadeIn(tween(MotionTokens.QUICK_MS, easing = MotionTokens.EaseOutStrong)) togetherWith
                        fadeOut(tween(MotionTokens.EXIT_MS, easing = MotionTokens.EaseOutStrong))
                },
                label = "subtitleSwitch",
            ) { isReg ->
                Text(
                    text = if (isReg) stringResource(R.string.register_subtitle)
                    else stringResource(R.string.login_subtitle),
                    color = c.textSecondary,
                    fontSize = 13.5.sp,
                )
            }

            Spacer(Modifier.height(22.dp))

            // Staged Auth Progress Banner
            AnimatedVisibility(
                visible = stage.message.isNotBlank(),
                enter = fadeIn(tween(MotionTokens.QUICK_MS, easing = MotionTokens.EaseOutStrong)) + expandVertically(),
                exit = fadeOut(tween(MotionTokens.EXIT_MS)) + shrinkVertically(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 12.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(c.brandSoft)
                        .border(0.5.dp, c.brand.copy(alpha = 0.25f), RoundedCornerShape(10.dp))
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(15.dp),
                        strokeWidth = 2.dp,
                        color = c.brand,
                    )
                    Text(
                        text = stage.message,
                        color = c.brand,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }

            // Main Form Inset Card
            InsetGroupedCard {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    OutlinedTextField(
                        value = server,
                        onValueChange = { server = it },
                        label = { Text(stringResource(R.string.field_server)) },
                        placeholder = { Text("host:4433", fontSize = 14.sp) },
                        singleLine = true,
                        enabled = !busy,
                        colors = fieldColors,
                        shape = RoundedCornerShape(10.dp),
                        textStyle = TextStyle(fontSize = 15.sp),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    if (snapshot.serverHistory.isNotEmpty() && !registerMode) {
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            snapshot.serverHistory.take(4).forEach { host ->
                                val active = server == host
                                Row(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (active) c.brandSoft else c.subtle)
                                        .border(
                                            0.5.dp,
                                            if (active) c.brand.copy(alpha = 0.35f) else c.borderSubtle,
                                            RoundedCornerShape(8.dp),
                                        )
                                        .clickable(enabled = !busy) { server = host }
                                        .padding(start = 10.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    TabularMonoText(
                                        text = host,
                                        color = if (active) c.brand else c.textSecondary,
                                        style = TextStyle(fontSize = 12.sp),
                                        maxLines = 1,
                                    )
                                    Icon(
                                        imageVector = Icons.Rounded.Close,
                                        contentDescription = stringResource(R.string.common_delete),
                                        tint = c.textTertiary,
                                        modifier = Modifier
                                            .size(14.dp)
                                            .clickable(enabled = !busy) {
                                                scope.launch { repository.removeServerHistory(host) }
                                            },
                                    )
                                }
                            }
                        }
                    }

                    OutlinedTextField(
                        value = account,
                        onValueChange = { account = it },
                        label = { Text(stringResource(R.string.field_account)) },
                        singleLine = true,
                        enabled = !busy,
                        colors = fieldColors,
                        shape = RoundedCornerShape(10.dp),
                        textStyle = TextStyle(fontSize = 15.sp),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    OutlinedTextField(
                        value = password,
                        onValueChange = { password = it },
                        label = { Text(stringResource(R.string.field_password)) },
                        singleLine = true,
                        enabled = !busy,
                        colors = fieldColors,
                        shape = RoundedCornerShape(10.dp),
                        textStyle = TextStyle(fontSize = 15.sp),
                        visualTransformation = if (passwordVisible) VisualTransformation.None
                        else PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                        trailingIcon = {
                            IconButton(onClick = { passwordVisible = !passwordVisible }) {
                                Icon(
                                    imageVector = if (passwordVisible) Icons.Rounded.VisibilityOff
                                    else Icons.Rounded.Visibility,
                                    contentDescription = null,
                                    tint = c.textTertiary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )

                    AnimatedVisibility(visible = registerMode) {
                        OutlinedTextField(
                            value = activationCode,
                            onValueChange = { activationCode = it },
                            label = { Text(stringResource(R.string.field_activation_code)) },
                            singleLine = true,
                            enabled = !busy,
                            colors = fieldColors,
                            shape = RoundedCornerShape(10.dp),
                            textStyle = TextStyle(fontSize = 15.sp),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }

                    if (!registerMode) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.clickable(enabled = !busy) {
                                    rememberPassword = !rememberPassword
                                    if (!rememberPassword) autoLogin = false
                                },
                            ) {
                                Checkbox(
                                    checked = rememberPassword,
                                    onCheckedChange = {
                                        rememberPassword = it
                                        if (!it) autoLogin = false
                                    },
                                    enabled = !busy,
                                    colors = CheckboxDefaults.colors(checkedColor = c.brand),
                                )
                                Text(
                                    text = stringResource(R.string.login_remember_password),
                                    color = c.textSecondary,
                                    fontSize = 13.sp,
                                )
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.clickable(enabled = !busy) {
                                    autoLogin = !autoLogin
                                    if (autoLogin) rememberPassword = true
                                },
                            ) {
                                Checkbox(
                                    checked = autoLogin,
                                    onCheckedChange = {
                                        autoLogin = it
                                        if (it) rememberPassword = true
                                    },
                                    enabled = !busy,
                                    colors = CheckboxDefaults.colors(checkedColor = c.brand),
                                )
                                Text(
                                    text = stringResource(R.string.login_auto_login),
                                    color = c.textSecondary,
                                    fontSize = 13.sp,
                                )
                            }
                        }
                    }

                    PrimaryActionButton(
                        text = if (registerMode) stringResource(R.string.action_register)
                        else stringResource(R.string.action_login),
                        enabled = !busy,
                        loading = busy,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            if (!agreedTerms) {
                                repository.showToast(agreeRequiredText, ToastTone.ERROR)
                                return@PrimaryActionButton
                            }
                            busy = true
                            scope.launch {
                                if (registerMode) {
                                    val res = repository.register(server, account, password, activationCode)
                                    if (res.isSuccess) {
                                        registerMode = false
                                        activationCode = ""
                                        repository.showToast(regSuccessText, ToastTone.SUCCESS)
                                    }
                                } else {
                                    repository.login(server, account, password, rememberPassword, autoLogin)
                                }
                                busy = false
                            }
                        },
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        TextButton(
                            onClick = { registerMode = !registerMode },
                            enabled = !busy,
                        ) {
                            Text(
                                text = if (registerMode) stringResource(R.string.back_to_login)
                                else stringResource(R.string.go_to_register),
                                color = c.brand,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(14.dp))

            // Terms & Privacy Bar
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Checkbox(
                    checked = agreedTerms,
                    onCheckedChange = { agreedTerms = it },
                    colors = CheckboxDefaults.colors(checkedColor = c.brand),
                    modifier = Modifier.size(32.dp),
                )
                Spacer(Modifier.width(4.dp))
                Text(
                    text = stringResource(R.string.login_agree_prefix),
                    color = c.textTertiary,
                    fontSize = 12.sp,
                )
                Text(
                    text = termsTitle,
                    color = c.brand,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable { termsSheetTitle = termsTitle },
                )
                Text(" · ", color = c.textTertiary, fontSize = 12.sp)
                Text(
                    text = privacyTitle,
                    color = c.brand,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable { termsSheetTitle = privacyTitle },
                )
            }

            Spacer(Modifier.height(16.dp))
            TabularMonoText(
                text = snapshot.appVersion,
                color = c.textDisabled,
                style = TextStyle(fontSize = 12.sp),
            )
            Spacer(Modifier.height(12.dp))
        }
    }

    // First-connect Certificate Verification Bottom Sheet (clean Desktop CertTrustModal parity)
    pendingCert?.let { challenge ->
        CertTrustSheet(
            challenge = challenge,
            busy = busy,
            onCopy = { valStr ->
                clipboard.setText(AnnotatedString(valStr))
                repository.showToast(copiedText, ToastTone.SUCCESS)
            },
            onReject = { repository.rejectServerCertificate(challenge.server) },
            onTrust = {
                busy = true
                scope.launch {
                    val saved = repository.trustServerCertificate(challenge.server, challenge.spkiSha256)
                    if (saved.isSuccess) {
                        server = challenge.server
                        if (registerMode) {
                            val res = repository.register(challenge.server, account, password, activationCode)
                            if (res.isSuccess) {
                                registerMode = false
                                activationCode = ""
                                repository.showToast(regSuccessText, ToastTone.SUCCESS)
                            }
                        } else {
                            repository.login(challenge.server, account, password, rememberPassword, autoLogin)
                        }
                    }
                    busy = false
                }
            },
        )
    }

    // Force Update Bottom Sheet
    if (forceUpdateMsg != null) {
        ModalBottomSheet(
            onDismissRequest = { repository.clearForceUpdateNotice() },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(Icons.Rounded.SystemUpdate, contentDescription = null, tint = c.warning)
                    Text(
                        text = stringResource(R.string.update_title),
                        color = c.textPrimary,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                Text(
                    text = forceUpdateMsg ?: "",
                    color = c.textSecondary,
                    fontSize = 13.5.sp,
                )
                PrimaryActionButton(
                    text = stringResource(R.string.action_check_update),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        scope.launch {
                            repository.clearForceUpdateNotice()
                            repository.checkUpdate(server)
                        }
                    },
                )
                Spacer(Modifier.height(14.dp))
            }
        }
    }

    // Update Check Result Sheet (if triggered from Login force-update)
    updateCheck?.let { check ->
        UpdateSheet(
            check = check,
            onOpenRelease = { url -> runCatching { uriHandler.openUri(url) } },
            onDismiss = { repository.clearUpdateCheck() },
        )
    }

    // Terms / Privacy Sheet
    termsSheetTitle?.let { title ->
        ModalBottomSheet(
            onDismissRequest = { termsSheetTitle = null },
            containerColor = c.surface,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(title, color = c.textPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Text(
                    text = stringResource(R.string.login_doc_body),
                    color = c.textSecondary,
                    fontSize = 13.sp,
                    lineHeight = 19.sp,
                )
                Spacer(Modifier.height(16.dp))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CertTrustSheet(
    challenge: MobileCertChallenge,
    busy: Boolean,
    onCopy: (String) -> Unit,
    onReject: () -> Unit,
    onTrust: () -> Unit,
) {
    val c = LocalStannumColors.current
    ModalBottomSheet(
        onDismissRequest = onReject,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = c.surface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = stringResource(R.string.cert_trust_title),
                color = c.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
            )

            InsetGroupedCard {
                CertMetaRow(
                    label = stringResource(R.string.label_server),
                    value = buildString {
                        append(challenge.server)
                        if (challenge.serverName.isNotBlank()) append(" (${challenge.serverName})")
                    },
                )
                InsetDivider()
                CertMetaRow(label = "Subject", value = challenge.subject)
                InsetDivider()
                CertMetaRow(label = "Issuer", value = challenge.issuer)
                InsetDivider()
                CertMetaRow(label = stringResource(R.string.cert_validity), value = "${challenge.notBefore} → ${challenge.notAfter}")
                if (challenge.sans.isNotEmpty()) {
                    InsetDivider()
                    CertMetaRow(label = "SAN", value = challenge.sans.joinToString(", "))
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 11.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("SPKI SHA-256", color = c.textTertiary, fontSize = 12.sp)
                    TabularMonoText(
                        text = challenge.spkiSha256,
                        color = c.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = TextStyle(fontSize = 12.sp),
                        modifier = Modifier.weight(1f),
                    )
                    IconButton(
                        onClick = { onCopy(challenge.spkiSha256) },
                        modifier = Modifier.size(32.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.ContentCopy,
                            contentDescription = stringResource(R.string.common_copy),
                            tint = c.brand,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = onReject,
                    enabled = !busy,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.weight(1f).height(48.dp),
                ) {
                    Text(stringResource(R.string.cert_trust_reject), color = c.textSecondary)
                }
                PrimaryActionButton(
                    text = stringResource(R.string.cert_trust_confirm),
                    enabled = !busy,
                    loading = busy,
                    onClick = onTrust,
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(14.dp))
        }
    }
}

@Composable
private fun CertMetaRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top,
    ) {
        Text(label, color = c.textTertiary, fontSize = 12.sp, modifier = Modifier.padding(end = 10.dp))
        TabularMonoText(
            text = value,
            color = c.textPrimary,
            style = TextStyle(fontSize = 12.sp),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

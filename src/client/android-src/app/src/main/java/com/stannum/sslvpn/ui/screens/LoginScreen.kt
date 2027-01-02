package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Key
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopCheckbox
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopLinkButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.IconHoverTone
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.LoginBackdropCanvas
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.StannumTextField
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileCertChallenge
import uniffi.stannum_android_ffi.MobileException
import uniffi.stannum_android_ffi.MobileSnapshot

private enum class StatusSlotTone { INFO, ERROR, SUCCESS }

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
    var historyOpen by remember { mutableStateOf(false) }
    var docDialogTitle by remember { mutableStateOf<String?>(null) }

    var invalidField by remember { mutableStateOf("") }
    var localStatus by remember { mutableStateOf("") }
    var localStatusTone by remember { mutableStateOf(StatusSlotTone.INFO) }

    val pendingCert by repository.pendingCertChallenge.collectAsState()
    val forceUpdateMsg by repository.forceUpdateNotice.collectAsState()
    val updateCheck by repository.updateCheck.collectAsState()

    val errServerRequired = stringResource(R.string.login_err_server_required)
    val errAccountRequired = stringResource(R.string.login_err_account_required)
    val errPasswordRequired = stringResource(R.string.login_err_password_required)
    val errActivationRequired = stringResource(R.string.login_err_activation_required)
    val agreeRequiredText = stringResource(R.string.login_agree_required)
    val regSuccessText = stringResource(R.string.register_success_toast)
    val copiedText = stringResource(R.string.toast_copied)
    val termsTitle = stringResource(R.string.login_terms_title)
    val privacyTitle = stringResource(R.string.login_privacy_title)

    val statusText = when {
        stage.message.isNotBlank() -> stage.message
        localStatus.isNotBlank() -> localStatus
        else -> ""
    }
    val statusTone = if (stage.message.isNotBlank()) StatusSlotTone.INFO else localStatusTone
    val statusAlpha by animateFloatAsState(
        targetValue = if (statusText.isNotBlank()) 1f else 0f,
        animationSpec = tween(if (reduced) 0 else 160),
        label = "statusSlotAlpha",
    )

    fun clearFeedback() {
        invalidField = ""
        if (localStatusTone == StatusSlotTone.ERROR || localStatusTone == StatusSlotTone.INFO) {
            localStatus = ""
        }
    }

    Box(modifier = Modifier.fillMaxSize()) {
        // Authentic desktop LoginBackdrop.vue SVG ported to Canvas
        LoginBackdropCanvas(modifier = Modifier.fillMaxSize())

        Column(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Top Language Switcher Bar (mirrors .login-topbar)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box {
                    Row(
                        modifier = Modifier
                            .height(30.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .clickable { langMenuOpen = true }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Language,
                            contentDescription = null,
                            tint = c.textTertiary,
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
                        modifier = Modifier.background(c.surface),
                    ) {
                        listOf(
                            "system" to stringResource(R.string.lang_system),
                            "zh-CN" to "简体中文",
                            "zh-TW" to "繁體中文",
                            "en-US" to "English",
                            "ja-JP" to "日本語",
                        ).forEach { (tag, label) ->
                            DropdownMenuItem(
                                text = { Text(label, color = c.textPrimary, fontSize = 13.sp) },
                                onClick = {
                                    langMenuOpen = false
                                    scope.launch { repository.updateSettings(language = tag) }
                                },
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.weight(1f, fill = true))
            Spacer(Modifier.height(16.dp))

            // Clean typographic heading (matches LoginHeader.vue — zero icon box)
            AnimatedContent(
                targetState = registerMode,
                transitionSpec = {
                    if (reduced) fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                    else fadeIn(tween(MotionTokens.QUICK_MS)) togetherWith fadeOut(tween(MotionTokens.EXIT_MS))
                },
                label = "headingSwitch",
            ) { isReg ->
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = if (isReg) stringResource(R.string.register_title)
                        else stringResource(R.string.app_name),
                        color = c.textPrimary,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = (-0.48).sp,
                        textAlign = TextAlign.Center,
                    )
                    Text(
                        text = if (isReg) stringResource(R.string.register_subtitle)
                        else stringResource(R.string.login_subtitle),
                        color = c.textTertiary,
                        fontSize = 13.sp,
                        textAlign = TextAlign.Center,
                    )
                }
            }

            Spacer(Modifier.height(10.dp))

            // Reserved 34dp Status Bar Slot (Zero layout shift — matches LoginStatusBar.vue)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(34.dp)
                    .alpha(statusAlpha),
                contentAlignment = Alignment.Center,
            ) {
                if (statusText.isNotBlank()) {
                    val (bg, fg) = when (statusTone) {
                        StatusSlotTone.ERROR -> c.dangerBg to c.danger
                        StatusSlotTone.SUCCESS -> c.successBg to c.success
                        StatusSlotTone.INFO -> c.infoBg to c.brand
                    }
                    Row(
                        modifier = Modifier
                            .widthIn(max = 360.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(bg)
                            .padding(horizontal = 14.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        if (statusTone == StatusSlotTone.INFO && busy) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(12.dp),
                                strokeWidth = 1.6.dp,
                                color = fg,
                            )
                        }
                        Text(
                            text = statusText,
                            color = fg,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            Spacer(Modifier.height(8.dp))

            // Desktop-proportioned form wrapper (max 340dp)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 340.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // Inner .login-form-card (inputs ONLY, matches LoginForm.vue & RegisterForm.vue)
                StannumCard(cornerRadius = 14.dp) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(11.dp),
                    ) {
                        // Server field + ServerHistoryInput dropdown
                        Box(modifier = Modifier.fillMaxWidth()) {
                            StannumTextField(
                                value = server,
                                onValueChange = {
                                    server = it
                                    clearFeedback()
                                },
                                placeholder = stringResource(R.string.field_server),
                                enabled = !busy,
                                isError = invalidField == "server",
                                leadingIcon = Icons.Outlined.Public,
                                trailingContent = if (snapshot.serverHistory.isNotEmpty()) {
                                    {
                                        DesktopIconButton(
                                            icon = Icons.Outlined.KeyboardArrowDown,
                                            contentDescription = null,
                                            enabled = !busy,
                                            size = 24.dp,
                                            iconSize = 16.dp,
                                            onClick = { historyOpen = !historyOpen },
                                        )
                                    }
                                } else {
                                    null
                                },
                            )
                            DropdownMenu(
                                expanded = historyOpen && snapshot.serverHistory.isNotEmpty(),
                                onDismissRequest = { historyOpen = false },
                                modifier = Modifier
                                    .widthIn(min = 260.dp)
                                    .background(c.surface),
                            ) {
                                snapshot.serverHistory.forEach { host ->
                                    DropdownMenuItem(
                                        text = {
                                            Row(
                                                modifier = Modifier.fillMaxWidth(),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.SpaceBetween,
                                            ) {
                                                TabularMonoText(
                                                    text = host,
                                                    color = c.textPrimary,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                    style = TextStyle(fontSize = 13.sp),
                                                    modifier = Modifier.weight(1f).padding(end = 8.dp),
                                                )
                                                DesktopIconButton(
                                                    icon = Icons.Outlined.Close,
                                                    contentDescription = stringResource(R.string.common_delete),
                                                    hoverTone = IconHoverTone.DANGER,
                                                    size = 24.dp,
                                                    iconSize = 14.dp,
                                                    onClick = {
                                                        if (server.trim().equals(host, ignoreCase = true)) {
                                                            server = ""
                                                        }
                                                        scope.launch { repository.removeServerHistory(host) }
                                                    },
                                                )
                                            }
                                        },
                                        onClick = {
                                            server = host
                                            historyOpen = false
                                            clearFeedback()
                                        },
                                    )
                                }
                            }
                        }

                        // Account field
                        StannumTextField(
                            value = account,
                            onValueChange = {
                                account = it
                                clearFeedback()
                            },
                            placeholder = stringResource(R.string.field_account),
                            enabled = !busy,
                            isError = invalidField == "account",
                            leadingIcon = Icons.Outlined.Person,
                            trailingContent = if (account.isNotEmpty() && !busy) {
                                {
                                    DesktopIconButton(
                                        icon = Icons.Outlined.Close,
                                        contentDescription = null,
                                        size = 22.dp,
                                        iconSize = 13.dp,
                                        onClick = { account = "" },
                                    )
                                }
                            } else {
                                null
                            },
                        )

                        // Password field
                        StannumTextField(
                            value = password,
                            onValueChange = {
                                password = it
                                clearFeedback()
                            },
                            placeholder = stringResource(R.string.field_password),
                            enabled = !busy,
                            isError = invalidField == "password",
                            leadingIcon = Icons.Outlined.Lock,
                            visualTransformation = if (passwordVisible) VisualTransformation.None
                            else PasswordVisualTransformation(),
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                            trailingContent = {
                                DesktopIconButton(
                                    icon = if (passwordVisible) Icons.Outlined.VisibilityOff
                                    else Icons.Outlined.Visibility,
                                    contentDescription = null,
                                    size = 24.dp,
                                    iconSize = 15.dp,
                                    onClick = { passwordVisible = !passwordVisible },
                                )
                            },
                        )

                        // Activation code (Register mode only)
                        if (registerMode) {
                            StannumTextField(
                                value = activationCode,
                                onValueChange = {
                                    activationCode = it
                                    clearFeedback()
                                },
                                placeholder = stringResource(R.string.field_activation_code),
                                enabled = !busy,
                                isError = invalidField == "activationCode",
                                mono = true,
                                leadingIcon = Icons.Outlined.Key,
                            )
                        }
                    }
                }

                // Options row OUTSIDE card (mirrors .login-options-row / .register-meta-row)
                if (!registerMode) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 14.dp, start = 2.dp, end = 2.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                                modifier = Modifier.clickable(
                                    enabled = !busy,
                                    interactionSource = remember { MutableInteractionSource() },
                                    indication = null,
                                ) {
                                    rememberPassword = !rememberPassword
                                    if (!rememberPassword) autoLogin = false
                                },
                            ) {
                                DesktopCheckbox(
                                    checked = rememberPassword,
                                    enabled = !busy,
                                    onCheckedChange = {
                                        rememberPassword = it
                                        if (!it) autoLogin = false
                                    },
                                )
                                Text(
                                    text = stringResource(R.string.login_remember_password),
                                    color = c.textSecondary,
                                    fontSize = 12.5.sp,
                                )
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                                modifier = Modifier.clickable(
                                    enabled = !busy,
                                    interactionSource = remember { MutableInteractionSource() },
                                    indication = null,
                                ) {
                                    autoLogin = !autoLogin
                                    if (autoLogin) rememberPassword = true
                                },
                            ) {
                                DesktopCheckbox(
                                    checked = autoLogin,
                                    enabled = !busy,
                                    onCheckedChange = {
                                        autoLogin = it
                                        if (it) rememberPassword = true
                                    },
                                )
                                Text(
                                    text = stringResource(R.string.login_auto_login),
                                    color = c.textSecondary,
                                    fontSize = 12.5.sp,
                                )
                            }
                        }
                        DesktopLinkButton(
                            text = stringResource(R.string.go_to_register),
                            enabled = !busy,
                            onClick = {
                                clearFeedback()
                                registerMode = true
                            },
                        )
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 14.dp, end = 2.dp),
                        horizontalArrangement = Arrangement.End,
                    ) {
                        DesktopLinkButton(
                            text = stringResource(R.string.back_to_login),
                            enabled = !busy,
                            onClick = {
                                clearFeedback()
                                registerMode = false
                            },
                        )
                    }
                }

                // Full-width desktop submit button (42dp height, 10dp-ish radius)
                Spacer(Modifier.height(16.dp))
                DesktopPrimaryButton(
                    text = when {
                        busy && registerMode -> stringResource(R.string.register_submitting)
                        busy -> stringResource(R.string.login_submitting)
                        registerMode -> stringResource(R.string.action_register)
                        else -> stringResource(R.string.action_login)
                    },
                    enabled = !busy,
                    loading = busy,
                    height = 42.dp,
                    letterSpacingSp = 0.8f,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        when {
                            server.isBlank() -> {
                                invalidField = "server"
                                localStatus = errServerRequired
                                localStatusTone = StatusSlotTone.ERROR
                            }
                            account.isBlank() -> {
                                invalidField = "account"
                                localStatus = errAccountRequired
                                localStatusTone = StatusSlotTone.ERROR
                            }
                            password.isEmpty() -> {
                                invalidField = "password"
                                localStatus = errPasswordRequired
                                localStatusTone = StatusSlotTone.ERROR
                            }
                            registerMode && activationCode.isBlank() -> {
                                invalidField = "activationCode"
                                localStatus = errActivationRequired
                                localStatusTone = StatusSlotTone.ERROR
                            }
                            !agreedTerms -> {
                                invalidField = "agreement"
                                localStatus = agreeRequiredText
                                localStatusTone = StatusSlotTone.ERROR
                            }
                            else -> {
                                invalidField = ""
                                localStatus = ""
                                busy = true
                                scope.launch {
                                    if (registerMode) {
                                        val res = repository.register(server, account, password, activationCode)
                                        if (res.isSuccess) {
                                            registerMode = false
                                            activationCode = ""
                                            localStatus = regSuccessText
                                            localStatusTone = StatusSlotTone.SUCCESS
                                        } else {
                                            val err = res.exceptionOrNull()
                                            if (err !is MobileException.CertTrustRequired && err !is MobileException.ForceUpdateRequired) {
                                                val msg = err?.message.orEmpty().removePrefix("detail=").trim()
                                                if (msg.isNotBlank()) {
                                                    localStatus = msg
                                                    localStatusTone = StatusSlotTone.ERROR
                                                }
                                            }
                                        }
                                    } else {
                                        val res = repository.login(server, account, password, rememberPassword, autoLogin)
                                        if (res.isFailure) {
                                            val err = res.exceptionOrNull()
                                            if (err !is MobileException.CertTrustRequired && err !is MobileException.ForceUpdateRequired) {
                                                val msg = err?.message.orEmpty().removePrefix("detail=").trim()
                                                if (msg.isNotBlank()) {
                                                    localStatus = msg
                                                    localStatusTone = StatusSlotTone.ERROR
                                                }
                                            }
                                        }
                                    }
                                    busy = false
                                }
                            }
                        }
                    },
                )

                // Centered agreement bar (matches AgreementBar.vue)
                Row(
                    modifier = Modifier.padding(top = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    DesktopCheckbox(
                        checked = agreedTerms,
                        invalid = invalidField == "agreement",
                        onCheckedChange = {
                            agreedTerms = it
                            if (it) clearFeedback()
                        },
                    )
                    Text(
                        text = stringResource(R.string.login_agree_prefix),
                        color = c.textTertiary,
                        fontSize = 12.sp,
                    )
                    DesktopLinkButton(
                        text = termsTitle,
                        fontSize = 12f,
                        onClick = { docDialogTitle = termsTitle },
                    )
                    Text("·", color = c.textTertiary, fontSize = 12.sp)
                    DesktopLinkButton(
                        text = privacyTitle,
                        fontSize = 12f,
                        onClick = { docDialogTitle = privacyTitle },
                    )
                }
            }

            Spacer(Modifier.weight(1f, fill = true))
            Spacer(Modifier.height(16.dp))

            // Bottom pinned monospace version footer (mirrors .login-version)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(36.dp),
                contentAlignment = Alignment.Center,
            ) {
                TabularMonoText(
                    text = snapshot.appVersion,
                    color = c.textTertiary,
                    style = TextStyle(fontSize = 11.sp, letterSpacing = 0.2.sp),
                )
            }
        }
    }

    // First-connect Certificate Verification Dialog (exact CertTrustModal.vue parity)
    pendingCert?.let { challenge ->
        CertTrustDialog(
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
                                localStatus = regSuccessText
                                localStatusTone = StatusSlotTone.SUCCESS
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

    // Force Update Dialog
    if (forceUpdateMsg != null) {
        StannumDialog(
            title = stringResource(R.string.update_title),
            onDismiss = { repository.clearForceUpdateNotice() },
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = { repository.clearForceUpdateNotice() },
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.action_check_update),
                    compact = true,
                    onClick = {
                        scope.launch {
                            repository.clearForceUpdateNotice()
                            repository.checkUpdate(server)
                        }
                    },
                )
            },
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(c.warningBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Rounded.SystemUpdate, contentDescription = null, tint = c.warning, modifier = Modifier.size(18.dp))
                }
                Text(
                    text = forceUpdateMsg ?: "",
                    color = c.textPrimary,
                    fontSize = 13.5.sp,
                    lineHeight = 20.sp,
                )
            }
        }
    }

    // Update Check Result Dialog
    updateCheck?.let { check ->
        UpdateDialog(
            check = check,
            onOpenRelease = { url -> runCatching { uriHandler.openUri(url) } },
            onDismiss = { repository.clearUpdateCheck() },
        )
    }

    // Terms / Privacy Dialog
    docDialogTitle?.let { title ->
        StannumDialog(
            title = title,
            onDismiss = { docDialogTitle = null },
            footer = {
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = { docDialogTitle = null },
                )
            },
        ) {
            Text(
                text = stringResource(R.string.login_doc_body),
                color = c.textSecondary,
                fontSize = 13.sp,
                lineHeight = 20.sp,
            )
        }
    }
}

@Composable
private fun CertTrustDialog(
    challenge: MobileCertChallenge,
    busy: Boolean,
    onCopy: (String) -> Unit,
    onReject: () -> Unit,
    onTrust: () -> Unit,
) {
    val c = LocalStannumColors.current
    StannumDialog(
        title = stringResource(R.string.cert_trust_title),
        dismissible = !busy,
        onDismiss = onReject,
        maxWidth = 470.dp,
        footer = {
            DesktopSecondaryButton(
                text = stringResource(R.string.cert_trust_reject),
                enabled = !busy,
                compact = true,
                onClick = onReject,
            )
            DesktopPrimaryButton(
                text = stringResource(R.string.cert_trust_confirm),
                enabled = !busy,
                loading = busy,
                compact = true,
                onClick = onTrust,
            )
        },
    ) {
        StannumCard(cornerRadius = 10.dp) {
            Column(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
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
                CertMetaRow(
                    label = stringResource(R.string.cert_validity),
                    value = "${challenge.notBefore} → ${challenge.notAfter}",
                )
                if (challenge.sans.isNotEmpty()) {
                    InsetDivider()
                    CertMetaRow(label = "SAN", value = challenge.sans.joinToString(", "))
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "SPKI SHA-256",
                        color = c.textTertiary,
                        fontSize = 11.5.sp,
                        modifier = Modifier.padding(end = 8.dp),
                    )
                    Row(
                        modifier = Modifier.weight(1f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.End,
                    ) {
                        TabularMonoText(
                            text = challenge.spkiSha256,
                            color = c.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = TextStyle(fontSize = 11.sp),
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        Spacer(Modifier.width(4.dp))
                        DesktopIconButton(
                            icon = Icons.Outlined.ContentCopy,
                            contentDescription = stringResource(R.string.common_copy),
                            size = 26.dp,
                            iconSize = 14.dp,
                            onClick = { onCopy(challenge.spkiSha256) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun CertMetaRow(label: String, value: String) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            color = c.textTertiary,
            fontSize = 11.5.sp,
            modifier = Modifier.padding(end = 10.dp),
        )
        TabularMonoText(
            text = value,
            color = c.textPrimary,
            style = TextStyle(fontSize = 11.5.sp),
            modifier = Modifier.weight(1f),
        )
    }
}

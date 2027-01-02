package com.stannum.sslvpn.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.VpnKey
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileSnapshot

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun LoginScreen(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    repository: StannumRepository,
) {
    val scope = rememberCoroutineScope()
    var server by rememberSaveable { mutableStateOf(snapshot.serverAddress) }
    var account by rememberSaveable { mutableStateOf(snapshot.username) }
    var password by rememberSaveable { mutableStateOf("") }
    var activationCode by rememberSaveable { mutableStateOf("") }
    var rememberPassword by rememberSaveable { mutableStateOf(true) }
    var registerMode by rememberSaveable { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var registerDoneMsg by remember { mutableStateOf<String?>(null) }
    val pendingCert by repository.pendingCertChallenge.collectAsState()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(
            imageVector = Icons.Rounded.VpnKey,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(48.dp),
        )
        Spacer(Modifier.height(12.dp))
        Text(
            text = stringResource(R.string.app_name),
            style = MaterialTheme.typography.headlineMedium,
            fontWeight = FontWeight.SemiBold,
        )
        Text(
            text = if (registerMode) stringResource(R.string.register_subtitle) else stringResource(R.string.login_subtitle),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(24.dp))

        ElevatedCard(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (stage.message.isNotBlank()) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                        Text(stage.message, style = MaterialTheme.typography.bodySmall)
                    }
                }
                if (registerDoneMsg != null) {
                    Text(
                        text = registerDoneMsg!!,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.secondary,
                    )
                }

                OutlinedTextField(
                    value = server,
                    onValueChange = { server = it },
                    label = { Text(stringResource(R.string.field_server)) },
                    placeholder = { Text("host:4433") },
                    singleLine = true,
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth(),
                )

                if (snapshot.serverHistory.isNotEmpty() && !registerMode) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        snapshot.serverHistory.take(4).forEach { host ->
                            InputChip(
                                selected = server == host,
                                onClick = { server = host },
                                label = { Text(host) },
                                trailingIcon = {
                                    Icon(
                                        imageVector = Icons.Rounded.Close,
                                        contentDescription = null,
                                        modifier = Modifier.size(14.dp),
                                    )
                                },
                            )
                        }
                    }
                }

                OutlinedTextField(
                    value = account,
                    onValueChange = { account = it },
                    label = { Text(stringResource(R.string.field_account)) },
                    singleLine = true,
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth(),
                )

                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it },
                    label = { Text(stringResource(R.string.field_password)) },
                    singleLine = true,
                    enabled = !busy,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                    modifier = Modifier.fillMaxWidth(),
                )

                if (registerMode) {
                    OutlinedTextField(
                        value = activationCode,
                        onValueChange = { activationCode = it },
                        label = { Text(stringResource(R.string.field_activation_code)) },
                        singleLine = true,
                        enabled = !busy,
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = rememberPassword,
                            onCheckedChange = { rememberPassword = it },
                            enabled = !busy,
                        )
                        Text(stringResource(R.string.login_remember_password))
                    }
                }

                Button(
                    onClick = {
                        busy = true
                        registerDoneMsg = null
                        scope.launch {
                            if (registerMode) {
                                val res = repository.register(server, account, password, activationCode)
                                if (res.isSuccess) {
                                    registerMode = false
                                    activationCode = ""
                                    registerDoneMsg = "注册成功，请登录"
                                }
                            } else {
                                repository.login(server, account, password, rememberPassword)
                            }
                            busy = false
                        }
                    },
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                ) {
                    if (busy) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(18.dp),
                            strokeWidth = 2.dp,
                            color = MaterialTheme.colorScheme.onPrimary,
                        )
                    } else {
                        Text(
                            if (registerMode) stringResource(R.string.action_register)
                            else stringResource(R.string.action_login),
                        )
                    }
                }

                TextButton(
                    onClick = {
                        registerMode = !registerMode
                        registerDoneMsg = null
                    },
                    enabled = !busy,
                    modifier = Modifier.align(Alignment.End),
                ) {
                    Text(
                        if (registerMode) stringResource(R.string.back_to_login)
                        else stringResource(R.string.go_to_register),
                    )
                }
            }
        }
    }

    pendingCert?.let { challenge ->
        AlertDialog(
            onDismissRequest = { repository.rejectServerCertificate(challenge.server) },
            title = { Text(stringResource(R.string.cert_trust_title)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = "${challenge.server} (${challenge.serverName})\n${challenge.issuer}\n${challenge.notBefore} -> ${challenge.notAfter}\nSPKI: ${challenge.spkiSha256}",
                        style = MaterialTheme.typography.labelSmall,
                        fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace,
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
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
                                        registerDoneMsg = "注册成功，请登录"
                                    }
                                } else {
                                    repository.login(challenge.server, account, password, rememberPassword)
                                }
                            }
                            busy = false
                        }
                    },
                ) {
                    Text(stringResource(R.string.cert_trust_confirm))
                }
            },
            dismissButton = {
                TextButton(onClick = { repository.rejectServerCertificate(challenge.server) }) {
                    Text(stringResource(R.string.cert_trust_reject))
                }
            },
        )
    }
}

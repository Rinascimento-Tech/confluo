package it.farnararo.confluo.ui.components

import android.net.Uri
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import it.farnararo.confluo.data.PhotoSendQuality
import it.farnararo.confluo.ui.theme.ConfluoPrimary
import it.farnararo.confluo.ui.theme.ConfluoSurface
import it.farnararo.confluo.ui.theme.ConfluoTextPrimary
import it.farnararo.confluo.ui.theme.ConfluoTextSecondary

@Composable
fun ImageSendPreviewDialog(
    imageUri: Uri,
    initialQuality: PhotoSendQuality,
    onSend: (PhotoSendQuality) -> Unit,
    onDismiss: () -> Unit,
) {
    var quality by rememberSaveable { mutableStateOf(initialQuality) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = ConfluoSurface,
        title = { Text("Invia foto", color = ConfluoTextPrimary, fontWeight = FontWeight.Bold) },
        text = {
            Column {
                AsyncImage(
                    model = imageUri,
                    contentDescription = "Anteprima foto",
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 280.dp),
                )
                Spacer(modifier = Modifier.height(12.dp))
                PhotoSendQualityChips(selected = quality, onSelect = { quality = it })
            }
        },
        confirmButton = {
            TextButton(onClick = { onSend(quality) }) {
                Text("Invia", color = ConfluoPrimary, fontWeight = FontWeight.SemiBold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Annulla", color = ConfluoTextSecondary)
            }
        },
    )
}

package it.farnararo.confluo.ui

import it.farnararo.confluo.model.ScheduledMessage

internal fun scheduledMessageStatus(message: ScheduledMessage, formattedTime: String): String {
    val state = if (message.failed) "Non inviato" else "Programmato"
    return "$state · $formattedTime"
}

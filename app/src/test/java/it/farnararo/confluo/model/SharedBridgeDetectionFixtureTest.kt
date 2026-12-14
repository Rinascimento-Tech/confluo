package it.farnararo.confluo.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class SharedBridgeDetectionFixtureTest {

    @Serializable
    private data class FixtureBundle(
        @SerialName("network_detection") val networkDetection: List<NetworkCase>,
        @SerialName("bot_rooms") val botRooms: List<BotRoomCase>,
        @SerialName("whatsapp_status") val whatsappStatus: List<WhatsAppStatusCase>,
    )

    @Serializable
    private data class NetworkCase(
        val name: String,
        @SerialName("display_name") val displayName: String? = null,
        val topic: String? = null,
        @SerialName("canonical_alias") val canonicalAlias: String? = null,
        @SerialName("member_user_ids") val memberUserIds: List<String>,
        @SerialName("expected_network") val expectedNetwork: String,
    )

    @Serializable
    private data class BotRoomCase(
        val name: String,
        @SerialName("display_name") val displayName: String? = null,
        @SerialName("member_user_ids") val memberUserIds: List<String>,
        @SerialName("last_message") val lastMessage: String? = null,
        @SerialName("is_direct") val isDirect: Boolean,
        @SerialName("joined_members_count") val joinedMembersCount: Int? = null,
        @SerialName("expected_is_bot_room") val expectedIsBotRoom: Boolean,
    )

    @Serializable
    private data class WhatsAppStatusCase(
        val name: String,
        @SerialName("display_name") val displayName: String? = null,
        val topic: String? = null,
        @SerialName("canonical_alias") val canonicalAlias: String? = null,
        @SerialName("expected_is_whatsapp_status") val expectedIsWhatsAppStatus: Boolean,
    )

    private fun loadFixture(): FixtureBundle {
        val candidates = listOf(
            File("shared/test-fixtures/bridge_detection.json"),
            File("../shared/test-fixtures/bridge_detection.json"),
            File("../../shared/test-fixtures/bridge_detection.json"),
        )
        val file = candidates.firstOrNull { it.isFile }
            ?: error("Could not locate shared/test-fixtures/bridge_detection.json from ${File(".").absolutePath}")
        return Json { ignoreUnknownKeys = true }.decodeFromString(file.readText())
    }

    @Test
    fun `shared bridge detection fixtures match Android detector`() {
        val bundle = loadFixture()

        for (tc in bundle.networkDetection) {
            val actual = BridgeNetworkDetector.detectNetwork(
                displayName = tc.displayName,
                topic = tc.topic,
                canonicalAlias = tc.canonicalAlias,
                memberUserIds = tc.memberUserIds,
            )
            assertEquals("network_detection:${tc.name}", tc.expectedNetwork, actual.name)
        }

        for (tc in bundle.botRooms) {
            val actual = BridgeNetworkDetector.isBridgeBotRoom(
                displayName = tc.displayName,
                memberUserIds = tc.memberUserIds,
                lastMessage = tc.lastMessage,
                isDirect = tc.isDirect,
                joinedMembersCount = tc.joinedMembersCount,
            )
            assertEquals("bot_rooms:${tc.name}", tc.expectedIsBotRoom, actual)
        }

        for (tc in bundle.whatsappStatus) {
            val actual = BridgeNetworkDetector.isWhatsAppStatusRoom(
                rawName = tc.displayName,
                topic = tc.topic,
                canonicalAlias = tc.canonicalAlias,
            )
            assertEquals("whatsapp_status:${tc.name}", tc.expectedIsWhatsAppStatus, actual)
        }
    }
}

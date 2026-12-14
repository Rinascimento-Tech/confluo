use confluo_core::{BridgeNetwork, BridgeNetworkDetector};
use serde::Deserialize;

#[derive(Deserialize)]
struct FixtureBundle {
    network_detection: Vec<NetworkCase>,
    bot_rooms: Vec<BotRoomCase>,
    whatsapp_status: Vec<WhatsAppStatusCase>,
}

#[derive(Deserialize)]
struct NetworkCase {
    name: String,
    display_name: Option<String>,
    topic: Option<String>,
    canonical_alias: Option<String>,
    member_user_ids: Vec<String>,
    expected_network: String,
}

#[derive(Deserialize)]
struct BotRoomCase {
    name: String,
    display_name: Option<String>,
    member_user_ids: Vec<String>,
    last_message: Option<String>,
    is_direct: bool,
    joined_members_count: Option<u32>,
    expected_is_bot_room: bool,
}

#[derive(Deserialize)]
struct WhatsAppStatusCase {
    name: String,
    display_name: Option<String>,
    topic: Option<String>,
    canonical_alias: Option<String>,
    expected_is_whatsapp_status: bool,
}

fn parse_expected_network(code: &str) -> BridgeNetwork {
    match code {
        "WHATSAPP" => BridgeNetwork::WhatsApp,
        "TELEGRAM" => BridgeNetwork::Telegram,
        "SIGNAL" => BridgeNetwork::Signal,
        "INSTAGRAM" => BridgeNetwork::Instagram,
        "MESSENGER" => BridgeNetwork::Messenger,
        "DISCORD" => BridgeNetwork::Discord,
        "SLACK" => BridgeNetwork::Slack,
        "LINKEDIN" => BridgeNetwork::LinkedIn,
        "SUBITO" => BridgeNetwork::Subito,
        "VINTED" => BridgeNetwork::Vinted,
        "EBAY" => BridgeNetwork::Ebay,
        "AIRBNB" => BridgeNetwork::Airbnb,
        "WALLAPOP" => BridgeNetwork::Wallapop,
        "EMAIL" => BridgeNetwork::Email,
        "CLAUDE" => BridgeNetwork::Claude,
        "CHATGPT" => BridgeNetwork::ChatGpt,
        "MATRIX" => BridgeNetwork::Matrix,
        other => panic!("Unsupported expected_network in shared fixture: {other}"),
    }
}

#[test]
fn shared_bridge_detection_fixtures_match_linux_detector() {
    let raw = include_str!("../../../../shared/test-fixtures/bridge_detection.json");
    let bundle: FixtureBundle = serde_json::from_str(raw).expect("valid fixture JSON");

    for tc in bundle.network_detection {
        let actual = BridgeNetworkDetector::detect_network(
            tc.display_name.as_deref(),
            tc.topic.as_deref(),
            tc.canonical_alias.as_deref(),
            &tc.member_user_ids,
        );
        assert_eq!(
            actual,
            parse_expected_network(&tc.expected_network),
            "network_detection:{}",
            tc.name
        );
    }

    for tc in bundle.bot_rooms {
        let actual = BridgeNetworkDetector::is_bridge_bot_room(
            tc.display_name.as_deref(),
            &tc.member_user_ids,
            tc.last_message.as_deref(),
            tc.is_direct,
            tc.joined_members_count,
        );
        assert_eq!(actual, tc.expected_is_bot_room, "bot_rooms:{}", tc.name);
    }

    for tc in bundle.whatsapp_status {
        let actual = BridgeNetworkDetector::is_whatsapp_status_room(
            tc.display_name.as_deref(),
            tc.topic.as_deref(),
            tc.canonical_alias.as_deref(),
        );
        assert_eq!(
            actual, tc.expected_is_whatsapp_status,
            "whatsapp_status:{}",
            tc.name
        );
    }
}

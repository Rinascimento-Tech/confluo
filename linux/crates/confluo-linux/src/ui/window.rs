use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use confluo_core::models::{active_networks, filter_and_sort_rooms};
use confluo_core::{
    resolve_stt_base_url, BridgeNetwork, ChatMessage, ChatRoomSummary, InboxTab, MatrixError,
    MatrixSession, MessageKind, SessionCredentials, SyncStatus, UserSearchHit,
};
use gtk4::gdk;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::secret_store::SecretStore;
use crate::state::{AppContext, ComposerMode, PendingAttachment, UiEvent};
use crate::ui::bridges::BridgesView;
use crate::ui::login::LoginView;
use crate::ui::settings::SettingsView;
use crate::ui::{
    build_avatar_with_network, build_logo_image, build_network_pill, format_timestamp_ms,
    network_bg_class, network_dot_class,
};

const QUICK_BOT_COMMANDS: &[&str] = &["help", "login", "login-qr", "list-logins", "ping"];
const SESSION_REVOKED_MESSAGE: &str = "Sessione scaduta o revocata. Accedi di nuovo.";
const SESSION_EXPIRED_MESSAGE: &str = "Sessione scaduta. Accedi di nuovo per continuare.";

fn session_ended_event(creds: &SessionCredentials, soft_logout: bool) -> UiEvent {
    if soft_logout {
        return UiEvent::SessionEnded {
            message: SESSION_EXPIRED_MESSAGE.to_string(),
            homeserver: Some(creds.homeserver.clone()),
            user_id: Some(creds.user_id.clone()),
        };
    }
    UiEvent::SessionEnded {
        message: SESSION_REVOKED_MESSAGE.to_string(),
        homeserver: None,
        user_id: None,
    }
}

pub struct MainWindow {
    pub window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    root_stack: gtk4::Stack,
    login_view: LoginView,
    bridges_view: BridgesView,
    settings_view: SettingsView,
    section_stack: gtk4::Stack,
    rail_inbox_btn: gtk4::Button,
    rail_bridges_btn: gtk4::Button,
    rail_settings_btn: gtk4::Button,
    split_view: adw::NavigationSplitView,
    content_page: adw::NavigationPage,
    toggle_inbox_btn: gtk4::Button,
    is_narrow: Cell<bool>,
    user_collapsed_wide: Cell<bool>,
    chips_scroll: gtk4::ScrolledWindow,
    chips_box: gtk4::Box,
    rendered_chips_state: Rc<RefCell<(Vec<BridgeNetwork>, Option<BridgeNetwork>)>>,
    sync_banner: gtk4::Box,
    sync_banner_label: gtk4::Label,
    sync_dot: gtk4::Box,
    room_list: gtk4::ListBox,
    chat_room_title: gtk4::Label,
    chat_room_subtitle: gtk4::Label,
    chat_e2ee_badge: gtk4::Label,
    chat_incognito_badge: gtk4::Label,
    chat_mark_read_btn: gtk4::Button,
    chat_merge_btn: gtk4::Button,
    chat_net_pill_box: gtk4::Box,
    chat_avatar_box: gtk4::Box,
    messages_box: gtk4::Box,
    messages_scroll: gtk4::ScrolledWindow,
    chat_stack: gtk4::Stack,
    bot_commands_scroll: gtk4::ScrolledWindow,
    outgoing_network_scroll: gtk4::ScrolledWindow,
    outgoing_network_bar: gtk4::Box,
    context_banner: gtk4::Box,
    context_banner_label: gtk4::Label,
    attachment_banner: gtk4::Box,
    attachment_preview_box: gtk4::Box,
    attachment_title_label: gtk4::Label,
    attachment_meta_label: gtk4::Label,
    pending_attachment: Rc<RefCell<Option<PendingAttachment>>>,
    composer_view: gtk4::TextView,
    composer_channel_box: gtk4::Box,
    send_btn: gtk4::Button,
    search_results_list: Rc<RefCell<Option<gtk4::ListBox>>>,
    active_audio_player: Rc<RefCell<Option<gtk4::MediaFile>>>,
    ctx: AppContext,
}

impl MainWindow {
    pub fn build(app: &adw::Application, ctx: AppContext) -> Rc<Self> {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Confluo")
            .default_width(1220)
            .default_height(800)
            .width_request(360)
            .height_request(480)
            .build();

        {
            let ctx_close = ctx.clone();
            window.connect_close_request(move |win| {
                if ctx_close.data.lock().unwrap().settings.minimize_to_tray {
                    win.set_visible(false);
                    gtk4::glib::Propagation::Stop
                } else {
                    gtk4::glib::Propagation::Proceed
                }
            });
        }

        let toast_overlay = adw::ToastOverlay::new();
        let root_stack = gtk4::Stack::new();
        root_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        root_stack.set_hhomogeneous(false);
        root_stack.add_css_class("confluo-root");

        // 1. Login page
        let login_view = LoginView::new(ctx.clone());
        root_stack.add_named(&login_view.root, Some("login"));

        // 2. Main workspace (Navigation Rail + Section Stack)
        let workspace_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        workspace_row.set_hexpand(true);
        workspace_row.set_vexpand(true);

        // --- Navigation Rail ---
        let rail = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        rail.add_css_class("confluo-rail");
        rail.set_width_request(66);

        let rail_logo = build_logo_image(34);
        rail_logo.set_margin_bottom(10);
        rail.append(&rail_logo);

        let rail_inbox_btn = make_rail_button("mail-unread-symbolic", "Inbox", true);
        let rail_bridges_btn = make_rail_button("network-workgroup-symbolic", "Sorgenti", false);
        let rail_settings_btn = make_rail_button("emblem-system-symbolic", "Impostazioni", false);

        rail.append(&rail_inbox_btn);
        rail.append(&rail_bridges_btn);
        rail.append(&rail_settings_btn);

        let rail_spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        rail_spacer.set_vexpand(true);
        rail.append(&rail_spacer);

        let sync_dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        sync_dot.add_css_class("confluo-sync-dot");
        sync_dot.add_css_class("offline");
        sync_dot.set_halign(gtk4::Align::Center);
        sync_dot.set_margin_bottom(8);
        sync_dot.set_tooltip_text(Some("Disconnesso"));
        rail.append(&sync_dot);

        workspace_row.append(&rail);

        // --- Section Stack (Inbox+Chat | Bridges | Settings) ---
        let section_stack = gtk4::Stack::new();
        section_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        section_stack.set_hhomogeneous(false);
        section_stack.set_hexpand(true);
        section_stack.set_vexpand(true);

        // --- Inbox + Chat Split View (responsive & collapsible) ---
        let split_view = adw::NavigationSplitView::new();
        split_view.set_hexpand(true);
        split_view.set_vexpand(true);
        split_view.set_min_sidebar_width(240.0);
        split_view.set_max_sidebar_width(340.0);
        split_view.set_sidebar_width_fraction(0.30);
        split_view.set_show_content(false);

        // Inbox Pane
        let inbox_pane = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        inbox_pane.add_css_class("confluo-inbox-pane");
        inbox_pane.set_vexpand(true);

        // Inbox Top Header
        let inbox_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        inbox_top.set_margin_top(14);
        inbox_top.set_margin_start(14);
        inbox_top.set_margin_end(14);

        let inbox_title = gtk4::Label::new(Some("Inbox"));
        inbox_title.add_css_class("title-2");
        inbox_title.set_hexpand(true);
        inbox_title.set_halign(gtk4::Align::Start);

        let new_chat_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        new_chat_btn.set_tooltip_text(Some("Nuova chat"));
        new_chat_btn.add_css_class("circular");
        new_chat_btn.add_css_class("suggested-action");

        inbox_top.append(&inbox_title);
        inbox_top.append(&new_chat_btn);
        inbox_pane.append(&inbox_top);

        // Search entry (Ctrl+K)
        let search_entry = gtk4::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Cerca… (Ctrl+K)"));
        search_entry.set_width_chars(10);
        search_entry.add_css_class("confluo-search-entry");
        search_entry.set_margin_start(12);
        search_entry.set_margin_end(12);
        inbox_pane.append(&search_entry);

        // Segmented Tabs (Inbox | Non lette | Archivio)
        let seg_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        seg_box.add_css_class("confluo-seg-box");
        seg_box.set_homogeneous(true);
        seg_box.set_margin_start(12);
        seg_box.set_margin_end(12);

        let tab_inbox_btn = make_seg_button(InboxTab::Inbox.label(), true);
        let tab_unread_btn = make_seg_button(InboxTab::Unread.label(), false);
        let tab_archive_btn = make_seg_button(InboxTab::Archive.label(), false);
        seg_box.append(&tab_inbox_btn);
        seg_box.append(&tab_unread_btn);
        seg_box.append(&tab_archive_btn);
        inbox_pane.append(&seg_box);

        // Horizontal scrollable network filter chips (no ugly overlay scrollbar)
        let chips_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        chips_scroll.set_margin_start(12);
        chips_scroll.set_margin_end(12);
        attach_horizontal_wheel_scroll(&chips_scroll);

        let chips_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        chips_box.set_margin_top(2);
        chips_box.set_margin_bottom(2);
        chips_scroll.set_child(Some(&chips_box));
        chips_scroll.set_visible(false);
        inbox_pane.append(&chips_scroll);

        // Sync progress banner (initial Matrix sync or bridge source backfill)
        let sync_banner = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        sync_banner.add_css_class("confluo-context-banner");
        sync_banner.set_margin_start(12);
        sync_banner.set_margin_end(12);
        sync_banner.set_margin_top(4);
        sync_banner.set_margin_bottom(2);
        let sync_banner_spinner = gtk4::Spinner::new();
        sync_banner_spinner.set_spinning(true);
        let sync_banner_label = gtk4::Label::new(Some("Sincronizzazione in corso…"));
        sync_banner_label.add_css_class("confluo-caption");
        sync_banner_label.set_hexpand(true);
        sync_banner_label.set_halign(gtk4::Align::Start);
        sync_banner_label.set_wrap(true);
        sync_banner.append(&sync_banner_spinner);
        sync_banner.append(&sync_banner_label);
        sync_banner.set_visible(false);
        inbox_pane.append(&sync_banner);

        // Conversation List
        let room_list = gtk4::ListBox::new();
        room_list.add_css_class("confluo-room-list");
        room_list.set_selection_mode(gtk4::SelectionMode::Single);

        let rooms_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .build();
        rooms_scroll.set_child(Some(&room_list));
        inbox_pane.append(&rooms_scroll);

        let sidebar_page = adw::NavigationPage::new(&inbox_pane, "Inbox");
        split_view.set_sidebar(Some(&sidebar_page));

        // --- Chat Pane ---
        let chat_stack = gtk4::Stack::new();
        chat_stack.add_css_class("confluo-chat-pane");
        chat_stack.set_hexpand(true);
        chat_stack.set_vexpand(true);

        let empty_chat_page = adw::StatusPage::builder()
            .title("Seleziona una conversazione")
            .description("Scegli una chat dall'inbox oppure avvia una nuova conversazione.")
            .icon_name("mail-read-symbolic")
            .build();
        chat_stack.add_named(&empty_chat_page, Some("empty"));

        let chat_content_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        chat_content_box.set_hexpand(true);
        chat_content_box.set_vexpand(true);

        // Chat HeaderBar
        let chat_header = adw::HeaderBar::new();
        chat_header.add_css_class("confluo-chat-header");
        chat_header.set_show_end_title_buttons(false);
        chat_header.set_show_start_title_buttons(false);
        chat_header.set_centering_policy(adw::CenteringPolicy::Loose);

        let toggle_inbox_btn = gtk4::Button::from_icon_name("sidebar-show-symbolic");
        toggle_inbox_btn.set_tooltip_text(Some("Mostra/Nascondi inbox (Ctrl+B)"));
        toggle_inbox_btn.add_css_class("flat");
        chat_header.pack_start(&toggle_inbox_btn);

        let chat_header_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        chat_header_box.set_valign(gtk4::Align::Center);
        chat_header_box.set_hexpand(true);
        let chat_avatar_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        let chat_title_col = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
        chat_title_col.set_hexpand(true);

        let title_top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        title_top_row.set_hexpand(true);
        let chat_room_title = gtk4::Label::new(Some(""));
        chat_room_title.add_css_class("heading");
        chat_room_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        chat_room_title.set_width_chars(1);
        chat_room_title.set_halign(gtk4::Align::Start);
        let chat_net_pill_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        title_top_row.append(&chat_room_title);
        title_top_row.append(&chat_net_pill_box);

        let chat_room_subtitle = gtk4::Label::new(Some(""));
        chat_room_subtitle.add_css_class("confluo-caption");
        chat_room_subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        chat_room_subtitle.set_width_chars(1);
        chat_room_subtitle.set_halign(gtk4::Align::Start);

        chat_title_col.append(&title_top_row);
        chat_title_col.append(&chat_room_subtitle);

        chat_header_box.append(&chat_avatar_box);
        chat_header_box.append(&chat_title_col);
        chat_header.set_title_widget(Some(&chat_header_box));

        let chat_e2ee_badge = gtk4::Label::new(Some("🔒"));
        chat_e2ee_badge.add_css_class("confluo-e2ee-badge");
        chat_e2ee_badge.set_tooltip_text(Some("Crittografia end-to-end attiva"));
        chat_e2ee_badge.set_visible(false);
        chat_header.pack_end(&chat_e2ee_badge);

        let chat_incognito_badge = gtk4::Label::new(Some("🕶"));
        chat_incognito_badge.add_css_class("confluo-e2ee-badge");
        chat_incognito_badge.set_tooltip_text(Some("Modalità incognito"));
        chat_incognito_badge.set_visible(false);
        chat_header.pack_end(&chat_incognito_badge);

        let chat_mark_read_btn = gtk4::Button::from_icon_name("mail-read-symbolic");
        chat_mark_read_btn.add_css_class("flat");
        chat_mark_read_btn.set_tooltip_text(Some("Segna come letta"));
        chat_mark_read_btn.set_visible(false);
        chat_header.pack_end(&chat_mark_read_btn);

        let chat_merge_btn = gtk4::Button::from_icon_name("insert-link-symbolic");
        chat_merge_btn.add_css_class("flat");
        chat_merge_btn.set_tooltip_text(Some("Unisci o gestisci chat unificata"));
        chat_merge_btn.set_visible(false);
        chat_header.pack_end(&chat_merge_btn);

        let load_more_btn = gtk4::Button::from_icon_name("go-up-symbolic");
        load_more_btn.set_tooltip_text(Some("Carica messaggi precedenti"));
        load_more_btn.add_css_class("flat");
        chat_header.pack_end(&load_more_btn);

        chat_content_box.append(&chat_header);

        // Messages list
        let messages_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .build();
        let messages_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        messages_box.set_margin_top(16);
        messages_box.set_margin_bottom(16);
        messages_box.set_margin_start(18);
        messages_box.set_margin_end(18);
        messages_scroll.set_child(Some(&messages_box));
        chat_content_box.append(&messages_scroll);

        // Quick-command chips for bridge bot rooms
        let bot_commands_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        bot_commands_scroll.set_margin_start(16);
        bot_commands_scroll.set_margin_end(16);
        bot_commands_scroll.set_margin_bottom(6);
        bot_commands_scroll.set_visible(false);
        attach_horizontal_wheel_scroll(&bot_commands_scroll);
        let bot_commands_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        bot_commands_scroll.set_child(Some(&bot_commands_bar));
        chat_content_box.append(&bot_commands_scroll);

        // Reply / Edit context banner
        let context_banner = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        context_banner.add_css_class("confluo-context-banner");
        context_banner.set_visible(false);
        let context_banner_label = gtk4::Label::new(None);
        context_banner_label.set_hexpand(true);
        context_banner_label.set_halign(gtk4::Align::Start);
        context_banner_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let cancel_context_btn = gtk4::Button::from_icon_name("window-close-symbolic");
        cancel_context_btn.add_css_class("flat");
        context_banner.append(&context_banner_label);
        context_banner.append(&cancel_context_btn);
        chat_content_box.append(&context_banner);

        // Pending attachment preview banner (Ctrl+V / drag & drop / file picker)
        let attachment_banner = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        attachment_banner.add_css_class("confluo-context-banner");
        attachment_banner.set_margin_top(6);
        attachment_banner.set_visible(false);
        let attachment_preview_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        attachment_preview_box.set_valign(gtk4::Align::Center);
        let attachment_info_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        attachment_info_box.set_hexpand(true);
        attachment_info_box.set_valign(gtk4::Align::Center);
        let attachment_title_label = gtk4::Label::new(None);
        attachment_title_label.set_halign(gtk4::Align::Start);
        attachment_title_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        attachment_title_label.add_css_class("heading");
        let attachment_meta_label = gtk4::Label::new(None);
        attachment_meta_label.set_halign(gtk4::Align::Start);
        attachment_meta_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        attachment_meta_label.add_css_class("confluo-caption");
        attachment_info_box.append(&attachment_title_label);
        attachment_info_box.append(&attachment_meta_label);
        let cancel_attachment_btn = gtk4::Button::from_icon_name("window-close-symbolic");
        cancel_attachment_btn.set_tooltip_text(Some("Rimuovi allegato (Esc)"));
        cancel_attachment_btn.add_css_class("flat");
        cancel_attachment_btn.set_valign(gtk4::Align::Center);
        attachment_banner.append(&attachment_preview_box);
        attachment_banner.append(&attachment_info_box);
        attachment_banner.append(&cancel_attachment_btn);
        chat_content_box.append(&attachment_banner);

        // Outgoing network switcher bar for merged chats
        let outgoing_network_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        outgoing_network_scroll.set_margin_top(6);
        outgoing_network_scroll.set_margin_start(16);
        outgoing_network_scroll.set_margin_end(16);
        outgoing_network_scroll.set_visible(false);
        attach_horizontal_wheel_scroll(&outgoing_network_scroll);
        let outgoing_network_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        outgoing_network_scroll.set_child(Some(&outgoing_network_bar));
        chat_content_box.append(&outgoing_network_scroll);

        // Floating composer shell
        let composer_shell = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        composer_shell.add_css_class("confluo-composer-shell");
        composer_shell.set_valign(gtk4::Align::End);

        let attach_btn = gtk4::Button::from_icon_name("mail-attachment-symbolic");
        attach_btn.set_tooltip_text(Some("Allega file"));
        attach_btn.add_css_class("flat");
        attach_btn.set_valign(gtk4::Align::End);

        let composer_view = gtk4::TextView::new();
        composer_view.add_css_class("confluo-composer-text");
        composer_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        composer_view.set_hexpand(true);
        composer_view.set_top_margin(6);
        composer_view.set_bottom_margin(6);
        composer_view.set_left_margin(4);
        composer_view.set_right_margin(4);

        let composer_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .max_content_height(120)
            .propagate_natural_height(true)
            .hexpand(true)
            .build();
        composer_scroll.set_child(Some(&composer_view));

        let composer_channel_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        composer_channel_box.set_valign(gtk4::Align::Center);
        composer_channel_box.set_visible(false);

        let send_btn = gtk4::Button::from_icon_name("paper-plane-symbolic");
        send_btn.set_tooltip_text(Some("Invia (Invio)"));
        send_btn.add_css_class("confluo-send-btn");
        send_btn.set_valign(gtk4::Align::End);

        composer_shell.append(&attach_btn);
        composer_shell.append(&composer_scroll);
        composer_shell.append(&composer_channel_box);
        composer_shell.append(&send_btn);
        chat_content_box.append(&composer_shell);

        chat_stack.add_named(&chat_content_box, Some("chat"));
        chat_stack.set_visible_child_name("empty");

        let content_page = adw::NavigationPage::new(&chat_stack, "Chat");
        content_page.set_can_pop(false);
        split_view.set_content(Some(&content_page));
        section_stack.add_named(&split_view, Some("inbox"));

        // --- Bridges View ---
        let bridges_view = BridgesView::new(ctx.clone());
        section_stack.add_named(&bridges_view.root, Some("bridges"));

        // --- Settings View ---
        let settings_view = SettingsView::new(ctx.clone());
        section_stack.add_named(&settings_view.root, Some("settings"));

        workspace_row.append(&section_stack);
        root_stack.add_named(&workspace_row, Some("main"));
        root_stack.set_visible_child_name("login");

        toast_overlay.set_child(Some(&root_stack));
        window.set_content(Some(&toast_overlay));

        let mw = Rc::new(Self {
            window: window.clone(),
            toast_overlay,
            root_stack,
            login_view,
            bridges_view,
            settings_view,
            section_stack,
            rail_inbox_btn: rail_inbox_btn.clone(),
            rail_bridges_btn: rail_bridges_btn.clone(),
            rail_settings_btn: rail_settings_btn.clone(),
            split_view: split_view.clone(),
            content_page,
            toggle_inbox_btn: toggle_inbox_btn.clone(),
            is_narrow: Cell::new(false),
            user_collapsed_wide: Cell::new(false),
            chips_scroll,
            chips_box,
            rendered_chips_state: Rc::new(RefCell::new((Vec::new(), None))),
            sync_banner,
            sync_banner_label,
            sync_dot,
            room_list: room_list.clone(),
            chat_room_title,
            chat_room_subtitle,
            chat_e2ee_badge,
            chat_incognito_badge,
            chat_mark_read_btn,
            chat_merge_btn,
            chat_net_pill_box,
            chat_avatar_box,
            messages_box,
            messages_scroll,
            chat_stack,
            bot_commands_scroll,
            outgoing_network_scroll,
            outgoing_network_bar: outgoing_network_bar.clone(),
            context_banner: context_banner.clone(),
            context_banner_label,
            attachment_banner: attachment_banner.clone(),
            attachment_preview_box,
            attachment_title_label,
            attachment_meta_label,
            pending_attachment: Rc::new(RefCell::new(None)),
            composer_view: composer_view.clone(),
            composer_channel_box,
            send_btn: send_btn.clone(),
            search_results_list: Rc::new(RefCell::new(None)),
            active_audio_player: Rc::new(RefCell::new(None)),
            ctx: ctx.clone(),
        });

        // Periodically refresh sync progress banner & bridge cards so spinners clear once backfill settles
        {
            let mw_timer = mw.clone();
            gtk4::glib::timeout_add_seconds_local(3, move || {
                if mw_timer.sync_banner.is_visible() {
                    mw_timer.update_sync_banner();
                    mw_timer.bridges_view.on_sync_updated();
                }
                gtk4::glib::ControlFlow::Continue
            });
        }

        // Populate quick bot command chips
        for &cmd in QUICK_BOT_COMMANDS {
            let chip = gtk4::Button::with_label(cmd);
            chip.add_css_class("confluo-cmd-chip");
            let mw_ref = mw.clone();
            let cmd_str = cmd.to_string();
            chip.connect_clicked(move |_| {
                mw_ref.send_plain_text(&cmd_str);
            });
            bot_commands_bar.append(&chip);
        }

        // Responsive breakpoint: collapse inbox + chat to single-pane on narrow windows
        {
            let narrow_bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                820.0,
                adw::LengthUnit::Sp,
            ));
            let mw_apply = mw.clone();
            narrow_bp.connect_apply(move |_| {
                mw_apply.is_narrow.set(true);
                mw_apply.sync_split_layout();
            });
            let mw_unapply = mw.clone();
            narrow_bp.connect_unapply(move |_| {
                mw_unapply.is_narrow.set(false);
                mw_unapply.sync_split_layout();
            });
            window.add_breakpoint(narrow_bp);
        }

        // Rail navigation signals
        {
            let mw_ref = mw.clone();
            mw.chat_mark_read_btn.connect_clicked(move |_| {
                mw_ref.mark_active_room_read_explicitly();
            });
        }
        {
            let mw_ref = mw.clone();
            mw.chat_merge_btn.connect_clicked(move |_| {
                mw_ref.open_merge_dialog();
            });
        }
        {
            let mw_ref = mw.clone();
            rail_inbox_btn.connect_clicked(move |_| {
                if mw_ref.section_stack.visible_child_name().as_deref() == Some("inbox") {
                    mw_ref.toggle_inbox_pane();
                } else {
                    mw_ref.switch_section("inbox");
                    mw_ref.show_inbox_pane();
                }
            });
        }
        {
            let mw_ref = mw.clone();
            toggle_inbox_btn.connect_clicked(move |_| mw_ref.toggle_inbox_pane());
        }
        {
            let mw_ref = mw.clone();
            rail_bridges_btn.connect_clicked(move |_| {
                mw_ref.bridges_view.refresh();
                mw_ref.switch_section("bridges");
            });
        }
        {
            let mw_ref = mw.clone();
            rail_settings_btn.connect_clicked(move |_| {
                mw_ref.settings_view.refresh(&mw_ref.ctx);
                mw_ref.switch_section("settings");
            });
        }

        // Global shortcuts: Ctrl+K (search), Ctrl+B (toggle inbox sidebar)
        {
            let key_ctrl = gtk4::EventControllerKey::new();
            let search_ref = search_entry.clone();
            let mw_ref = mw.clone();
            key_ctrl.connect_key_pressed(move |_ctrl, key, _code, state| {
                if state.contains(gdk::ModifierType::CONTROL_MASK) {
                    if key == gdk::Key::k || key == gdk::Key::K {
                        mw_ref.switch_section("inbox");
                        mw_ref.show_inbox_pane();
                        search_ref.grab_focus();
                        return gtk4::glib::Propagation::Stop;
                    }
                    if key == gdk::Key::b || key == gdk::Key::B {
                        mw_ref.switch_section("inbox");
                        mw_ref.toggle_inbox_pane();
                        return gtk4::glib::Propagation::Stop;
                    }
                }
                gtk4::glib::Propagation::Proceed
            });
            window.add_controller(key_ctrl);
        }

        // Search entry live filter
        {
            let mw_ref = mw.clone();
            search_entry.connect_search_changed(move |entry| {
                mw_ref.ctx.data.lock().unwrap().search_query = entry.text().to_string();
                mw_ref.render_room_list();
            });
        }

        // Segmented tabs
        let seg_btns = vec![
            (InboxTab::Inbox, tab_inbox_btn),
            (InboxTab::Unread, tab_unread_btn),
            (InboxTab::Archive, tab_archive_btn),
        ];
        for (tab, btn) in &seg_btns {
            let tab = *tab;
            let all_btns = seg_btns.clone();
            let mw_ref = mw.clone();
            btn.connect_clicked(move |_| {
                for (t, b) in &all_btns {
                    if *t == tab {
                        b.add_css_class("active");
                    } else {
                        b.remove_css_class("active");
                    }
                }
                mw_ref.ctx.data.lock().unwrap().active_tab = tab;
                mw_ref.render_room_list();
            });
        }

        // New Chat dialog
        {
            let mw_ref = mw.clone();
            new_chat_btn.connect_clicked(move |_| {
                mw_ref.open_new_chat_dialog();
            });
        }

        // Cancel reply/edit banner
        {
            let mw_ref = mw.clone();
            cancel_context_btn.connect_clicked(move |_| {
                mw_ref.set_composer_mode(ComposerMode::Normal);
            });
        }

        {
            let mw_ref = mw.clone();
            cancel_attachment_btn.connect_clicked(move |_| mw_ref.clear_pending_attachment());
        }

        // Send button & Enter / Shift+Enter / Esc / Ctrl+V media paste in composer
        {
            let mw_ref = mw.clone();
            send_btn.connect_clicked(move |_| mw_ref.submit_composer());
        }
        {
            let key_ctrl = gtk4::EventControllerKey::new();
            let mw_ref = mw.clone();
            key_ctrl.connect_key_pressed(move |_ctrl, key, _code, state| {
                if (key == gdk::Key::Return || key == gdk::Key::KP_Enter)
                    && !state.contains(gdk::ModifierType::SHIFT_MASK)
                {
                    mw_ref.submit_composer();
                    return gtk4::glib::Propagation::Stop;
                }
                if key == gdk::Key::Escape {
                    if mw_ref.pending_attachment.borrow().is_some() {
                        mw_ref.clear_pending_attachment();
                        return gtk4::glib::Propagation::Stop;
                    }
                    let in_special_mode = !matches!(
                        mw_ref.ctx.data.lock().unwrap().composer_mode,
                        ComposerMode::Normal
                    );
                    if in_special_mode {
                        mw_ref.set_composer_mode(ComposerMode::Normal);
                        return gtk4::glib::Propagation::Stop;
                    }
                }
                if state.contains(gdk::ModifierType::CONTROL_MASK)
                    && (key == gdk::Key::v || key == gdk::Key::V)
                    && mw_ref.try_paste_clipboard_media()
                {
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
            composer_view.add_controller(key_ctrl);
        }
        {
            let mw_ref = mw.clone();
            composer_view.connect_paste_clipboard(move |tv| {
                if mw_ref.try_paste_clipboard_media() {
                    tv.stop_signal_emission_by_name("paste-clipboard");
                }
            });
        }
        {
            let drop_target = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
            let mw_ref = mw.clone();
            drop_target.connect_drop(move |_target, value, _x, _y| {
                if let Ok(file_list) = value.get::<gdk::FileList>() {
                    let paths: Vec<std::path::PathBuf> = file_list
                        .files()
                        .into_iter()
                        .filter_map(|f| f.path())
                        .collect();
                    if paths.len() == 1 {
                        mw_ref.stage_file_path(paths[0].clone());
                        return true;
                    }
                    let mut sent_any = false;
                    for path in paths {
                        mw_ref.send_file_path(path);
                        sent_any = true;
                    }
                    return sent_any;
                }
                false
            });
            chat_content_box.add_controller(drop_target);
        }

        // Attachment file chooser
        {
            let mw_ref = mw.clone();
            attach_btn.connect_clicked(move |_| mw_ref.open_file_attachment_dialog());
        }

        // Load older messages pagination
        {
            let mw_ref = mw.clone();
            load_more_btn.connect_clicked(move |_| mw_ref.paginate_current_room());
        }

        // Try restoring saved session from Secret Service on startup
        {
            let ctx_boot = ctx.clone();
            ctx.runtime.spawn(async move {
                let creds = SecretStore::load_session().await;
                ctx_boot.emit(UiEvent::SessionRestored(creds));
            });
        }

        mw
    }

    pub fn handle_event(self: &Rc<Self>, event: UiEvent, app: &adw::Application) {
        match event {
            UiEvent::SessionRestored(Some(creds)) | UiEvent::LoginSucceeded(creds) => {
                self.login_view.reset_loading();
                {
                    let mut data = self.ctx.data.lock().unwrap();
                    data.credentials = Some(creds.clone());
                    data.sync_status = SyncStatus::Connecting;
                }
                self.root_stack.set_visible_child_name("main");
                self.update_sync_indicator(SyncStatus::Connecting);
                self.settings_view.refresh(&self.ctx);
                self.start_sync_loop(creds);
            }
            UiEvent::SessionRestored(None) => {
                self.root_stack.set_visible_child_name("login");
            }
            UiEvent::LoginFailed(msg) => {
                self.login_view.set_error(&msg);
            }
            UiEvent::SyncStatusChanged(status) => {
                self.ctx.data.lock().unwrap().sync_status = status;
                self.update_sync_indicator(status);
                self.update_sync_banner();
                self.settings_view.refresh(&self.ctx);
            }
            UiEvent::SyncBatchReceived(batch) => {
                let (outcome, notify_enabled, orphan_cleanups) = {
                    let mut data = self.ctx.data.lock().unwrap();
                    let outcome = data.apply_sync_batch(batch);
                    let mut cleanups = Vec::new();
                    for net in data.networks_with_orphaned_logout_chats() {
                        data.disconnected_networks.insert(net);
                        let (to_leave, cleanup_gen) = data.clear_network_chats(net);
                        if !to_leave.is_empty() {
                            if let Some(creds) = data.credentials.clone() {
                                cleanups.push((net, to_leave, cleanup_gen, creds, data.sync_generation));
                            }
                        }
                    }
                    (outcome, data.settings.notifications_enabled, cleanups)
                };
                let had_orphan_cleanups = !orphan_cleanups.is_empty();
                for (net, rooms_to_leave, cleanup_gen, creds, gen) in orphan_cleanups {
                    let ctx_bg = self.ctx.clone();
                    self.ctx.runtime.spawn(async move {
                        for rid in rooms_to_leave {
                            {
                                let data = ctx_bg.data.lock().unwrap();
                                if data.sync_generation != gen
                                    || data.bridge_cleanup_generation.get(&net).copied()
                                        != Some(cleanup_gen)
                                {
                                    break;
                                }
                            }
                            match ctx_bg.matrix.leave_room(&creds, &rid).await {
                                Ok(()) => {
                                    if let Err(err) = ctx_bg.matrix.forget_room(&creds, &rid).await {
                                        tracing::debug!("forget_room failed for {rid}: {err}");
                                    }
                                }
                                Err(err) => {
                                    tracing::debug!("leave_room failed for {rid}: {err}");
                                }
                            }
                            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                        }
                    });
                }
                if outcome.room_list_changed || had_orphan_cleanups {
                    self.render_room_list();
                }
                if outcome.active_chat_changed || had_orphan_cleanups {
                    self.render_active_chat_with_scroll(outcome.active_chat_has_new_messages);
                }
                self.bridges_view.on_sync_updated();
                self.update_sync_banner();
                if notify_enabled {
                    for (room_id, title, body) in outcome.notifications {
                        let notif = gio::Notification::new(&title);
                        notif.set_body(Some(&body));
                        app.send_notification(Some(&room_id), &notif);
                    }
                }
            }
            UiEvent::OlderMessagesLoaded {
                room_id,
                mut messages,
                prev_batch,
            } => {
                let (was_active, old_upper, old_value, was_at_bottom) = {
                    let data = self.ctx.data.lock().unwrap();
                    let active = data.is_room_in_active_selection(&room_id);
                    let adj = self.messages_scroll.vadjustment();
                    let upper = adj.upper();
                    let page = adj.page_size();
                    let val = adj.value();
                    let at_bottom = upper <= page + 1.0 || (val + page) >= (upper - 24.0);
                    (active, upper, val, at_bottom)
                };
                {
                    let mut data = self.ctx.data.lock().unwrap();
                    let prev_existing = data.prev_batches.get(&room_id).cloned();
                    match prev_batch {
                        Some(pb) if !pb.is_empty() && Some(&pb) != prev_existing.as_ref() => {
                            data.prev_batches.insert(room_id.clone(), pb);
                        }
                        _ => {
                            data.prev_batches.remove(&room_id);
                        }
                    }
                    {
                        let entry = data.timelines.entry(room_id.clone()).or_default();
                        for msg in messages.drain(..) {
                            if !entry
                                .iter()
                                .any(|e| e.event_id.is_some() && e.event_id == msg.event_id)
                            {
                                entry.push(msg);
                            }
                        }
                        entry.sort_by_key(|m| m.timestamp_ms);
                    }
                    data.refresh_own_bridge_ghosts();
                    data.apply_read_receipts_for_room(&room_id);
                }
                if was_active {
                    if was_at_bottom {
                        self.render_active_chat_with_scroll(true);
                    } else {
                        self.render_active_chat_with_scroll(false);
                        let scroll = self.messages_scroll.clone();
                        gtk4::glib::idle_add_local_once(move || {
                            let adj = scroll.vadjustment();
                            let delta = (adj.upper() - old_upper).max(0.0);
                            adj.set_value(old_value + delta);
                        });
                    }
                }
            }
            UiEvent::UserSearchResults(hits) => {
                if let Some(ref list) = *self.search_results_list.borrow() {
                    self.populate_user_search_results(list, hits);
                }
            }
            UiEvent::RoomOpened(room_id) => {
                self.switch_section("inbox");
                self.select_room(&room_id);
            }
            UiEvent::ErrorToast(msg) | UiEvent::InfoToast(msg) => {
                let toast = adw::Toast::new(&msg);
                self.toast_overlay.add_toast(toast);
            }
            UiEvent::StageAttachment(att) => {
                self.stage_pending_attachment(att);
            }
            UiEvent::TranscriptionReady { event_id, text } => {
                {
                    let mut data = self.ctx.data.lock().unwrap();
                    data.transcribing_events.remove(&event_id);
                    data.transcription_errors.remove(&event_id);
                    data.transcriptions.insert(event_id, text);
                }
                self.render_active_chat_with_scroll(false);
            }
            UiEvent::TranscriptionFailed { event_id, error } => {
                {
                    let mut data = self.ctx.data.lock().unwrap();
                    data.transcribing_events.remove(&event_id);
                    data.transcription_errors.insert(event_id, error);
                }
                self.render_active_chat_with_scroll(false);
            }
            UiEvent::SourceWizardRoomReady { network, room_id } => {
                self.bridges_view.on_wizard_room_ready(network, room_id);
            }
            UiEvent::SourceWizardQrReady { network, bytes } => {
                self.bridges_view.on_wizard_qr_ready(network, bytes);
            }
            UiEvent::SourceWizardError { network, message } => {
                self.bridges_view.on_wizard_error(network, message);
            }
            UiEvent::NetworkChatsCleared => {
                self.render_room_list();
                self.render_active_chat();
                self.update_sync_banner();
            }
            UiEvent::LoggedOut => {
                {
                    let mut data = self.ctx.data.lock().unwrap();
                    data.credentials = None;
                    data.rooms.clear();
                    data.timelines.clear();
                    data.prev_batches.clear();
                    data.typing_users.clear();
                    data.read_receipt_events_by_room.clear();
                    data.optimistic_reads.clear_all();
                    data.transcriptions.clear();
                    data.transcribing_events.clear();
                    data.transcription_errors.clear();
                    data.own_bridge_ghost_ids.clear();
                    data.confirmed_own_custom_ghosts.clear();
                    data.disconnected_networks.clear();
                    data.hidden_leaving_room_ids.clear();
                    data.bridge_cleanup_generation.clear();
                    data.has_completed_initial_sync = false;
                    data.bridge_sync_started.clear();
                    data.bridge_last_room_at.clear();
                    data.selected_room_id = None;
                    data.active_outgoing_room_id = None;
                    data.merged_chats = Default::default();
                    let _ = std::fs::remove_file(crate::state::AppData::merged_chats_path());
                    data.composer_mode = ComposerMode::Normal;
                    data.sync_status = SyncStatus::Disconnected;
                }
                self.context_banner.set_visible(false);
                self.clear_pending_attachment();
                self.login_view.reset_loading();
                self.render_room_list();
                self.chat_stack.set_visible_child_name("empty");
                if self.is_narrow.get() {
                    self.split_view.set_show_content(false);
                }
                self.update_sync_indicator(SyncStatus::Disconnected);
                self.root_stack.set_visible_child_name("login");
            }
            UiEvent::SessionEnded {
                message,
                homeserver,
                user_id,
            } => {
                self.handle_event(UiEvent::LoggedOut, app);
                self.login_view.show_session_ended(
                    &message,
                    homeserver.as_deref(),
                    user_id.as_deref(),
                );
            }
        }
    }

    fn sync_split_layout(&self) {
        if self.is_narrow.get() {
            self.split_view.set_collapsed(true);
            self.content_page.set_can_pop(true);
            if self.ctx.data.lock().unwrap().selected_room_id.is_none() {
                self.split_view.set_show_content(false);
            }
            self.toggle_inbox_btn.set_icon_name("go-previous-symbolic");
            self.toggle_inbox_btn
                .set_tooltip_text(Some("Torna all'inbox (Ctrl+B)"));
        } else {
            let collapsed = self.user_collapsed_wide.get();
            self.content_page.set_can_pop(false);
            self.split_view.set_collapsed(collapsed);
            if collapsed {
                self.split_view.set_show_content(true);
            }
            self.toggle_inbox_btn
                .set_icon_name("sidebar-show-symbolic");
            self.toggle_inbox_btn
                .set_tooltip_text(Some("Mostra/Nascondi inbox (Ctrl+B)"));
        }
    }

    fn show_inbox_pane(&self) {
        if self.is_narrow.get() {
            self.split_view.set_show_content(false);
        } else {
            self.user_collapsed_wide.set(false);
            self.sync_split_layout();
        }
    }

    fn toggle_inbox_pane(&self) {
        if self.is_narrow.get() {
            let show_content = self.split_view.shows_content();
            if !show_content && self.ctx.data.lock().unwrap().selected_room_id.is_none() {
                return;
            }
            self.split_view.set_show_content(!show_content);
        } else {
            let next_collapsed = !self.user_collapsed_wide.get();
            self.user_collapsed_wide.set(next_collapsed);
            self.sync_split_layout();
        }
    }

    fn switch_section(&self, name: &str) {
        self.section_stack.set_visible_child_name(name);
        for (id, btn) in [
            ("inbox", &self.rail_inbox_btn),
            ("bridges", &self.rail_bridges_btn),
            ("settings", &self.rail_settings_btn),
        ] {
            if id == name {
                btn.add_css_class("active");
            } else {
                btn.remove_css_class("active");
            }
        }
    }

    fn update_sync_indicator(&self, status: SyncStatus) {
        for cls in ["running", "connecting", "error", "offline"] {
            self.sync_dot.remove_css_class(cls);
        }
        let cls = match status {
            SyncStatus::Running => "running",
            SyncStatus::Connecting => "connecting",
            SyncStatus::Error => "error",
            SyncStatus::Offline | SyncStatus::Disconnected => "offline",
        };
        self.sync_dot.add_css_class(cls);
        self.sync_dot.set_tooltip_text(Some(status.label()));
    }

    fn update_sync_banner(&self) {
        let (is_initial, status, active_nets) = {
            let data = self.ctx.data.lock().unwrap();
            (
                data.credentials.is_some() && !data.has_completed_initial_sync,
                data.sync_status,
                data.active_syncing_networks(),
            )
        };
        if is_initial || status == SyncStatus::Connecting {
            self.sync_banner_label
                .set_text("Sincronizzazione iniziale con il server in corso…");
            self.sync_banner.set_visible(true);
        } else if !active_nets.is_empty() {
            let text = if active_nets.len() == 1 {
                let (net, count) = active_nets[0];
                if count == 0 {
                    format!("Sincronizzazione {} in corso…", net.display_name())
                } else {
                    format!(
                        "Sincronizzazione {} in corso… ({count} chat)",
                        net.display_name()
                    )
                }
            } else {
                let names: Vec<&str> = active_nets.iter().map(|(n, _)| n.display_name()).collect();
                format!("Sincronizzazione {} in corso…", names.join(", "))
            };
            self.sync_banner_label.set_text(&text);
            self.sync_banner.set_visible(true);
        } else {
            self.sync_banner.set_visible(false);
        }
    }

    fn start_sync_loop(&self, creds: SessionCredentials) {
        let gen = {
            let mut data = self.ctx.data.lock().unwrap();
            data.sync_generation += 1;
            data.sync_generation
        };
        let ctx = self.ctx.clone();
        let (join_tx, mut join_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let in_flight_invites =
            std::sync::Arc::new(std::sync::Mutex::new(HashSet::<String>::new()));
        let join_in_flight = in_flight_invites.clone();
        let join_ctx = self.ctx.clone();
        let join_creds = creds.clone();
        self.ctx.runtime.spawn(async move {
            const MAX_RATE_LIMIT_RETRIES: usize = 3;
            while let Some(invited) = join_rx.recv().await {
                if join_ctx.data.lock().unwrap().sync_generation != gen {
                    break;
                }
                if !join_ctx.data.lock().unwrap().rooms.contains_key(&invited) {
                    for attempt in 0..=MAX_RATE_LIMIT_RETRIES {
                        match join_ctx.matrix.join_room(&join_creds, &invited).await {
                            Ok(_) => {
                                // Gentle pacing so bulk bridge invites don't exhaust Synapse's
                                // rc_message bucket and block user actions like logout/send.
                                tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                                break;
                            }
                            Err(MatrixError::RateLimited { retry_after_ms, .. }) => {
                                let wait_ms = retry_after_ms.saturating_add(300).min(15_000);
                                tracing::debug!(
                                    "Auto-join rate-limited on {invited}, waiting {wait_ms}ms (attempt {}/{MAX_RATE_LIMIT_RETRIES})",
                                    attempt + 1
                                );
                                tokio::time::sleep(std::time::Duration::from_millis(wait_ms)).await;
                                if join_ctx.data.lock().unwrap().sync_generation != gen {
                                    break;
                                }
                            }
                            Err(err) => {
                                tracing::debug!("Auto-join failed for {invited}: {err}");
                                break;
                            }
                        }
                    }
                }
                join_in_flight.lock().unwrap().remove(&invited);
            }
        });

        self.ctx.runtime.spawn(async move {
            let mut since: Option<String> = None;
            loop {
                if ctx.data.lock().unwrap().sync_generation != gen {
                    break;
                }
                let timeout = if since.is_some() { 25_000 } else { 0 };
                match ctx.matrix.sync(&creds, since.as_deref(), timeout).await {
                    Ok(batch) => {
                        if ctx.data.lock().unwrap().sync_generation != gen {
                            break;
                        }
                        since = Some(batch.next_batch.clone());
                        {
                            let mut pending = in_flight_invites.lock().unwrap();
                            for invited in &batch.invited_room_ids {
                                if pending.insert(invited.clone()) {
                                    let _ = join_tx.send(invited.clone());
                                }
                            }
                        }
                        ctx.emit(UiEvent::SyncStatusChanged(SyncStatus::Running));
                        ctx.emit(UiEvent::SyncBatchReceived(batch));
                    }
                    Err(MatrixError::Unauthorized { soft_logout, .. }) => {
                        {
                            let mut data = ctx.data.lock().unwrap();
                            if data.sync_generation != gen {
                                break;
                            }
                            data.sync_generation += 1;
                        }
                        tracing::warn!(
                            "Sync rejected with 401, ending session (soft_logout={soft_logout})"
                        );
                        SecretStore::clear_session_and_recovery_key().await;
                        if ctx.data.lock().unwrap().sync_generation == gen + 1 {
                            ctx.emit(session_ended_event(&creds, soft_logout));
                        }
                        break;
                    }
                    Err(err) => {
                        if ctx.data.lock().unwrap().sync_generation != gen {
                            break;
                        }
                        tracing::warn!("Sync error: {err}");
                        ctx.emit(UiEvent::SyncStatusChanged(SyncStatus::Error));
                        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    }
                }
            }
        });
    }

    fn update_network_chips(
        self: &Rc<Self>,
        networks: &[BridgeNetwork],
        active_filter: Option<BridgeNetwork>,
    ) {
        {
            let prev = self.rendered_chips_state.borrow();
            if prev.0 == networks && prev.1 == active_filter {
                return;
            }
        }

        while let Some(child) = self.chips_box.first_child() {
            self.chips_box.remove(&child);
        }

        if networks.is_empty() {
            self.chips_scroll.set_visible(false);
            *self.rendered_chips_state.borrow_mut() = (Vec::new(), None);
            return;
        }

        let all_chip = make_filter_chip(None, active_filter.is_none());
        {
            let mw_ref = self.clone();
            all_chip.connect_clicked(move |_| {
                mw_ref.ctx.data.lock().unwrap().active_network_filter = None;
                mw_ref.render_room_list();
            });
        }
        self.chips_box.append(&all_chip);

        for &net in networks {
            let btn = make_filter_chip(Some(net), active_filter == Some(net));
            let mw_ref = self.clone();
            btn.connect_clicked(move |_| {
                mw_ref.ctx.data.lock().unwrap().active_network_filter = Some(net);
                mw_ref.render_room_list();
            });
            self.chips_box.append(&btn);
        }

        self.chips_scroll.set_visible(true);
        *self.rendered_chips_state.borrow_mut() = (networks.to_vec(), active_filter);
    }

    fn render_room_list(self: &Rc<Self>) {
        while let Some(child) = self.room_list.first_child() {
            self.room_list.remove(&child);
        }

        let (rooms, selected_id, networks, active_filter) = {
            let mut data = self.ctx.data.lock().unwrap();
            let all: Vec<ChatRoomSummary> = data.inbox_entries();
            let networks = active_networks(&all);
            if let Some(selected_net) = data.active_network_filter {
                if !networks.contains(&selected_net) {
                    data.active_network_filter = None;
                }
            }
            let active_filter = data.active_network_filter;
            let filtered = filter_and_sort_rooms(
                &all,
                data.active_tab,
                active_filter,
                &data.search_query,
                false,
            );
            (filtered, data.selected_room_id.clone(), networks, active_filter)
        };

        self.update_network_chips(&networks, active_filter);

        for room in rooms {
            let row = self.build_room_row(&room);
            let is_selected = selected_id.as_deref() == Some(room.id.as_str());
            self.room_list.append(&row);
            if is_selected {
                self.room_list.select_row(Some(&row));
            }
        }
    }

    fn build_room_row(self: &Rc<Self>, room: &ChatRoomSummary) -> gtk4::ListBoxRow {
        let row = gtk4::ListBoxRow::new();
        let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        hbox.set_margin_top(8);
        hbox.set_margin_bottom(8);
        hbox.set_margin_start(10);
        hbox.set_margin_end(10);

        let avatar = build_avatar_with_network(&room.display_name, room.network, false);
        hbox.append(&avatar);

        let text_col = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
        text_col.set_hexpand(true);

        let top_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let name_lbl = gtk4::Label::new(Some(&room.display_name));
        name_lbl.add_css_class("heading");
        name_lbl.set_hexpand(true);
        name_lbl.set_halign(gtk4::Align::Start);
        name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        top_line.append(&name_lbl);

        if room.is_pinned {
            let pin_icon = gtk4::Image::from_icon_name("view-pin-symbolic");
            pin_icon.set_pixel_size(13);
            pin_icon.add_css_class("confluo-muted");
            top_line.append(&pin_icon);
        }

        let ts_lbl = gtk4::Label::new(Some(&format_timestamp_ms(room.last_timestamp_ms)));
        ts_lbl.add_css_class("confluo-caption");
        top_line.append(&ts_lbl);
        text_col.append(&top_line);

        let bottom_line = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let preview_text = if room.last_message.is_empty() {
            room.network.display_name().to_string()
        } else {
            room.last_message.replace('\n', " ")
        };
        let preview_lbl = gtk4::Label::new(Some(&preview_text));
        preview_lbl.add_css_class("confluo-caption");
        preview_lbl.set_hexpand(true);
        preview_lbl.set_halign(gtk4::Align::Start);
        preview_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        bottom_line.append(&preview_lbl);

        if room.has_unread() {
            let count_txt = if room.unread_count > 0 {
                room.unread_count.to_string()
            } else {
                "•".to_string()
            };
            let pill = gtk4::Label::new(Some(&count_txt));
            pill.add_css_class("confluo-unread-pill");
            bottom_line.append(&pill);
        }
        text_col.append(&bottom_line);
        hbox.append(&text_col);
        row.set_child(Some(&hbox));

        // Left-click selects room
        let click_left = gtk4::GestureClick::builder().button(1).build();
        let mw_click = self.clone();
        let room_id_click = room.id.clone();
        click_left.connect_released(move |_, _, _, _| {
            mw_click.select_room(&room_id_click);
        });
        row.add_controller(click_left);

        // Right-click context popover (Pin / Archive / Mark Unread)
        let click_right = gtk4::GestureClick::builder().button(3).build();
        let mw_ctx = self.clone();
        let room_clone = room.clone();
        let row_weak = row.downgrade();
        click_right.connect_pressed(move |_, _, x, y| {
            if let Some(row_ref) = row_weak.upgrade() {
                mw_ctx.show_room_context_popover(&row_ref, &room_clone, x as i32, y as i32);
            }
        });
        row.add_controller(click_right);

        row
    }

    fn show_room_context_popover(
        self: &Rc<Self>,
        anchor: &gtk4::ListBoxRow,
        room: &ChatRoomSummary,
        x: i32,
        y: i32,
    ) {
        let popover = gtk4::Popover::new();
        popover.set_parent(anchor);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));

        let menu_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        menu_box.set_margin_top(6);
        menu_box.set_margin_bottom(6);
        menu_box.set_margin_start(6);
        menu_box.set_margin_end(6);

        let pin_btn = gtk4::Button::with_label(if room.is_pinned {
            "Rimuovi dai fissati"
        } else {
            "Fissa in alto"
        });
        pin_btn.add_css_class("flat");
        {
            let mw = self.clone();
            let rid = room.id.clone();
            let next = !room.is_pinned;
            let pop = popover.downgrade();
            pin_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                mw.toggle_room_tag(&rid, "m.favourite", next);
            });
        }

        let arch_btn = gtk4::Button::with_label(if room.is_low_priority {
            "Ripristina in Inbox"
        } else {
            "Archivia"
        });
        arch_btn.add_css_class("flat");
        {
            let mw = self.clone();
            let rid = room.id.clone();
            let next = !room.is_low_priority;
            let pop = popover.downgrade();
            arch_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                mw.toggle_room_tag(&rid, "m.lowpriority", next);
            });
        }

        let unread_btn = gtk4::Button::with_label(
            if room.unread_count > 0 || room.is_marked_unread {
                "Segna come letta"
            } else {
                "Segna come non letta"
            },
        );
        unread_btn.add_css_class("flat");
        {
            let mw = self.clone();
            let rid = room.id.clone();
            let pop = popover.downgrade();
            unread_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                let (marked_read, targets, creds) = {
                    let mut data = mw.ctx.data.lock().unwrap();
                    let member_ids = data.member_room_ids_for_selection(&rid);
                    let was_unread = member_ids.iter().any(|mid| {
                        data.rooms
                            .get(mid)
                            .map(|r| r.unread_count > 0 || r.is_marked_unread)
                            .unwrap_or(false)
                    });
                    if was_unread {
                        let mut targets = Vec::new();
                        for mid in &member_ids {
                            data.mark_room_read_optimistically(mid);
                            let last_ev = data
                                .timelines
                                .get(mid)
                                .and_then(|msgs| msgs.last())
                                .and_then(|m| m.event_id.clone());
                            targets.push((mid.clone(), last_ev));
                        }
                        (true, targets, data.credentials.clone())
                    } else {
                        for mid in &member_ids {
                            data.optimistic_reads.clear(mid);
                            if let Some(r) = data.rooms.get_mut(mid) {
                                r.is_marked_unread = true;
                            }
                        }
                        (false, Vec::new(), None)
                    }
                };
                if marked_read {
                    if let Some(app) = mw.window.application() {
                        for (mid, _) in &targets {
                            app.withdraw_notification(mid);
                        }
                    }
                    if let Some(creds) = creds {
                        for (mid, ev_opt) in targets {
                            if let Some(ev_id) = ev_opt {
                                let ctx = mw.ctx.clone();
                                let creds_bg = creds.clone();
                                ctx.runtime.spawn(async move {
                                    let _ = ctx.matrix.send_read_receipt(&creds_bg, &mid, &ev_id).await;
                                });
                            }
                        }
                    }
                }
                mw.render_room_list();
            });
        }

        let (is_incognito_global, is_incognito_room) = {
            let data = self.ctx.data.lock().unwrap();
            let member_ids = data.member_room_ids_for_selection(&room.id);
            (
                data.settings.incognito_global,
                member_ids.iter().any(|mid| data.settings.is_room_incognito(mid)),
            )
        };
        let incognito_btn = gtk4::Button::with_label(if is_incognito_global {
            "Incognito attivo (globale)"
        } else if is_incognito_room {
            "Disattiva Incognito"
        } else {
            "Attiva Incognito"
        });
        incognito_btn.add_css_class("flat");
        incognito_btn.set_halign(gtk4::Align::Fill);
        incognito_btn.set_sensitive(!is_incognito_global);
        {
            let mw = self.clone();
            let rid = room.id.clone();
            let pop = popover.downgrade();
            incognito_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                {
                    let mut data = mw.ctx.data.lock().unwrap();
                    let member_ids = data.member_room_ids_for_selection(&rid);
                    let currently_incognito = member_ids
                        .iter()
                        .any(|mid| data.settings.is_room_incognito(mid));
                    for mid in member_ids {
                        if currently_incognito == data.settings.is_room_incognito(&mid) {
                            data.settings.toggle_room_incognito(&mid);
                        }
                    }
                    let _ = data.settings.save();
                }
                mw.render_room_list();
                mw.render_active_chat();
            });
        }

        menu_box.append(&pin_btn);
        menu_box.append(&arch_btn);
        menu_box.append(&unread_btn);
        menu_box.append(&incognito_btn);
        popover.set_child(Some(&menu_box));
        popover.connect_closed(|p| p.unparent());
        popover.popup();
    }

    fn toggle_room_tag(self: &Rc<Self>, room_id: &str, tag: &str, enabled: bool) {
        let (member_ids, creds) = {
            let mut data = self.ctx.data.lock().unwrap();
            let member_ids = data.member_room_ids_for_selection(room_id);
            for mid in &member_ids {
                if let Some(r) = data.rooms.get_mut(mid) {
                    if tag == "m.favourite" {
                        r.is_pinned = enabled;
                    } else if tag == "m.lowpriority" {
                        r.is_low_priority = enabled;
                    }
                }
            }
            (member_ids, data.credentials.clone())
        };
        self.render_room_list();
        if let Some(creds) = creds {
            for mid in member_ids {
                let ctx_bg = self.ctx.clone();
                let creds_bg = creds.clone();
                let tag_bg = tag.to_string();
                self.ctx.runtime.spawn(async move {
                    if let Err(err) = ctx_bg
                        .matrix
                        .set_room_tag(&creds_bg, &mid, &tag_bg, enabled)
                        .await
                    {
                        ctx_bg.emit(UiEvent::ErrorToast(format!("Errore tag stanza: {err}")));
                    }
                });
            }
        }
    }

    fn select_room(self: &Rc<Self>, room_id: &str) {
        if let Some(prev) = self.active_audio_player.borrow_mut().take() {
            prev.pause();
        }
        let (member_ids, read_targets, creds) = {
            let mut data = self.ctx.data.lock().unwrap();
            data.selected_room_id = Some(room_id.to_string());
            data.active_outgoing_room_id = data.resolve_outgoing_room_for_selection(room_id, true);
            data.composer_mode = ComposerMode::Normal;
            let member_ids = data.member_room_ids_for_selection(room_id);
            let mut read_targets: Vec<(String, Option<String>)> = Vec::new();
            for mid in &member_ids {
                if data.settings.should_send_auto_read_receipt(mid) {
                    data.mark_room_read_optimistically(mid);
                    let last_ev = data
                        .timelines
                        .get(mid)
                        .and_then(|msgs| msgs.last())
                        .and_then(|m| m.event_id.clone());
                    read_targets.push((mid.clone(), last_ev));
                }
            }
            (member_ids, read_targets, data.credentials.clone())
        };
        self.clear_pending_attachment();

        if let Some(app) = self.window.application() {
            for (mid, _) in &read_targets {
                app.withdraw_notification(mid);
            }
        }
        self.context_banner.set_visible(false);
        self.render_room_list();
        self.render_active_chat();
        if self.split_view.is_collapsed() {
            self.split_view.set_show_content(true);
        }
        for mid in &member_ids {
            self.ensure_initial_history_for_room(mid);
        }

        if let Some(creds) = creds {
            for (mid, ev_opt) in read_targets {
                if let Some(ev_id) = ev_opt {
                    let ctx = self.ctx.clone();
                    let creds_bg = creds.clone();
                    ctx.runtime.spawn(async move {
                        let _ = ctx.matrix.send_read_receipt(&creds_bg, &mid, &ev_id).await;
                    });
                }
            }
        }
    }

    fn mark_active_room_read_explicitly(self: &Rc<Self>) {
        let (targets, creds) = {
            let mut data = self.ctx.data.lock().unwrap();
            let Some(rid) = data.selected_room_id.clone() else {
                return;
            };
            let member_ids = data.member_room_ids_for_selection(&rid);
            let mut targets = Vec::new();
            for mid in member_ids {
                data.mark_room_read_optimistically(&mid);
                let last_ev = data
                    .timelines
                    .get(&mid)
                    .and_then(|msgs| msgs.last())
                    .and_then(|m| m.event_id.clone());
                targets.push((mid, last_ev));
            }
            (targets, data.credentials.clone())
        };
        if !targets.is_empty() {
            if let Some(app) = self.window.application() {
                for (mid, _) in &targets {
                    app.withdraw_notification(mid);
                }
            }
            if let Some(creds) = creds {
                for (mid, ev_opt) in targets {
                    if let Some(ev_id) = ev_opt {
                        let ctx = self.ctx.clone();
                        let creds_bg = creds.clone();
                        ctx.runtime.spawn(async move {
                            let _ = ctx.matrix.send_read_receipt(&creds_bg, &mid, &ev_id).await;
                        });
                    }
                }
            }
            self.render_room_list();
            self.render_active_chat();
        }
    }

    fn render_active_chat(self: &Rc<Self>) {
        self.render_active_chat_with_scroll(true);
    }

    fn build_channel_chip_button(
        network: BridgeNetwork,
        label_text: &str,
        is_active: bool,
        is_default: bool,
    ) -> gtk4::Button {
        let content = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        content.set_valign(gtk4::Align::Center);
        if is_active {
            let check = gtk4::Label::new(Some("✓"));
            content.append(&check);
        } else {
            let dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            dot.add_css_class(&network_dot_class(network));
            dot.set_valign(gtk4::Align::Center);
            content.append(&dot);
        }
        let text = gtk4::Label::new(Some(label_text));
        content.append(&text);
        if is_default {
            let star = gtk4::Label::new(Some("★"));
            content.append(&star);
        }

        let btn = gtk4::Button::new();
        btn.set_child(Some(&content));
        btn.add_css_class("confluo-channel-chip");
        if is_active {
            btn.add_css_class("confluo-channel-chip-active");
            btn.add_css_class(&network_bg_class(network));
        }
        btn
    }

    fn set_merged_group_default(self: &Rc<Self>, group_id: &str, room_id: &str) {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let (changed, payload, creds, net_name) = {
            let mut data = self.ctx.data.lock().unwrap();
            let changed = confluo_core::merged_chats::set_group_default_room(
                &mut data.merged_chats,
                group_id,
                room_id,
                now_ms,
            );
            if changed {
                data.save_merged_chats_locally();
            }
            let net_name = data
                .rooms
                .get(room_id)
                .map(|r| r.network.display_name().to_string())
                .unwrap_or_else(|| "canale".to_string());
            (changed, data.merged_chats.clone(), data.credentials.clone(), net_name)
        };
        if !changed {
            return;
        }
        if let Some(creds) = creds {
            let ctx_bg = self.ctx.clone();
            ctx_bg.runtime.spawn(async move {
                let _ = ctx_bg
                    .matrix
                    .put_merged_chats_account_data(&creds, &payload)
                    .await;
            });
        }
        self.ctx
            .emit(UiEvent::InfoToast(format!("Canale predefinito: {net_name}")));
        self.render_room_list();
        self.render_active_chat_with_scroll(false);
    }

    fn render_active_chat_with_scroll(self: &Rc<Self>, scroll_to_bottom: bool) {
        let (
            room_opt,
            messages,
            typing,
            is_incognito,
            member_rooms,
            outgoing_id,
            default_room_id,
        ) = {
            let mut data = self.ctx.data.lock().unwrap();
            let Some(rid) = data.selected_room_id.clone() else {
                self.chat_stack.set_visible_child_name("empty");
                if self.is_narrow.get() {
                    self.split_view.set_show_content(false);
                }
                return;
            };
            let room = data
                .inbox_entries()
                .into_iter()
                .find(|r| r.id == rid)
                .or_else(|| data.rooms.get(&rid).cloned());
            let msgs = data.messages_for_selection(&rid);
            let member_ids = data.member_room_ids_for_selection(&rid);
            let member_rooms: Vec<ChatRoomSummary> = member_ids
                .iter()
                .filter_map(|id| data.rooms.get(id).cloned())
                .collect();
            let typing: Vec<String> = member_ids
                .iter()
                .flat_map(|id| data.typing_users.get(id).cloned().unwrap_or_default())
                .collect();
            let is_incognito = member_ids.iter().any(|id| data.settings.is_room_incognito(id));
            let default_room_id = confluo_core::merged_chats::extract_merged_group_id(&rid)
                .and_then(|gid| data.merged_chats.groups.iter().find(|g| g.id == gid))
                .and_then(|g| g.default_room_id.clone());
            if confluo_core::merged_chats::is_merged_room_id(&rid) {
                let current_valid = data
                    .active_outgoing_room_id
                    .as_deref()
                    .is_some_and(|cur| member_ids.iter().any(|m| m == cur));
                if !current_valid {
                    data.active_outgoing_room_id =
                        data.resolve_outgoing_room_for_selection(&rid, true);
                }
            } else {
                data.active_outgoing_room_id = Some(rid.clone());
            }
            let outgoing_id = data.active_outgoing_room_id.clone();
            (
                room,
                msgs,
                typing,
                is_incognito,
                member_rooms,
                outgoing_id,
                default_room_id,
            )
        };

        let Some(room) = room_opt else {
            self.chat_stack.set_visible_child_name("empty");
            if self.is_narrow.get() {
                self.split_view.set_show_content(false);
            }
            return;
        };

        let is_merged = room.merged_group_id.is_some();
        self.chat_stack.set_visible_child_name("chat");
        self.chat_room_title.set_text(&room.display_name);
        self.chat_e2ee_badge.set_visible(room.is_encrypted);
        self.chat_incognito_badge.set_visible(is_incognito);
        self.chat_mark_read_btn
            .set_visible(is_incognito && (room.unread_count > 0 || room.is_marked_unread));
        self.chat_merge_btn.set_visible(
            !room.is_bridge_bot_room && (is_merged || room.network != BridgeNetwork::Email),
        );
        self.chat_merge_btn.set_tooltip_text(Some(if is_merged {
            "Gestisci chat unita"
        } else {
            "Unisci chat"
        }));
        if is_merged {
            self.chat_merge_btn.add_css_class("accent");
        } else {
            self.chat_merge_btn.remove_css_class("accent");
        }
        self.bot_commands_scroll
            .set_visible(room.is_bridge_bot_room);

        let active_member = member_rooms
            .iter()
            .find(|m| outgoing_id.as_deref() == Some(m.id.as_str()));
        let active_network = active_member.map(|m| m.network).unwrap_or(room.network);

        while let Some(child) = self.outgoing_network_bar.first_child() {
            self.outgoing_network_bar.remove(&child);
        }
        if is_merged && member_rooms.len() >= 2 {
            let lbl = gtk4::Label::new(Some("Invia su:"));
            lbl.add_css_class("confluo-caption");
            lbl.set_valign(gtk4::Align::Center);
            self.outgoing_network_bar.append(&lbl);

            let mut network_counts: HashMap<BridgeNetwork, usize> = HashMap::new();
            for member in &member_rooms {
                *network_counts.entry(member.network).or_insert(0) += 1;
            }

            for member in &member_rooms {
                let is_active = outgoing_id.as_deref() == Some(member.id.as_str());
                let is_default = default_room_id.as_deref() == Some(member.id.as_str());
                let has_duplicate = network_counts.get(&member.network).copied().unwrap_or(0) > 1;
                let chip_label = if has_duplicate {
                    format!("{} · {}", member.network.display_name(), member.display_name)
                } else {
                    member.network.display_name().to_string()
                };
                let btn = Self::build_channel_chip_button(
                    member.network,
                    &chip_label,
                    is_active,
                    is_default,
                );
                let tooltip = match (is_active, is_default) {
                    (true, true) => {
                        format!("Canale attivo e predefinito ({})", member.network.display_name())
                    }
                    (true, false) => format!("Canale attivo ({})", member.network.display_name()),
                    (false, true) => format!(
                        "Clicca per inviare su {} (predefinito)",
                        member.network.display_name()
                    ),
                    (false, false) => {
                        format!("Clicca per inviare su {}", member.network.display_name())
                    }
                };
                btn.set_tooltip_text(Some(&tooltip));
                let mw_ref = self.clone();
                let target_id = member.id.clone();
                btn.connect_clicked(move |_| {
                    let should_reset_mode = {
                        let mut data = mw_ref.ctx.data.lock().unwrap();
                        data.active_outgoing_room_id = Some(target_id.clone());
                        match &data.composer_mode {
                            ComposerMode::Reply { room_id, .. }
                            | ComposerMode::Edit { room_id, .. } => room_id != &target_id,
                            ComposerMode::Normal => false,
                        }
                    };
                    if should_reset_mode {
                        mw_ref.set_composer_mode(ComposerMode::Normal);
                    }
                    mw_ref.render_active_chat_with_scroll(false);
                });
                self.outgoing_network_bar.append(&btn);
            }

            if let (Some(group_id), Some(active)) = (room.merged_group_id.as_ref(), active_member) {
                let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                spacer.set_hexpand(true);
                self.outgoing_network_bar.append(&spacer);

                if default_room_id.as_deref() == Some(active.id.as_str()) {
                    let badge = gtk4::Label::new(Some("★ Predefinito"));
                    badge.add_css_class("confluo-channel-default-badge");
                    badge.set_valign(gtk4::Align::Center);
                    badge.set_tooltip_text(Some(
                        "Canale predefinito dopo 30 min di inattività",
                    ));
                    self.outgoing_network_bar.append(&badge);
                } else {
                    let set_def_btn = gtk4::Button::with_label("☆ Imposta predefinito");
                    set_def_btn.add_css_class("confluo-channel-default-btn");
                    set_def_btn.set_valign(gtk4::Align::Center);
                    set_def_btn.set_tooltip_text(Some(&format!(
                        "Imposta {} come canale predefinito per questa chat unita",
                        active.network.display_name()
                    )));
                    let mw_ref = self.clone();
                    let gid = group_id.clone();
                    let rid = active.id.clone();
                    set_def_btn.connect_clicked(move |_| {
                        mw_ref.set_merged_group_default(&gid, &rid);
                    });
                    self.outgoing_network_bar.append(&set_def_btn);
                }
            }
            self.outgoing_network_scroll.set_visible(true);
        } else {
            self.outgoing_network_scroll.set_visible(false);
        }

        self.send_btn.set_tooltip_text(Some(&format!(
            "Invia su {} (Invio)",
            active_network.display_name()
        )));
        while let Some(child) = self.composer_channel_box.first_child() {
            self.composer_channel_box.remove(&child);
        }
        if is_merged && member_rooms.len() >= 2 {
            let pill = build_network_pill(active_network);
            pill.set_tooltip_text(Some(&format!(
                "Invierai questo messaggio su {}",
                active_network.display_name()
            )));
            self.composer_channel_box.append(&pill);
            self.composer_channel_box.set_visible(true);
        } else {
            self.composer_channel_box.set_visible(false);
        }

        let sub_text = if !typing.is_empty() {
            if typing.len() == 1 {
                format!("{} sta scrivendo…", typing[0])
            } else {
                format!("{} stanno scrivendo…", typing.join(", "))
            }
        } else if room.is_bridge_bot_room {
            format!("Bot di gestione {}", room.network.display_name())
        } else if room.joined_members_count == 1 {
            format!("{} • 1 partecipante", room.network.display_name())
        } else {
            format!("{} • {} partecipanti", room.network.display_name(), room.joined_members_count)
        };
        self.chat_room_subtitle.set_text(&sub_text);

        while let Some(c) = self.chat_avatar_box.first_child() {
            self.chat_avatar_box.remove(&c);
        }
        self.chat_avatar_box
            .append(&build_avatar_with_network(&room.display_name, room.network, true));

        while let Some(c) = self.chat_net_pill_box.first_child() {
            self.chat_net_pill_box.remove(&c);
        }
        if is_merged && !room.merged_networks.is_empty() {
            for net in &room.merged_networks {
                self.chat_net_pill_box.append(&build_network_pill(*net));
            }
        } else {
            self.chat_net_pill_box.append(&build_network_pill(room.network));
        }

        while let Some(c) = self.messages_box.first_child() {
            self.messages_box.remove(&c);
        }

        for msg in &messages {
            let bubble_row = self.build_message_widget(msg);
            self.messages_box.append(&bubble_row);
        }

        if scroll_to_bottom {
            let scroll = self.messages_scroll.clone();
            gtk4::glib::idle_add_local_once(move || {
                let adj = scroll.vadjustment();
                adj.set_value(adj.upper() - adj.page_size());
            });
        }
    }

    fn build_message_widget(self: &Rc<Self>, msg: &ChatMessage) -> gtk4::Box {
        let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
        outer.set_halign(if msg.is_own {
            gtk4::Align::End
        } else {
            gtk4::Align::Start
        });

        if !msg.is_own {
            let sender = gtk4::Label::new(Some(&msg.sender_name));
            sender.add_css_class("confluo-caption");
            sender.set_halign(gtk4::Align::Start);
            sender.set_margin_start(6);
            outer.append(&sender);
        }

        let bubble = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        if msg.kind == MessageKind::Redacted {
            bubble.add_css_class("confluo-bubble-redacted");
        } else if msg.is_own {
            bubble.add_css_class("confluo-bubble-own");
        } else {
            bubble.add_css_class("confluo-bubble-in");
        }

        if let Some(ref reply_body) = msg.reply_to_body {
            let quote = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
            quote.add_css_class("confluo-reply-quote");
            if let Some(ref rs) = msg.reply_to_sender {
                let r_sender = gtk4::Label::new(Some(rs));
                r_sender.add_css_class("confluo-caption");
                r_sender.set_halign(gtk4::Align::Start);
                quote.append(&r_sender);
            }
            let r_txt = gtk4::Label::new(Some(reply_body));
            r_txt.set_halign(gtk4::Align::Start);
            r_txt.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            r_txt.set_max_width_chars(44);
            quote.append(&r_txt);
            bubble.append(&quote);
        }

        if let Some(ref mxc_url) = msg.media_url {
            match msg.kind {
                MessageKind::Image => {
                    let media_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
                    let loading_lbl = gtk4::Label::new(Some(&format!("🖼️ Caricamento {}…", msg.body)));
                    loading_lbl.add_css_class("confluo-caption");
                    loading_lbl.set_halign(gtk4::Align::Start);
                    media_box.append(&loading_lbl);
                    bubble.append(&media_box);

                    let ctx_dl = self.ctx.clone();
                    let ctx_save_img = self.ctx.clone();
                    let mxc = mxc_url.clone();
                    let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                    let fname_save = fname.clone();
                    let mime = msg.mime_type.clone();
                    let mime_save = mime.clone();
                    let box_weak = media_box.downgrade();
                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                    self.ctx.runtime.spawn(async move {
                        let res = fetch_or_cached_media(ctx_dl, mxc, fname, mime).await;
                        let _ = tx.send(res);
                    });
                    gtk4::glib::spawn_future_local(async move {
                        if let Some(res) = rx.recv().await {
                            let Some(box_ref) = box_weak.upgrade() else {
                                return;
                            };
                            while let Some(c) = box_ref.first_child() {
                                box_ref.remove(&c);
                            }
                            match res {
                                Ok(path) => {
                                    let pic = gtk4::Picture::for_filename(&path);
                                    pic.set_size_request(260, 180);
                                    pic.set_can_shrink(true);
                                    pic.set_content_fit(gtk4::ContentFit::Contain);
                                    let click = gtk4::GestureClick::builder().button(1).build();
                                    let open_path = path.clone();
                                    click.connect_pressed(move |_, _, _, _| {
                                        open_file_externally(&open_path);
                                    });
                                    pic.add_controller(click);
                                    pic.set_tooltip_text(Some("Clicca per aprire l'immagine"));
                                    box_ref.append(&pic);

                                    let save_btn = gtk4::Button::with_label("Salva in Download");
                                    save_btn.add_css_class("flat");
                                    save_btn.set_halign(gtk4::Align::Start);
                                    let save_path = path.clone();
                                    let save_name = fname_save.clone();
                                    let save_mime = mime_save.clone();
                                    let ctx_save = ctx_save_img.clone();
                                    save_btn.connect_clicked(move |btn| {
                                        btn.set_sensitive(false);
                                        let save_path = save_path.clone();
                                        let save_name = save_name.clone();
                                        let save_mime = save_mime.clone();
                                        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                                        ctx_save.runtime.spawn(async move {
                                            let res = tokio::task::spawn_blocking(move || {
                                                save_cached_file_to_downloads(&save_path, save_name.as_deref(), save_mime.as_deref())
                                            })
                                            .await
                                            .map_err(|e| e.to_string())
                                            .and_then(|inner| inner);
                                            let _ = tx.send(res);
                                        });
                                        let btn_ref = btn.clone();
                                        let ctx_err = ctx_save.clone();
                                        gtk4::glib::spawn_future_local(async move {
                                            if let Some(res) = rx.recv().await {
                                                match res {
                                                    Ok(_) => btn_ref.set_label("Salvato in Download"),
                                                    Err(err) => ctx_err.emit(UiEvent::ErrorToast(format!("Errore salvataggio: {err}"))),
                                                }
                                            }
                                            btn_ref.set_sensitive(true);
                                        });
                                    });
                                    box_ref.append(&save_btn);
                                }
                                Err(err) => {
                                    let err_lbl = gtk4::Label::new(Some(&format!("🖼️ Immagine non disponibile: {err}")));
                                    err_lbl.add_css_class("confluo-caption");
                                    err_lbl.set_wrap(true);
                                    box_ref.append(&err_lbl);
                                }
                            }
                        }
                    });
                }
                MessageKind::Video => {
                    let media_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
                    let controls_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    let play_btn = gtk4::Button::with_label("▶ Riproduci video");
                    play_btn.add_css_class("confluo-cmd-chip");
                    let ext_btn = gtk4::Button::from_icon_name("external-link-symbolic");
                    ext_btn.add_css_class("flat");
                    ext_btn.set_tooltip_text(Some("Apri nel player di sistema"));
                    let name_lbl = gtk4::Label::new(Some(
                        msg.filename.as_deref().unwrap_or(&msg.body),
                    ));
                    name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                    name_lbl.set_max_width_chars(32);
                    name_lbl.set_halign(gtk4::Align::Start);
                    controls_row.append(&play_btn);
                    controls_row.append(&ext_btn);
                    media_box.append(&name_lbl);
                    media_box.append(&controls_row);
                    bubble.append(&media_box);

                    {
                        let ctx_bg = self.ctx.clone();
                        let mxc = mxc_url.clone();
                        let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                        let mime = msg.mime_type.clone();
                        let box_weak = media_box.downgrade();
                        play_btn.connect_clicked(move |btn| {
                            btn.set_sensitive(false);
                            btn.set_label("Download…");
                            let ctx_dl = ctx_bg.clone();
                            let ctx_err = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let box_ui_weak = box_weak.clone();
                            let btn_ui_weak = btn.downgrade();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            ctx_bg.runtime.spawn(async move {
                                let res = fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await;
                                let _ = tx.send(res);
                            });
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(path) => {
                                            let Some(box_ui) = box_ui_weak.upgrade() else {
                                                return;
                                            };
                                            while let Some(c) = box_ui.first_child() {
                                                box_ui.remove(&c);
                                            }
                                            let video = gtk4::Video::for_filename(Some(&path));
                                            video.set_size_request(320, 210);
                                            video.set_autoplay(true);
                                            box_ui.append(&video);

                                            let open_ext = gtk4::Button::with_label("Apri nel player di sistema");
                                            open_ext.add_css_class("flat");
                                            open_ext.set_halign(gtk4::Align::Start);
                                            let p = path.clone();
                                            open_ext.connect_clicked(move |_| open_file_externally(&p));
                                            box_ui.append(&open_ext);
                                        }
                                        Err(err) => {
                                            if let Some(btn_ui) = btn_ui_weak.upgrade() {
                                                btn_ui.set_sensitive(true);
                                                btn_ui.set_label("▶ Riproduci video");
                                            }
                                            ctx_err.emit(UiEvent::ErrorToast(format!("Errore video: {err}")));
                                        }
                                    }
                                }
                            });
                        });
                    }
                    {
                        let ctx_bg = self.ctx.clone();
                        let mxc = mxc_url.clone();
                        let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                        let mime = msg.mime_type.clone();
                        ext_btn.connect_clicked(move |_| {
                            let ctx_dl = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            ctx_bg.runtime.spawn(async move {
                                let res = fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await;
                                let _ = tx.send(res);
                            });
                            let ctx_err = ctx_bg.clone();
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(path) => open_file_externally(&path),
                                        Err(err) => ctx_err.emit(UiEvent::ErrorToast(format!("Errore video: {err}"))),
                                    }
                                }
                            });
                        });
                    }
                }
                MessageKind::Audio => {
                    let media_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    let play_btn = gtk4::Button::with_label("▶ Ascolta audio");
                    play_btn.add_css_class("confluo-cmd-chip");
                    let ext_btn = gtk4::Button::from_icon_name("external-link-symbolic");
                    ext_btn.add_css_class("flat");
                    ext_btn.set_tooltip_text(Some("Apri nel player di sistema"));
                    let name_lbl = gtk4::Label::new(Some(
                        msg.filename.as_deref().unwrap_or(&msg.body),
                    ));
                    name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                    name_lbl.set_max_width_chars(30);
                    name_lbl.set_halign(gtk4::Align::Start);
                    row.append(&play_btn);
                    row.append(&ext_btn);
                    media_box.append(&name_lbl);
                    media_box.append(&row);
                    bubble.append(&media_box);

                    {
                        let ctx_bg = self.ctx.clone();
                        let mxc = mxc_url.clone();
                        let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                        let mime = msg.mime_type.clone();
                        let box_weak = media_box.downgrade();
                        let active_slot = self.active_audio_player.clone();
                        play_btn.connect_clicked(move |btn| {
                            btn.set_sensitive(false);
                            btn.set_label("Download…");
                            let ctx_dl = ctx_bg.clone();
                            let ctx_err = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let box_ui_weak = box_weak.clone();
                            let btn_ui_weak = btn.downgrade();
                            let active_slot_ui = active_slot.clone();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            ctx_bg.runtime.spawn(async move {
                                let res = fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await;
                                let _ = tx.send(res);
                            });
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(path) => {
                                            let Some(box_ui) = box_ui_weak.upgrade() else {
                                                return;
                                            };
                                            while let Some(c) = box_ui.first_child() {
                                                box_ui.remove(&c);
                                            }
                                            if let Some(prev) = active_slot_ui.borrow_mut().take() {
                                                prev.pause();
                                            }
                                            let media = gtk4::MediaFile::for_filename(&path);
                                            let slot_notify = active_slot_ui.clone();
                                            media.connect_playing_notify(move |m| {
                                                if m.is_playing() {
                                                    let mut guard = slot_notify.borrow_mut();
                                                    if let Some(prev) = guard.as_ref() {
                                                        if prev != m {
                                                            prev.pause();
                                                        }
                                                    }
                                                    *guard = Some(m.clone());
                                                }
                                            });
                                            *active_slot_ui.borrow_mut() = Some(media.clone());
                                            media.play();
                                            let controls = gtk4::MediaControls::new(Some(&media));
                                            controls.set_size_request(260, -1);
                                            box_ui.append(&controls);

                                            let open_ext = gtk4::Button::with_label("Apri nel player di sistema");
                                            open_ext.add_css_class("flat");
                                            open_ext.set_halign(gtk4::Align::Start);
                                            let p = path.clone();
                                            open_ext.connect_clicked(move |_| open_file_externally(&p));
                                            box_ui.append(&open_ext);
                                        }
                                        Err(err) => {
                                            if let Some(btn_ui) = btn_ui_weak.upgrade() {
                                                btn_ui.set_sensitive(true);
                                                btn_ui.set_label("↻ Riprova audio");
                                            }
                                            ctx_err.emit(UiEvent::ErrorToast(format!("Errore audio: {err}")));
                                        }
                                    }
                                }
                            });
                        });
                    }
                    {
                        let ctx_bg = self.ctx.clone();
                        let mxc = mxc_url.clone();
                        let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                        let mime = msg.mime_type.clone();
                        ext_btn.connect_clicked(move |_| {
                            let ctx_dl = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            ctx_bg.runtime.spawn(async move {
                                let res = fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await;
                                let _ = tx.send(res);
                            });
                            let ctx_err = ctx_bg.clone();
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(path) => open_file_externally(&path),
                                        Err(err) => ctx_err.emit(UiEvent::ErrorToast(format!("Errore audio: {err}"))),
                                    }
                                }
                            });
                        });
                    }
                }
                MessageKind::File => {
                    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    let open_btn = gtk4::Button::with_label(&format!(
                        "📎 {}",
                        msg.filename.as_deref().unwrap_or(&msg.body)
                    ));
                    open_btn.add_css_class("confluo-cmd-chip");
                    let save_btn = gtk4::Button::from_icon_name("document-save-symbolic");
                    save_btn.add_css_class("flat");
                    save_btn.set_tooltip_text(Some("Salva in Download"));
                    row.append(&open_btn);
                    row.append(&save_btn);
                    bubble.append(&row);

                    let ctx_bg = self.ctx.clone();
                    let mxc = mxc_url.clone();
                    let fname = msg.filename.clone().or_else(|| Some(msg.body.clone()));
                    let mime = msg.mime_type.clone();
                    {
                        let ctx_bg = ctx_bg.clone();
                        let mxc = mxc.clone();
                        let fname = fname.clone();
                        let mime = mime.clone();
                        open_btn.connect_clicked(move |_| {
                            let ctx_dl = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            ctx_bg.runtime.spawn(async move {
                                let res = fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await;
                                let _ = tx.send(res);
                            });
                            let ctx_err = ctx_bg.clone();
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(path) => open_file_externally(&path),
                                        Err(err) => ctx_err.emit(UiEvent::ErrorToast(format!("Errore file: {err}"))),
                                    }
                                }
                            });
                        });
                    }
                    {
                        save_btn.connect_clicked(move |btn| {
                            btn.set_sensitive(false);
                            let ctx_dl = ctx_bg.clone();
                            let mxc_dl = mxc.clone();
                            let fname_dl = fname.clone();
                            let mime_dl = mime.clone();
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<std::path::PathBuf, String>>();
                            let fname_save = fname.clone();
                            let mime_save = mime.clone();
                            ctx_bg.runtime.spawn(async move {
                                let res = match fetch_or_cached_media(ctx_dl, mxc_dl, fname_dl, mime_dl).await {
                                    Ok(path) => tokio::task::spawn_blocking(move || {
                                        save_cached_file_to_downloads(&path, fname_save.as_deref(), mime_save.as_deref())
                                    })
                                    .await
                                    .map_err(|e| e.to_string())
                                    .and_then(|inner| inner),
                                    Err(err) => Err(err),
                                };
                                let _ = tx.send(res);
                            });
                            let ctx_err = ctx_bg.clone();
                            let btn_ref = btn.clone();
                            gtk4::glib::spawn_future_local(async move {
                                if let Some(res) = rx.recv().await {
                                    match res {
                                        Ok(_) => btn_ref.set_icon_name("emblem-ok-symbolic"),
                                        Err(err) => ctx_err.emit(UiEvent::ErrorToast(format!("Errore salvataggio: {err}"))),
                                    }
                                }
                                btn_ref.set_sensitive(true);
                            });
                        });
                    }
                }
                _ => {
                    let body_lbl = gtk4::Label::new(Some(&msg.body));
                    body_lbl.set_wrap(true);
                    body_lbl.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                    body_lbl.set_max_width_chars(58);
                    body_lbl.set_xalign(0.0);
                    body_lbl.set_selectable(true);
                    bubble.append(&body_lbl);
                }
            }
        } else {
            let display_body = match msg.kind {
                MessageKind::Image => format!("🖼️ {}", msg.body),
                MessageKind::Video => format!("🎬 {}", msg.body),
                MessageKind::Audio => format!("🎵 {}", msg.body),
                MessageKind::File => format!("📎 {}", msg.body),
                _ => msg.body.clone(),
            };
            let body_lbl = gtk4::Label::new(Some(&display_body));
            body_lbl.set_wrap(true);
            body_lbl.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
            body_lbl.set_max_width_chars(58);
            body_lbl.set_xalign(0.0);
            body_lbl.set_selectable(true);
            bubble.append(&body_lbl);
        }

        if msg.kind == MessageKind::Audio {
            if let (Some(event_id), Some(media_url)) =
                (msg.event_id.clone(), msg.media_url.clone())
            {
                let (transcription, is_transcribing, tx_error, auto_tx) = {
                    let data = self.ctx.data.lock().unwrap();
                    (
                        data.transcriptions.get(&event_id).cloned(),
                        data.transcribing_events.contains(&event_id),
                        data.transcription_errors.get(&event_id).cloned(),
                        data.settings.auto_transcribe_audio,
                    )
                };

                if let Some(text) = transcription {
                    let tx_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
                    tx_box.add_css_class("confluo-reply-quote");
                    tx_box.set_margin_top(4);
                    let tx_lbl = gtk4::Label::new(Some(&text));
                    tx_lbl.set_wrap(true);
                    tx_lbl.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                    tx_lbl.set_max_width_chars(56);
                    tx_lbl.set_xalign(0.0);
                    tx_lbl.set_selectable(true);
                    tx_box.append(&tx_lbl);
                    bubble.append(&tx_box);
                } else if is_transcribing {
                    let status_lbl = gtk4::Label::new(Some("Trascrizione in corso..."));
                    status_lbl.add_css_class("confluo-caption");
                    status_lbl.set_halign(gtk4::Align::Start);
                    bubble.append(&status_lbl);
                } else {
                    if auto_tx && tx_error.is_none() {
                        self.request_transcription(
                            event_id.clone(),
                            media_url.clone(),
                            msg.body.clone(),
                            msg.mime_type.clone(),
                        );
                    }
                    let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                    row_box.set_margin_top(4);
                    let btn_label = if tx_error.is_some() {
                        "Riprova trascrizione"
                    } else {
                        "Trascrivi"
                    };
                    let tx_btn = gtk4::Button::with_label(btn_label);
                    tx_btn.add_css_class("flat");
                    let mw_tx = self.clone();
                    let ev_clone = event_id.clone();
                    let url_clone = media_url.clone();
                    let fname = msg.body.clone();
                    let mime = msg.mime_type.clone();
                    tx_btn.connect_clicked(move |_| {
                        mw_tx.request_transcription(
                            ev_clone.clone(),
                            url_clone.clone(),
                            fname.clone(),
                            mime.clone(),
                        );
                    });
                    row_box.append(&tx_btn);
                    if let Some(err) = tx_error {
                        let err_lbl = gtk4::Label::new(Some(&err));
                        err_lbl.add_css_class("confluo-caption");
                        err_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                        err_lbl.set_max_width_chars(36);
                        row_box.append(&err_lbl);
                    }
                    bubble.append(&row_box);
                }
            }
        }

        let meta_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        meta_row.set_halign(gtk4::Align::End);
        if let Some(net) = msg.network {
            let is_merged_sel = self
                .ctx
                .data
                .lock()
                .unwrap()
                .selected_room_id
                .as_deref()
                .is_some_and(confluo_core::merged_chats::is_merged_room_id);
            if is_merged_sel {
                let net_lbl = gtk4::Label::new(Some(net.short_label()));
                net_lbl.add_css_class("confluo-caption");
                net_lbl.set_tooltip_text(Some(net.display_name()));
                meta_row.append(&net_lbl);
            }
        }
        let mut meta_txt = format_timestamp_ms(msg.timestamp_ms);
        if msg.is_edited {
            meta_txt.push_str(" • modificato");
        }
        if msg.is_own {
            match msg.send_status {
                confluo_core::SendStatus::Sending => meta_txt.push_str(" • …"),
                confluo_core::SendStatus::Failed => meta_txt.push_str(" • !"),
                confluo_core::SendStatus::Sent => {
                    meta_txt.push_str(if msg.is_read_by_others { " ✓✓" } else { " ✓" });
                }
            }
        }
        let meta_lbl = gtk4::Label::new(Some(&meta_txt));
        meta_lbl.add_css_class("confluo-caption");
        if msg.is_own && msg.is_read_by_others {
            meta_lbl.set_tooltip_text(Some("Letto"));
        }
        meta_row.append(&meta_lbl);
        bubble.append(&meta_row);

        // Right-click menu on bubble
        if msg.event_id.is_some() && msg.kind != MessageKind::Redacted {
            let click_right = gtk4::GestureClick::builder().button(3).build();
            let mw_ctx = self.clone();
            let msg_clone = msg.clone();
            let bubble_weak = bubble.downgrade();
            click_right.connect_pressed(move |_, _, x, y| {
                if let Some(bubble_ref) = bubble_weak.upgrade() {
                    mw_ctx.show_message_context_popover(&bubble_ref, &msg_clone, x as i32, y as i32);
                }
            });
            bubble.add_controller(click_right);
        }

        outer.append(&bubble);

        // Reactions row
        if !msg.reactions.is_empty() {
            let react_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
            react_row.set_halign(if msg.is_own {
                gtk4::Align::End
            } else {
                gtk4::Align::Start
            });
            for r in &msg.reactions {
                let pill = gtk4::Label::new(Some(&format!("{} {}", r.emoji, r.count)));
                pill.add_css_class("confluo-reaction-pill");
                if r.reacted_by_me {
                    pill.add_css_class("mine");
                }
                react_row.append(&pill);
            }
            outer.append(&react_row);
        }

        outer
    }

    fn request_transcription(
        self: &Rc<Self>,
        event_id: String,
        mxc_url: String,
        filename: String,
        mime_type: Option<String>,
    ) {
        let (creds, stt_override) = {
            let mut data = self.ctx.data.lock().unwrap();
            if data.transcriptions.contains_key(&event_id)
                || data.transcribing_events.contains(&event_id)
            {
                return;
            }
            data.transcribing_events.insert(event_id.clone());
            data.transcription_errors.remove(&event_id);
            (data.credentials.clone(), data.settings.stt_base_url.clone())
        };
        let Some(creds) = creds else {
            self.ctx.emit(UiEvent::TranscriptionFailed {
                event_id,
                error: "Sessione non attiva".into(),
            });
            return;
        };
        let ctx_bg = self.ctx.clone();
        let base_url = resolve_stt_base_url(&creds.homeserver, &stt_override);
        self.ctx.runtime.spawn(async move {
            if let Some(cached) = ctx_bg
                .stt
                .get_cached(&base_url, &creds.access_token, &event_id)
                .await
            {
                ctx_bg.emit(UiEvent::TranscriptionReady {
                    event_id,
                    text: cached,
                });
                return;
            }
            let bytes = match ctx_bg.matrix.download_media(&creds, &mxc_url).await {
                Ok(b) => b,
                Err(err) => {
                    ctx_bg.emit(UiEvent::TranscriptionFailed {
                        event_id,
                        error: format!("Download audio fallito: {err}"),
                    });
                    return;
                }
            };
            match ctx_bg
                .stt
                .transcribe(
                    &base_url,
                    &creds.access_token,
                    bytes,
                    &filename,
                    mime_type.as_deref(),
                    Some(&event_id),
                )
                .await
            {
                Ok(text) => ctx_bg.emit(UiEvent::TranscriptionReady { event_id, text }),
                Err(err) => ctx_bg.emit(UiEvent::TranscriptionFailed {
                    event_id,
                    error: err.to_string(),
                }),
            }
        });
    }

    fn show_message_context_popover(
        self: &Rc<Self>,
        anchor: &gtk4::Box,
        msg: &ChatMessage,
        x: i32,
        y: i32,
    ) {
        let Some(event_id) = msg.event_id.clone() else {
            return;
        };
        let popover = gtk4::Popover::new();
        popover.set_parent(anchor);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));

        let menu = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        menu.set_margin_top(6);
        menu.set_margin_bottom(6);
        menu.set_margin_start(6);
        menu.set_margin_end(6);

        // Quick reactions bar
        let emoji_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        for emoji in ["❤️", "👍", "😂", "🔥"] {
            let btn = gtk4::Button::with_label(emoji);
            btn.add_css_class("flat");
            let mw = self.clone();
            let rid = msg.room_id.clone();
            let eid = event_id.clone();
            let em = emoji.to_string();
            let pop = popover.downgrade();
            btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                let creds = mw.ctx.data.lock().unwrap().credentials.clone();
                if let Some(creds) = creds {
                    let ctx = mw.ctx.clone();
                    let rid = rid.clone();
                    let eid = eid.clone();
                    let em = em.clone();
                    ctx.runtime.spawn(async move {
                        let _ = ctx.matrix.send_reaction(&creds, &rid, &eid, &em).await;
                    });
                }
            });
            emoji_row.append(&btn);
        }
        menu.append(&emoji_row);

        let copy_btn = gtk4::Button::with_label("Copia");
        copy_btn.add_css_class("flat");
        {
            let mw = self.clone();
            let body = msg.body.clone();
            let pop = popover.downgrade();
            copy_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                if let Some(display) = gdk::Display::default() {
                    display.clipboard().set_text(&body);
                    mw.ctx.emit(UiEvent::InfoToast("Messaggio copiato negli appunti".into()));
                }
            });
        }
        menu.append(&copy_btn);

        let reply_btn = gtk4::Button::with_label("Rispondi");
        reply_btn.add_css_class("flat");
        {
            let mw = self.clone();
            let eid = event_id.clone();
            let sender = msg.sender_name.clone();
            let preview = msg.body.clone();
            let msg_room_id = msg.room_id.clone();
            let pop = popover.downgrade();
            reply_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                if !msg_room_id.is_empty() {
                    mw.ctx.data.lock().unwrap().active_outgoing_room_id =
                        Some(msg_room_id.clone());
                    mw.render_active_chat_with_scroll(false);
                }
                mw.set_composer_mode(ComposerMode::Reply {
                    room_id: msg_room_id.clone(),
                    event_id: eid.clone(),
                    sender: sender.clone(),
                    preview: preview.clone(),
                });
                mw.composer_view.grab_focus();
            });
        }
        menu.append(&reply_btn);

        if msg.is_own {
            let edit_btn = gtk4::Button::with_label("Modifica");
            edit_btn.add_css_class("flat");
            let mw = self.clone();
            let eid = event_id.clone();
            let orig = msg.body.clone();
            let msg_room_id = msg.room_id.clone();
            let pop = popover.downgrade();
            edit_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                if !msg_room_id.is_empty() {
                    mw.ctx.data.lock().unwrap().active_outgoing_room_id =
                        Some(msg_room_id.clone());
                    mw.render_active_chat_with_scroll(false);
                }
                mw.set_composer_mode(ComposerMode::Edit {
                    room_id: msg_room_id.clone(),
                    event_id: eid.clone(),
                    original_body: orig.clone(),
                });
                mw.composer_view.buffer().set_text(&orig);
                mw.composer_view.grab_focus();
            });
            menu.append(&edit_btn);

            let del_btn = gtk4::Button::with_label("Elimina");
            del_btn.add_css_class("flat");
            del_btn.add_css_class("destructive-action");
            let mw = self.clone();
            let rid = msg.room_id.clone();
            let eid = event_id;
            let pop = popover.downgrade();
            del_btn.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                let creds = mw.ctx.data.lock().unwrap().credentials.clone();
                if let Some(creds) = creds {
                    let ctx_bg = mw.ctx.clone();
                    let rid = rid.clone();
                    let eid = eid.clone();
                    mw.ctx.runtime.spawn(async move {
                        if let Err(err) = ctx_bg.matrix.redact_event(&creds, &rid, &eid, None).await {
                            ctx_bg.emit(UiEvent::ErrorToast(format!("Eliminazione fallita: {err}")));
                        }
                    });
                }
            });
            menu.append(&del_btn);
        }

        popover.set_child(Some(&menu));
        popover.connect_closed(|p| p.unparent());
        popover.popup();
    }

    fn set_composer_mode(&self, mode: ComposerMode) {
        match &mode {
            ComposerMode::Normal => {
                self.context_banner.set_visible(false);
            }
            ComposerMode::Reply { sender, preview, .. } => {
                self.context_banner_label
                    .set_text(&format!("Risposta a {sender}: {preview}"));
                self.context_banner.set_visible(true);
            }
            ComposerMode::Edit { original_body, .. } => {
                self.context_banner_label
                    .set_text(&format!("Modifica messaggio: {original_body}"));
                self.context_banner.set_visible(true);
            }
        }
        self.ctx.data.lock().unwrap().composer_mode = mode;
    }

    fn stage_pending_attachment(&self, att: PendingAttachment) {
        while let Some(child) = self.attachment_preview_box.first_child() {
            self.attachment_preview_box.remove(&child);
        }
        if att.mime.starts_with("image/") {
            let gbytes = gtk4::glib::Bytes::from(&att.bytes);
            if let Ok(texture) = gdk::Texture::from_bytes(&gbytes) {
                let pic = gtk4::Picture::for_paintable(&texture);
                pic.set_size_request(48, 48);
                pic.set_can_shrink(true);
                pic.set_content_fit(gtk4::ContentFit::Cover);
                self.attachment_preview_box.append(&pic);
            } else {
                let icon = gtk4::Image::from_icon_name("image-x-generic-symbolic");
                icon.set_pixel_size(32);
                self.attachment_preview_box.append(&icon);
            }
        } else {
            let icon_name = if att.mime.starts_with("video/") {
                "video-x-generic-symbolic"
            } else if att.mime.starts_with("audio/") {
                "audio-x-generic-symbolic"
            } else {
                "mail-attachment-symbolic"
            };
            let icon = gtk4::Image::from_icon_name(icon_name);
            icon.set_pixel_size(32);
            self.attachment_preview_box.append(&icon);
        }

        self.attachment_title_label.set_text(&att.filename);
        let size_label = format_file_size(att.bytes.len());
        self.attachment_meta_label.set_text(&format!(
            "{} • {} • Invio per spedire, Esc per annullare",
            att.mime, size_label
        ));
        *self.pending_attachment.borrow_mut() = Some(att);
        self.attachment_banner.set_visible(true);
        self.composer_view.grab_focus();
    }

    fn clear_pending_attachment(&self) {
        *self.pending_attachment.borrow_mut() = None;
        while let Some(child) = self.attachment_preview_box.first_child() {
            self.attachment_preview_box.remove(&child);
        }
        self.attachment_banner.set_visible(false);
    }

    fn submit_composer(&self) {
        let buffer = self.composer_view.buffer();
        let text = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string();
        let trimmed = text.trim().to_string();
        let pending = self.pending_attachment.borrow_mut().take();
        if pending.is_some() {
            while let Some(child) = self.attachment_preview_box.first_child() {
                self.attachment_preview_box.remove(&child);
            }
            self.attachment_banner.set_visible(false);
        }

        if let Some(att) = pending {
            Self::send_media_bytes_with_ctx(self.ctx.clone(), att.filename, att.mime, att.bytes);
            if trimmed.is_empty() {
                return;
            }
        }

        if trimmed.is_empty() {
            return;
        }
        buffer.set_text("");

        let (creds, room_id, mode, mention_candidates) = {
            let mut data = self.ctx.data.lock().unwrap();
            let mode = std::mem::replace(&mut data.composer_mode, ComposerMode::Normal);
            let rid = match &mode {
                ComposerMode::Reply { room_id, .. } | ComposerMode::Edit { room_id, .. }
                    if !room_id.is_empty() =>
                {
                    Some(room_id.clone())
                }
                _ => data.resolve_real_outgoing_room_id(),
            };
            let candidates = rid
                .as_deref()
                .and_then(|id| data.timelines.get(id))
                .map(|msgs| {
                    msgs.iter()
                        .filter(|m| !m.is_own && !m.sender_id.is_empty() && !m.sender_name.is_empty())
                        .map(|m| confluo_core::mentions::MentionCandidate {
                            user_id: m.sender_id.clone(),
                            display_name: m.sender_name.clone(),
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            (data.credentials.clone(), rid, mode, candidates)
        };
        self.context_banner.set_visible(false);

        let (Some(creds), Some(room_id)) = (creds, room_id) else {
            return;
        };
        let ctx_bg = self.ctx.clone();
        self.ctx.runtime.spawn(async move {
            let res = match mode {
                ComposerMode::Normal => {
                    ctx_bg
                        .matrix
                        .send_text_with_mentions(&creds, &room_id, &trimmed, None, &mention_candidates)
                        .await
                }
                ComposerMode::Reply { event_id, .. } => {
                    ctx_bg
                        .matrix
                        .send_text_with_mentions(
                            &creds,
                            &room_id,
                            &trimmed,
                            Some(&event_id),
                            &mention_candidates,
                        )
                        .await
                }
                ComposerMode::Edit { event_id, .. } => {
                    ctx_bg.matrix
                        .edit_message(&creds, &room_id, &event_id, &trimmed)
                        .await
                }
            };
            if let Err(err) = res {
                ctx_bg.emit(UiEvent::ErrorToast(format!("Invio fallito: {err}")));
            }
        });
    }

    fn open_merge_dialog(self: &Rc<Self>) {
        let (selected_id, existing_group, candidate_rooms) = {
            let data = self.ctx.data.lock().unwrap();
            let Some(sel) = data.selected_room_id.clone() else {
                return;
            };
            let existing = confluo_core::merged_chats::extract_merged_group_id(&sel)
                .and_then(|gid| data.merged_chats.groups.iter().find(|g| g.id == gid).cloned());
            let mut candidates: Vec<ChatRoomSummary> = data
                .rooms
                .values()
                .filter(|r| r.is_conversation() && r.network != BridgeNetwork::Email)
                .cloned()
                .collect();
            candidates.sort_by(|a, b| b.last_timestamp_ms.cmp(&a.last_timestamp_ms));
            (sel, existing, candidates)
        };

        let dialog = adw::Window::builder()
            .transient_for(&self.window)
            .modal(true)
            .title(if existing_group.is_some() {
                "Gestisci chat unita"
            } else {
                "Unisci chat"
            })
            .default_width(420)
            .default_height(460)
            .build();

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        root.set_margin_top(14);
        root.set_margin_bottom(14);
        root.set_margin_start(14);
        root.set_margin_end(14);

        let name_entry = gtk4::Entry::builder()
            .placeholder_text("Nome personalizzato (opzionale)")
            .build();
        if let Some(ref grp) = existing_group {
            name_entry.set_text(&grp.custom_name);
        }
        root.append(&name_entry);

        let list_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        let selected_set: Rc<RefCell<HashSet<String>>> = Rc::new(RefCell::new(
            if let Some(ref grp) = existing_group {
                grp.room_ids.iter().cloned().collect()
            } else {
                [selected_id.clone()].into_iter().collect()
            },
        ));
        let selected_default: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(
            existing_group
                .as_ref()
                .and_then(|g| g.default_room_id.clone())
                .or_else(|| Some(selected_id.clone())),
        ));
        let candidates_rc = Rc::new(candidate_rooms);

        let default_section = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        let default_lbl = gtk4::Label::new(Some("Canale predefinito"));
        default_lbl.add_css_class("confluo-caption");
        default_lbl.set_halign(gtk4::Align::Start);
        default_section.append(&default_lbl);
        let default_chips_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let default_chips_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&default_chips_box)
            .build();
        default_section.append(&default_chips_scroll);
        root.append(&default_section);

        Self::rebuild_merge_default_chips(
            &default_section,
            &default_chips_box,
            &candidates_rc,
            &selected_set,
            &selected_default,
        );

        for room in candidates_rc.iter() {
            let chk = gtk4::CheckButton::with_label(&format!(
                "{} ({})",
                room.display_name,
                room.network.display_name()
            ));
            chk.set_active(selected_set.borrow().contains(&room.id));
            let rid = room.id.clone();
            let sel_ref = selected_set.clone();
            let def_ref = selected_default.clone();
            let cands_ref = candidates_rc.clone();
            let sec_ref = default_section.clone();
            let chips_ref = default_chips_box.clone();
            chk.connect_toggled(move |c| {
                {
                    let mut set = sel_ref.borrow_mut();
                    if c.is_active() {
                        set.insert(rid.clone());
                    } else {
                        set.remove(&rid);
                    }
                }
                Self::rebuild_merge_default_chips(
                    &sec_ref,
                    &chips_ref,
                    &cands_ref,
                    &sel_ref,
                    &def_ref,
                );
            });
            list_box.append(&chk);
        }

        let scroll = gtk4::ScrolledWindow::builder()
            .vexpand(true)
            .child(&list_box)
            .build();
        root.append(&scroll);

        let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        actions.set_halign(gtk4::Align::End);

        if let Some(ref grp) = existing_group {
            let unmerge_btn = gtk4::Button::with_label("Dividi chat");
            unmerge_btn.add_css_class("destructive-action");
            let mw_ref = self.clone();
            let dlg_weak = dialog.downgrade();
            let gid = grp.id.clone();
            let auto_key = grp.auto_merge_key.clone();
            unmerge_btn.connect_clicked(move |_| {
                let (payload, creds) = {
                    let mut data = mw_ref.ctx.data.lock().unwrap();
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0);
                    data.merged_chats.groups.retain(|g| g.id != gid);
                    if let Some(ref key) = auto_key {
                        if !data.merged_chats.excluded_auto_merge_keys.contains(key) {
                            data.merged_chats.excluded_auto_merge_keys.push(key.clone());
                        }
                    }
                    data.merged_chats.updated_at_ms = now_ms;
                    data.save_merged_chats_locally();
                    data.selected_room_id = None;
                    data.active_outgoing_room_id = None;
                    (data.merged_chats.clone(), data.credentials.clone())
                };
                if let Some(creds) = creds {
                    let ctx_bg = mw_ref.ctx.clone();
                    ctx_bg.runtime.spawn(async move {
                        let _ = ctx_bg
                            .matrix
                            .put_merged_chats_account_data(&creds, &payload)
                            .await;
                    });
                }
                mw_ref.render_room_list();
                mw_ref.render_active_chat();
                if let Some(dlg_ref) = dlg_weak.upgrade() {
                    dlg_ref.close();
                }
            });
            actions.append(&unmerge_btn);
        }

        let save_btn = gtk4::Button::with_label(if existing_group.is_some() {
            "Salva"
        } else {
            "Unisci"
        });
        save_btn.add_css_class("suggested-action");
        {
            let mw_ref = self.clone();
            let dlg_weak = dialog.downgrade();
            let sel_ref = selected_set.clone();
            let def_ref = selected_default.clone();
            let cands_ref = candidates_rc.clone();
            let name_ref = name_entry.clone();
            let existing_id = existing_group.as_ref().map(|g| g.id.clone());
            save_btn.connect_clicked(move |_| {
                let selected_snapshot = sel_ref.borrow();
                let ids: Vec<String> = cands_ref
                    .iter()
                    .filter(|r| selected_snapshot.contains(&r.id))
                    .map(|r| r.id.clone())
                    .collect();
                drop(selected_snapshot);
                if ids.len() < 2 {
                    mw_ref.ctx.emit(UiEvent::ErrorToast(
                        "Seleziona almeno 2 chat da unire".to_string(),
                    ));
                    return;
                }
                let chosen_default = def_ref
                    .borrow()
                    .clone()
                    .filter(|id| ids.iter().any(|x| x == id))
                    .or_else(|| ids.first().cloned());
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                let gid = existing_id
                    .clone()
                    .unwrap_or_else(|| format!("linux-{now_ms}"));
                let merged_id = confluo_core::merged_chats::merged_room_id_for(&gid);
                let group = confluo_core::merged_chats::MergedChatGroup {
                    id: gid.clone(),
                    custom_name: name_ref.text().trim().to_string(),
                    default_room_id: chosen_default,
                    room_ids: ids,
                    updated_at_ms: now_ms,
                    is_auto_merged: false,
                    auto_merge_key: None,
                };
                let (payload, creds) = {
                    let mut data = mw_ref.ctx.data.lock().unwrap();
                    let selected_set_ids: HashSet<&str> =
                        group.room_ids.iter().map(String::as_str).collect();
                    for other in &mut data.merged_chats.groups {
                        if other.id != gid {
                            let before_len = other.room_ids.len();
                            other
                                .room_ids
                                .retain(|rid| !selected_set_ids.contains(rid.as_str()));
                            if other.room_ids.len() != before_len {
                                let default_valid = other
                                    .default_room_id
                                    .as_deref()
                                    .is_some_and(|def| other.room_ids.iter().any(|r| r == def));
                                if !default_valid {
                                    other.default_room_id = other.room_ids.first().cloned();
                                }
                                other.updated_at_ms = now_ms;
                            }
                        }
                    }
                    data.merged_chats
                        .groups
                        .retain(|g| g.id != gid && g.room_ids.len() >= 2);
                    data.merged_chats.groups.push(group);
                    data.merged_chats.updated_at_ms = now_ms;
                    data.save_merged_chats_locally();
                    (data.merged_chats.clone(), data.credentials.clone())
                };
                if let Some(creds) = creds {
                    let ctx_bg = mw_ref.ctx.clone();
                    ctx_bg.runtime.spawn(async move {
                        let _ = ctx_bg
                            .matrix
                            .put_merged_chats_account_data(&creds, &payload)
                            .await;
                    });
                }
                mw_ref.select_room(&merged_id);
                if let Some(dlg_ref) = dlg_weak.upgrade() {
                    dlg_ref.close();
                }
            });
        }
        actions.append(&save_btn);
        root.append(&actions);
        dialog.set_content(Some(&root));
        dialog.present();
    }

    fn rebuild_merge_default_chips(
        default_section: &gtk4::Box,
        default_chips_box: &gtk4::Box,
        candidates: &Rc<Vec<ChatRoomSummary>>,
        selected_set: &Rc<RefCell<HashSet<String>>>,
        selected_default: &Rc<RefCell<Option<String>>>,
    ) {
        while let Some(child) = default_chips_box.first_child() {
            default_chips_box.remove(&child);
        }

        let selected_rooms: Vec<&ChatRoomSummary> = {
            let set = selected_set.borrow();
            candidates.iter().filter(|r| set.contains(&r.id)).collect()
        };

        if selected_rooms.len() < 2 {
            default_section.set_visible(false);
            return;
        }

        let effective_default = {
            let mut def = selected_default.borrow_mut();
            let valid = def
                .as_deref()
                .is_some_and(|id| selected_rooms.iter().any(|r| r.id == id));
            if !valid {
                *def = selected_rooms.first().map(|r| r.id.clone());
            }
            def.clone()
        };

        let mut network_counts: HashMap<BridgeNetwork, usize> = HashMap::new();
        for r in &selected_rooms {
            *network_counts.entry(r.network).or_insert(0) += 1;
        }

        for r in selected_rooms {
            let is_def = effective_default.as_deref() == Some(r.id.as_str());
            let has_dup = network_counts.get(&r.network).copied().unwrap_or(0) > 1;
            let label = if has_dup {
                format!("{} · {}", r.network.display_name(), r.display_name)
            } else {
                r.network.display_name().to_string()
            };
            let btn = Self::build_channel_chip_button(r.network, &label, is_def, is_def);
            let sec_weak = default_section.downgrade();
            let chips_weak = default_chips_box.downgrade();
            let cands_ref = candidates.clone();
            let sel_ref = selected_set.clone();
            let def_ref = selected_default.clone();
            let rid = r.id.clone();
            btn.connect_clicked(move |_| {
                let (Some(sec_ref), Some(chips_ref)) =
                    (sec_weak.upgrade(), chips_weak.upgrade())
                else {
                    return;
                };
                *def_ref.borrow_mut() = Some(rid.clone());
                Self::rebuild_merge_default_chips(
                    &sec_ref,
                    &chips_ref,
                    &cands_ref,
                    &sel_ref,
                    &def_ref,
                );
            });
            default_chips_box.append(&btn);
        }
        default_section.set_visible(true);
    }

    fn send_plain_text(&self, text: &str) {
        let (creds, room_id) = {
            let data = self.ctx.data.lock().unwrap();
            (data.credentials.clone(), data.selected_room_id.clone())
        };
        let (Some(creds), Some(room_id)) = (creds, room_id) else {
            return;
        };
        let ctx_bg = self.ctx.clone();
        let body = text.to_string();
        self.ctx.runtime.spawn(async move {
            if let Err(err) = ctx_bg.matrix.send_text(&creds, &room_id, &body).await {
                ctx_bg.emit(UiEvent::ErrorToast(format!("Invio comando fallito: {err}")));
            }
        });
    }

    fn try_paste_clipboard_media(&self) -> bool {
        let has_active_room = self.ctx.data.lock().unwrap().selected_room_id.is_some();
        if !has_active_room {
            return false;
        }
        let Some(display) = gdk::Display::default() else {
            return false;
        };
        let clipboard = display.clipboard();
        let formats = clipboard.formats();

        if formats.contains_type(gdk::FileList::static_type()) {
            let ctx = self.ctx.clone();
            clipboard.read_value_async(
                gdk::FileList::static_type(),
                gtk4::glib::Priority::DEFAULT,
                gio::Cancellable::NONE,
                move |res| {
                    if let Ok(value) = res {
                        if let Ok(file_list) = value.get::<gdk::FileList>() {
                            let paths: Vec<std::path::PathBuf> = file_list
                                .files()
                                .into_iter()
                                .filter_map(|f| f.path())
                                .collect();
                            if paths.len() == 1 {
                                Self::stage_file_path_with_ctx(ctx.clone(), paths[0].clone());
                            } else {
                                for path in paths {
                                    Self::send_file_path_with_ctx(ctx.clone(), path);
                                }
                            }
                        }
                    }
                },
            );
            return true;
        }

        let has_image = formats.contains_type(gdk::Texture::static_type())
            || formats.contain_mime_type("image/png")
            || formats.contain_mime_type("image/jpeg")
            || formats.contain_mime_type("image/webp")
            || formats.contain_mime_type("image/bmp");
        if has_image {
            let ctx = self.ctx.clone();
            clipboard.read_texture_async(gio::Cancellable::NONE, move |res| {
                match res {
                    Ok(Some(texture)) => {
                        let png_bytes = texture.save_to_png_bytes();
                        let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
                        let filename = format!("immagine-{ts}.png");
                        ctx.emit(UiEvent::StageAttachment(PendingAttachment {
                            filename,
                            mime: "image/png".to_string(),
                            bytes: png_bytes.to_vec(),
                        }));
                    }
                    Ok(None) => {}
                    Err(err) => {
                        ctx.emit(UiEvent::ErrorToast(format!(
                            "Impossibile leggere immagine dagli appunti: {err}"
                        )));
                    }
                }
            });
            return true;
        }

        false
    }

    fn stage_file_path(&self, path: std::path::PathBuf) {
        Self::stage_file_path_with_ctx(self.ctx.clone(), path);
    }

    fn stage_file_path_with_ctx(ctx: AppContext, path: std::path::PathBuf) {
        let has_session = {
            let data = ctx.data.lock().unwrap();
            data.credentials.is_some() && data.selected_room_id.is_some()
        };
        if !has_session {
            return;
        }
        let ctx_bg = ctx.clone();
        ctx.runtime.spawn(async move {
            match tokio::fs::read(&path).await {
                Ok(bytes) => {
                    let filename = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("allegato")
                        .to_string();
                    let mime = guess_mime(&filename).to_string();
                    ctx_bg.emit(UiEvent::StageAttachment(PendingAttachment {
                        filename,
                        mime,
                        bytes,
                    }));
                }
                Err(err) => ctx_bg.emit(UiEvent::ErrorToast(format!(
                    "Impossibile leggere il file: {err}"
                ))),
            }
        });
    }

    fn send_file_path(&self, path: std::path::PathBuf) {
        Self::send_file_path_with_ctx(self.ctx.clone(), path);
    }

    fn send_file_path_with_ctx(ctx: AppContext, path: std::path::PathBuf) {
        let (creds, room_id) = {
            let data = ctx.data.lock().unwrap();
            (data.credentials.clone(), data.selected_room_id.clone())
        };
        let (Some(_), Some(_)) = (creds, room_id) else {
            return;
        };
        let ctx_bg = ctx.clone();
        ctx.runtime.spawn(async move {
            match tokio::fs::read(&path).await {
                Ok(bytes) => {
                    let filename = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("allegato")
                        .to_string();
                    let mime = guess_mime(&filename).to_string();
                    Self::send_media_bytes_with_ctx(ctx_bg, filename, mime, bytes);
                }
                Err(err) => ctx_bg.emit(UiEvent::ErrorToast(format!(
                    "Impossibile leggere il file: {err}"
                ))),
            }
        });
    }

    fn send_media_bytes_with_ctx(ctx: AppContext, filename: String, mime: String, bytes: Vec<u8>) {
        let (creds, room_id) = {
            let data = ctx.data.lock().unwrap();
            (data.credentials.clone(), data.resolve_real_outgoing_room_id())
        };
        let (Some(creds), Some(room_id)) = (creds, room_id) else {
            return;
        };
        let ctx_bg = ctx.clone();
        ctx.runtime.spawn(async move {
            let size = bytes.len();
            match ctx_bg
                .matrix
                .upload_media(&creds, &filename, &mime, bytes)
                .await
            {
                Ok(mxc) => {
                    if let Err(err) = ctx_bg
                        .matrix
                        .send_media_message(&creds, &room_id, &mxc, &filename, &mime, size)
                        .await
                    {
                        ctx_bg.emit(UiEvent::ErrorToast(format!(
                            "Invio allegato fallito: {err}"
                        )));
                    } else {
                        ctx_bg.emit(UiEvent::InfoToast(format!("Allegato inviato: {filename}")));
                    }
                }
                Err(err) => ctx_bg.emit(UiEvent::ErrorToast(format!(
                    "Upload fallito: {err}"
                ))),
            }
        });
    }

    fn open_file_attachment_dialog(&self) {
        let dialog = gtk4::FileDialog::builder()
            .title("Seleziona file da inviare")
            .build();
        let ctx = self.ctx.clone();
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            Self::stage_file_path_with_ctx(ctx, path);
        });
    }

    fn ensure_initial_history_for_room(&self, room_id: &str) {
        const INITIAL_TARGET_VISIBLE: usize = 50;
        const MAX_ROUNDS: usize = 4;
        let (creds, initial_count, initial_prev) = {
            let data = self.ctx.data.lock().unwrap();
            let count = data.timelines.get(room_id).map(|v| v.len()).unwrap_or(0);
            let pb = data.prev_batches.get(room_id).cloned();
            (data.credentials.clone(), count, pb)
        };
        let (Some(creds), Some(mut from)) = (creds, initial_prev) else {
            return;
        };
        if initial_count >= INITIAL_TARGET_VISIBLE {
            return;
        }
        let ctx_bg = self.ctx.clone();
        let rid = room_id.to_string();
        self.ctx.runtime.spawn(async move {
            let mut loaded_total = initial_count;
            for _ in 0..MAX_ROUNDS {
                if loaded_total >= INITIAL_TARGET_VISIBLE {
                    break;
                }
                match ctx_bg.matrix.paginate_messages(&creds, &rid, &from, 50).await {
                    Ok((messages, next_prev)) => {
                        let count = messages.len();
                        let should_stop = next_prev
                            .as_deref()
                            .map(|p| p.is_empty() || p == from.as_str())
                            .unwrap_or(true);
                        let next_token = next_prev.clone();
                        ctx_bg.emit(UiEvent::OlderMessagesLoaded {
                            room_id: rid.clone(),
                            messages,
                            prev_batch: next_prev,
                        });
                        loaded_total += count;
                        if should_stop {
                            break;
                        }
                        if let Some(pb) = next_token {
                            from = pb;
                        } else {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    fn paginate_current_room(&self) {
        let (creds, targets) = {
            let data = self.ctx.data.lock().unwrap();
            let targets: Vec<(String, String)> = data
                .selected_room_id
                .as_deref()
                .map(|sel| {
                    data.member_room_ids_for_selection(sel)
                        .into_iter()
                        .filter_map(|mid| {
                            data.prev_batches
                                .get(&mid)
                                .cloned()
                                .map(|pb| (mid, pb))
                        })
                        .collect()
                })
                .unwrap_or_default();
            (data.credentials.clone(), targets)
        };
        let Some(creds) = creds else {
            return;
        };
        for (room_id, from) in targets {
            let ctx_bg = self.ctx.clone();
            let creds_bg = creds.clone();
            self.ctx.runtime.spawn(async move {
                match ctx_bg.matrix.paginate_messages(&creds_bg, &room_id, &from, 50).await {
                    Ok((messages, prev_batch)) => {
                        ctx_bg.emit(UiEvent::OlderMessagesLoaded {
                            room_id,
                            messages,
                            prev_batch,
                        });
                    }
                    Err(err) => {
                        ctx_bg.emit(UiEvent::ErrorToast(format!(
                            "Caricamento cronologia fallito: {err}"
                        )));
                    }
                }
            });
        }
    }

    fn open_new_chat_dialog(self: &Rc<Self>) {
        let dlg = adw::Window::builder()
            .transient_for(&self.window)
            .modal(true)
            .title("Nuova chat")
            .default_width(440)
            .default_height(460)
            .build();

        let toolbar = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new("Nuova chat", "Cerca utenti Matrix")));
        toolbar.add_top_bar(&header);

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        body.set_margin_top(14);
        body.set_margin_bottom(14);
        body.set_margin_start(14);
        body.set_margin_end(14);

        let entry = gtk4::SearchEntry::new();
        entry.set_placeholder_text(Some("Nome o @utente:server.tld"));
        entry.add_css_class("confluo-search-entry");
        body.append(&entry);

        let results = gtk4::ListBox::new();
        results.add_css_class("boxed-list");
        let scroll = gtk4::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .build();
        scroll.set_child(Some(&results));
        body.append(&scroll);

        *self.search_results_list.borrow_mut() = Some(results.clone());

        let ctx_search = self.ctx.clone();
        entry.connect_search_changed(move |e| {
            let q = e.text().to_string();
            if q.trim().len() < 2 {
                return;
            }
            let creds = ctx_search.data.lock().unwrap().credentials.clone();
            if let Some(creds) = creds {
                let ctx_bg = ctx_search.clone();
                ctx_search.runtime.spawn(async move {
                    if let Ok(hits) = ctx_bg.matrix.search_users(&creds, &q, 15).await {
                        ctx_bg.emit(UiEvent::UserSearchResults(hits));
                    }
                });
            }
        });

        let dlg_close = dlg.downgrade();
        let ctx_dm = self.ctx.clone();
        entry.connect_activate(move |e| {
            let uid = e.text().trim().to_string();
            if uid.starts_with('@') && uid.contains(':') {
                let creds = ctx_dm.data.lock().unwrap().credentials.clone();
                if let Some(creds) = creds {
                    let ctx_bg = ctx_dm.clone();
                    ctx_dm.runtime.spawn(async move {
                        match ctx_bg.matrix.create_direct_room(&creds, &uid).await {
                            Ok(rid) => ctx_bg.emit(UiEvent::RoomOpened(rid)),
                            Err(err) => ctx_bg.emit(UiEvent::ErrorToast(err.to_string())),
                        }
                    });
                    if let Some(dlg_ref) = dlg_close.upgrade() {
                        dlg_ref.close();
                    }
                }
            }
        });

        let list_slot = self.search_results_list.clone();
        dlg.connect_close_request(move |_| {
            *list_slot.borrow_mut() = None;
            gtk4::glib::Propagation::Proceed
        });

        toolbar.set_content(Some(&body));
        dlg.set_content(Some(&toolbar));
        dlg.present();
    }

    fn populate_user_search_results(&self, list: &gtk4::ListBox, hits: Vec<UserSearchHit>) {
        while let Some(c) = list.first_child() {
            list.remove(&c);
        }
        for hit in hits {
            let title = hit.display_name.as_deref().unwrap_or(&hit.user_id);
            let row = adw::ActionRow::builder()
                .title(title)
                .subtitle(&hit.user_id)
                .activatable(true)
                .build();
            let ctx = self.ctx.clone();
            let uid = hit.user_id.clone();
            row.connect_activated(move |activated_row| {
                let creds = ctx.data.lock().unwrap().credentials.clone();
                if let Some(creds) = creds {
                    let ctx_bg = ctx.clone();
                    let uid = uid.clone();
                    ctx.runtime.spawn(async move {
                        match ctx_bg.matrix.create_direct_room(&creds, &uid).await {
                            Ok(rid) => ctx_bg.emit(UiEvent::RoomOpened(rid)),
                            Err(err) => ctx_bg.emit(UiEvent::ErrorToast(err.to_string())),
                        }
                    });
                }
                if let Some(root) = activated_row.root() {
                    if let Ok(win) = root.downcast::<gtk4::Window>() {
                        win.close();
                    }
                }
            });
            list.append(&row);
        }
    }
}

fn attach_horizontal_wheel_scroll(scroll: &gtk4::ScrolledWindow) {
    let scroll_ctrl =
        gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    let hadj = scroll.hadjustment();
    scroll_ctrl.connect_scroll(move |_ctrl, _dx, dy| {
        let step = dy * 48.0;
        let max = (hadj.upper() - hadj.page_size()).max(0.0);
        let next = (hadj.value() + step).clamp(0.0, max);
        hadj.set_value(next);
        gtk4::glib::Propagation::Stop
    });
    scroll.add_controller(scroll_ctrl);
}

fn make_rail_button(icon_name: &str, tooltip: &str, active: bool) -> gtk4::Button {
    let btn = gtk4::Button::from_icon_name(icon_name);
    btn.set_tooltip_text(Some(tooltip));
    btn.add_css_class("confluo-rail-btn");
    if active {
        btn.add_css_class("active");
    }
    btn
}

fn make_seg_button(label: &str, active: bool) -> gtk4::Button {
    let btn = gtk4::Button::with_label(label);
    btn.add_css_class("confluo-seg-btn");
    if active {
        btn.add_css_class("active");
    }
    btn
}

fn make_filter_chip(net: Option<BridgeNetwork>, active: bool) -> gtk4::Button {
    let btn = gtk4::Button::new();
    btn.add_css_class("confluo-filter-chip");
    if active {
        btn.add_css_class("active");
    }
    let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    if let Some(network) = net {
        let dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        dot.add_css_class(&format!("net-dot-{}", network.short_label().to_lowercase()));
        dot.set_valign(gtk4::Align::Center);
        hbox.append(&dot);
        hbox.append(&gtk4::Label::new(Some(network.display_name())));
    } else {
        hbox.append(&gtk4::Label::new(Some("Tutte")));
    }
    btn.set_child(Some(&hbox));
    btn
}

fn media_cache_path(
    mxc_url: &str,
    filename: Option<&str>,
    mime_type: Option<&str>,
) -> std::path::PathBuf {
    let dir = gtk4::glib::user_cache_dir().join("confluo").join("media");
    let safe_key: String = mxc_url
        .trim_start_matches("mxc://")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let ext = confluo_core::attachments::extension_for_media(filename, mime_type);
    dir.join(format!("{safe_key}.{ext}"))
}

fn save_cached_file_to_downloads(
    cached_path: &std::path::Path,
    filename: Option<&str>,
    mime_type: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let downloads_dir = gtk4::glib::user_special_dir(gtk4::glib::UserDirectory::Downloads)
        .unwrap_or_else(|| gtk4::glib::home_dir().join("Downloads"));
    std::fs::create_dir_all(&downloads_dir).map_err(|e| e.to_string())?;
    let safe_name = confluo_core::attachments::sanitize_attachment_filename(filename, mime_type);
    let dest = confluo_core::attachments::unique_download_path(&downloads_dir, &safe_name);
    std::fs::copy(cached_path, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

async fn fetch_or_cached_media(
    ctx: AppContext,
    mxc_url: String,
    filename: Option<String>,
    mime_type: Option<String>,
) -> Result<std::path::PathBuf, String> {
    let path = media_cache_path(&mxc_url, filename.as_deref(), mime_type.as_deref());
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Ok(path);
    }
    let creds = ctx
        .data
        .lock()
        .unwrap()
        .credentials
        .clone()
        .ok_or_else(|| "Sessione non autenticata".to_string())?;
    let bytes = ctx
        .matrix
        .download_media(&creds, &mxc_url)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = path.with_extension(format!("tmp.{}.{nonce}", std::process::id()));
    if let Err(err) = tokio::fs::write(&tmp_path, &bytes).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err.to_string());
    }
    if let Err(err) = tokio::fs::rename(&tmp_path, &path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err.to_string());
    }
    Ok(path)
}

fn open_file_externally(path: &std::path::Path) {
    let uri = gio::File::for_path(path).uri();
    let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
}

fn format_file_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn guess_mime(filename: &str) -> &'static str {
    let lower = filename.to_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".bmp") {
        "image/bmp"
    } else if lower.ends_with(".heic") || lower.ends_with(".heif") {
        "image/heic"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".ogg") || lower.ends_with(".opus") {
        "audio/ogg"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".m4a") {
        "audio/mp4"
    } else if lower.ends_with(".flac") {
        "audio/flac"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".zip") {
        "application/zip"
    } else if lower.ends_with(".txt") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

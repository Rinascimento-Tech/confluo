using Confluo.Core.Models;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class SourceWizardTests
{
    [Fact]
    public void ExtractsWhatsAppPairingCode()
    {
        var prompt = SourceWizardParser.ParsePrompt(
            BridgeNetwork.WhatsApp,
            "Enter pairing code ABCD-1234 on your phone");
        Assert.Equal(SourceWizardPromptKind.PairingCode, prompt.Kind);
        Assert.Equal("ABCD-1234", prompt.Code);
    }

    [Fact]
    public void ClassifiesQrImageMessage()
    {
        var msg = new ChatMessage(
            Id: "$qr1",
            EventId: "$qr1",
            SenderId: "@whatsappbot:example.com",
            SenderName: "WhatsApp",
            SenderAvatarUrl: null,
            IsOwn: false,
            TimestampMs: 1000,
            Body: "Scan QR",
            Kind: MessageKind.Image,
            MediaMxcUri: "mxc://example.com/qr123");

        var action = SourceWizardParser.ClassifyBotMessage(
            BridgeNetwork.WhatsApp,
            msg,
            lastCommand: "login qr",
            awaitingManagementRoom: false,
            awaitingCancel: false);

        Assert.Equal(SourceWizardReplyKind.ShowQr, action.Kind);
        Assert.Equal("mxc://example.com/qr123", action.MxcUrl);
    }

    [Fact]
    public void ClassifiesLoginSuccessAndExtractsAccount()
    {
        var msg = new ChatMessage(
            Id: "$ok1",
            EventId: "$ok1",
            SenderId: "@whatsappbot:example.com",
            SenderName: "WhatsApp",
            SenderAvatarUrl: null,
            IsOwn: false,
            TimestampMs: 1000,
            Body: "Successfully logged in as +393331234567!",
            Kind: MessageKind.Text);

        var action = SourceWizardParser.ClassifyBotMessage(
            BridgeNetwork.WhatsApp,
            msg,
            lastCommand: "login qr",
            awaitingManagementRoom: false,
            awaitingCancel: false);

        Assert.Equal(SourceWizardReplyKind.LoginSuccess, action.Kind);
        Assert.Equal("+393331234567", action.AccountLabel);
    }

    [Fact]
    public void ComposesPhoneNumbers()
    {
        Assert.Equal("+393331234567", SourceWizardParser.ComposePhoneNumber("+39", "333 123 4567"));
        Assert.Equal("+4179123", SourceWizardParser.ComposePhoneNumber("+39", "+41 79 123"));
    }

    private static SourceWizardReplyAction ClassifyLogoutReply(string body, BridgeNetwork network = BridgeNetwork.WhatsApp) =>
        SourceWizardParser.ClassifyBotMessage(
            network,
            new ChatMessage(
                Id: "$lo1",
                EventId: "$lo1",
                SenderId: "@whatsappbot:example.com",
                SenderName: "WhatsApp",
                SenderAvatarUrl: null,
                IsOwn: false,
                TimestampMs: 1000,
                Body: body,
                Kind: MessageKind.Text),
            lastCommand: "logout",
            awaitingManagementRoom: false,
            awaitingCancel: false);

    [Fact]
    public void ClassifiesEmptyLogoutLoginsAsLogoutSuccess()
    {
        var action = ClassifyLogoutReply("Usage: `!wa logout <login ID>`\n\nYour logins:");

        Assert.Equal(SourceWizardReplyKind.LogoutSuccess, action.Kind);
    }

    [Fact]
    public void DoesNotClassifyLogoutLoginsWithoutBackticksAsLogoutSuccess()
    {
        var action = ClassifyLogoutReply("Your logins:\n- alice (Alice) - CONNECTED");

        Assert.NotEqual(SourceWizardReplyKind.LogoutSuccess, action.Kind);
    }

    [Fact]
    public void ShowsUnparsedLogoutLoginsAsPlainPromptInsteadOfWebLogin()
    {
        const string body = "Your logins:\n- alice (Alice) - CONNECTED";

        var action = ClassifyLogoutReply(body, BridgeNetwork.LinkedIn);

        Assert.Equal(SourceWizardReplyKind.Prompt, action.Kind);
        Assert.Equal(SourceWizardPromptKind.GenericInput, action.Prompt?.Kind);
        Assert.Equal(body, action.Prompt?.Instruction);
    }

    [Fact]
    public void DetectsListedLoginsWithoutBackticks()
    {
        Assert.True(SourceWizardParser.HasNoListedLogins("Usage: `!wa logout <login ID>`\n\nYour logins:"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n- alice (Alice) - CONNECTED"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n1. alice (Alice)"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n2) alice (Alice)"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n• alice (Alice)"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n+ alice (Alice)"));
        Assert.False(SourceWizardParser.HasNoListedLogins("Your logins:\n* `393331234567` (Lorenzo)"));
    }
}

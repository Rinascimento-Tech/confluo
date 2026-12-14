using Confluo.Core.Models;
using Confluo.Core.Receipts;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class ReadReceiptPolicyTests
{
    [Fact]
    public void IsExternalReader_ExcludesSelfAndControlBots()
    {
        Assert.False(ReadReceiptPolicy.IsExternalReader("@me:ex", "@me:ex"));
        Assert.False(ReadReceiptPolicy.IsExternalReader("@whatsappbot:ex", "@me:ex"));
        Assert.False(ReadReceiptPolicy.IsExternalReader("@confluo_ai:ex", "@me:ex"));
        Assert.True(ReadReceiptPolicy.IsExternalReader("@alice:ex", "@me:ex"));
        Assert.True(ReadReceiptPolicy.IsExternalReader("@whatsapp_393331234567:ex", "@me:ex"));
    }

    [Fact]
    public void ApplyReadReceipts_PropagatesBackwardToOwnSentMessagesOnly()
    {
        var list = new List<ChatMessage>
        {
            new("$1", "$1", "@me:ex", "Me", null, true, 1, "a", MessageKind.Text, SendStatus: SendStatus.Sent),
            new("$2", "$2", "@alice:ex", "Alice", null, false, 2, "b", MessageKind.Text, SendStatus: SendStatus.Sent),
            new("$3", "$3", "@me:ex", "Me", null, true, 3, "c", MessageKind.Text, SendStatus: SendStatus.Sent),
            new("$4", "$4", "@me:ex", "Me", null, true, 4, "d", MessageKind.Text, SendStatus: SendStatus.Sending),
        };

        var changed = ReadReceiptPolicy.ApplyReadReceipts(list, new HashSet<string> { "$2" });
        Assert.True(changed);
        Assert.True(list[0].IsReadByOthers);
        Assert.False(list[1].IsReadByOthers);
        Assert.False(list[2].IsReadByOthers);
        Assert.False(list[3].IsReadByOthers);
    }
}

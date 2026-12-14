using Confluo.Core.Matrix;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class MatrixHttpClientRoomTagTests
{
    private const string SyncJson = """
    {
      "next_batch": "s2",
      "rooms": {
        "join": {
          "!tagged:example.org": {
            "account_data": {
              "events": [
                { "type": "m.tag", "content": { "tags": { "m.favourite": { "order": 0.5 } } } }
              ]
            },
            "timeline": {
              "events": [
                {
                  "event_id": "$t1",
                  "type": "m.room.message",
                  "sender": "@alice:example.org",
                  "origin_server_ts": 1733850000000,
                  "content": { "msgtype": "m.text", "body": "Ciao" }
                }
              ]
            }
          },
          "!untagged:example.org": {
            "timeline": {
              "events": [
                {
                  "event_id": "$u1",
                  "type": "m.room.message",
                  "sender": "@bob:example.org",
                  "origin_server_ts": 1733850000000,
                  "content": { "msgtype": "m.text", "body": "Ciao" }
                }
              ]
            }
          }
        }
      }
    }
    """;

    [Fact]
    public void ParseSyncResponse_FlagsWhetherTheBatchCarriedRoomTags()
    {
        var result = MatrixHttpClient.ParseSyncResponse(
            SyncJson,
            "@me:example.org",
            "example.org",
            mxc => MatrixHttpClient.ResolveMxcHttpUrl("https://matrix.example.org", mxc));

        var tagged = result.JoinedRooms.Single(room => room.Summary.Id == "!tagged:example.org");
        var untagged = result.JoinedRooms.Single(room => room.Summary.Id == "!untagged:example.org");

        Assert.True(tagged.HasRoomTags);
        Assert.True(tagged.Summary.IsPinned);
        Assert.False(tagged.Summary.IsLowPriority);
        Assert.False(untagged.HasRoomTags);
    }
}

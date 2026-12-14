using Confluo.Core.Security;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class FileCredentialStoreTests : IDisposable
{
    private readonly string _directory = Path.Combine(Path.GetTempPath(), $"confluo-creds-{Guid.NewGuid():N}");

    public void Dispose()
    {
        if (Directory.Exists(_directory))
        {
            Directory.Delete(_directory, recursive: true);
        }
    }

    [Fact]
    public async Task LoadAsync_ReadsLegacySessionFileThatContainsSyncToken()
    {
        Directory.CreateDirectory(_directory);
        var path = Path.Combine(_directory, "session.json");
        await File.WriteAllTextAsync(path, """
            {
              "homeserverUrl": "https://matrix.example.org",
              "userId": "@me:example.org",
              "accessToken": "access-token",
              "deviceId": "DEVICE",
              "syncToken": "s123_456"
            }
            """);

        var loaded = await new FileCredentialStore(path).LoadAsync();

        Assert.NotNull(loaded);
        Assert.Equal("@me:example.org", loaded!.UserId);
        Assert.Equal("access-token", loaded.AccessToken);
        Assert.Equal("DEVICE", loaded.DeviceId);
    }
}

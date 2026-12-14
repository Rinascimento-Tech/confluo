using System.Net;
using System.Text;
using Confluo.Core.Matrix;
using Confluo.Core.Models;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class MatrixApiExceptionTests
{
    [Theory]
    [InlineData("{\"errcode\":\"M_UNKNOWN_TOKEN\",\"error\":\"Invalid access token passed.\"}", false, "Invalid access token passed.")]
    [InlineData("{\"errcode\":\"M_UNKNOWN_TOKEN\",\"error\":\"Token expired\",\"soft_logout\":true}", true, "Token expired")]
    [InlineData("{\"errcode\":\"M_UNKNOWN_TOKEN\",\"error\":\"Token revoked\",\"soft_logout\":false}", false, "Token revoked")]
    public async Task SyncAsync_OnUnauthorized_ThrowsSessionInvalidError(string body, bool expectedSoftLogout, string expectedMessage)
    {
        using var client = CreateClient(HttpStatusCode.Unauthorized, body);

        var error = await Assert.ThrowsAsync<MatrixApiException>(() => client.SyncAsync(null));

        Assert.True(error.IsSessionInvalid);
        Assert.Equal(HttpStatusCode.Unauthorized, error.StatusCode);
        Assert.Equal("M_UNKNOWN_TOKEN", error.ErrorCode);
        Assert.Equal(expectedSoftLogout, error.IsSoftLogout);
        Assert.Equal(expectedMessage, error.Message);
    }

    [Fact]
    public async Task SyncAsync_OnUnauthorizedWithoutBody_ThrowsHardSessionInvalidError()
    {
        using var client = CreateClient(HttpStatusCode.Unauthorized, string.Empty);

        var error = await Assert.ThrowsAsync<MatrixApiException>(() => client.SyncAsync(null));

        Assert.True(error.IsSessionInvalid);
        Assert.Null(error.ErrorCode);
        Assert.False(error.IsSoftLogout);
        Assert.StartsWith("Matrix API error 401", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public async Task SyncAsync_OnForbidden_ThrowsErrorThatIsNotSessionInvalid()
    {
        using var client = CreateClient(HttpStatusCode.Forbidden, "{\"errcode\":\"M_FORBIDDEN\",\"error\":\"Forbidden\"}");

        var error = await Assert.ThrowsAsync<MatrixApiException>(() => client.SyncAsync(null));

        Assert.False(error.IsSessionInvalid);
        Assert.Equal(HttpStatusCode.Forbidden, error.StatusCode);
        Assert.Equal("M_FORBIDDEN", error.ErrorCode);
    }

    private static MatrixHttpClient CreateClient(HttpStatusCode statusCode, string body)
    {
        var client = new MatrixHttpClient(new HttpClient(new StaticResponseHandler(statusCode, body)));
        client.RestoreSession(new SessionCredentials("https://matrix.example.org", "@me:example.org", "tok", "DEV1"));
        return client;
    }

    private sealed class StaticResponseHandler(HttpStatusCode statusCode, string body) : HttpMessageHandler
    {
        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken) =>
            Task.FromResult(new HttpResponseMessage(statusCode)
            {
                Content = new StringContent(body, Encoding.UTF8, "application/json"),
            });
    }
}
